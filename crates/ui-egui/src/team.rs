//! The agent team (docs/fusemovie/PLANO.md 3.3). The app, not the models, shares out the work: the
//! Director reads the material and answers a JSON plan that [`validate_plan`] checks; the app opens
//! one process per specialist (Montador, Grafismo, Som, Cor, Tomadas), each tagged with its own
//! `--agent` id, hands each its tasks in dependency order, then the Reviewer's findings go back to the
//! owner of each track (at most [`MAX_REVIEWS`] rounds).
//!
//! The app enforces the split: a team agent's request that would change a track it doesn't own is
//! refused before it runs ([`refuse`]), and checked again after it ran ([`after`]: a command whose
//! effect spilled onto another track is taken back). Every edit is recorded with its agent, so
//! [`undo_agent`] takes back one agent's work only (docs/fusemovie/DECISOES.md).
//!
//! API for the "Create with the team" screen (T4): [`start`], [`stop`], [`take_over`],
//! [`undo_agent`], [`view`]. The Tomadas agent (T5) runs only when [`TeamStart::shots`] says an
//! account is connected; otherwise its tasks are skipped and no gap is reserved for them.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use filmcraft_engine::UndoMark;
use filmcraft_project::{ItemId, Project, Track, TrackId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::FilmcraftApp;
use crate::codex_panel::{CodexEvent, CodexLink, CodexRequest, Provider};
use crate::control::ControlRequest;

/// Largest plan or review answer read, in bytes.
pub const MAX_PLAN_BYTES: usize = 64 * 1024;
/// Most tasks in a plan (review fixes included).
pub const MAX_TASKS: usize = 40;
/// Review rounds: findings go back to their owners at most this many times.
pub const MAX_REVIEWS: usize = 2;
/// Edits kept for [`undo_agent`]; past this, undoing by agent is refused.
const MAX_EDITS: usize = 5000;
const MAX_TEXT: usize = 2000;

pub mod shots;

/// Commands that change no track, which a team agent may run without naming one.
const LANE_FREE: [&str; 6] = ["playhead.", "timeline.select", "timeline.deselect", "file.import", "transcript.generate", "jobs."];

const DIRECTOR: &str = include_str!("team/recipes/director.md");
const SHOTS_ON: &str = include_str!("team/recipes/shots_on.md");
const SPECIALIST: &str = include_str!("team/recipes/specialist.md");
const REVIEWER: &str = include_str!("team/recipes/reviewer.md");

/// A team member. Its [`Role::id`] is the `--agent` id its requests carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    Director,
    Editor,
    Graphics,
    Sound,
    Color,
    Shots,
    Reviewer,
}

impl Role {
    pub const ALL: [Role; 7] = [Role::Director, Role::Editor, Role::Graphics, Role::Sound, Role::Color, Role::Shots, Role::Reviewer];

    /// The `--agent` id, also the role's name in the plan JSON (any case).
    pub fn id(self) -> &'static str {
        match self {
            Role::Director => "diretor",
            Role::Editor => "montador",
            Role::Graphics => "grafismo",
            Role::Sound => "som",
            Role::Color => "cor",
            Role::Shots => "tomadas",
            Role::Reviewer => "revisor",
        }
    }

    /// The name the user sees (cursor chip, cards, messages).
    pub fn name(self) -> &'static str {
        let en = match self {
            Role::Director => "Director",
            Role::Editor => "Editor",
            Role::Graphics => "Graphics",
            Role::Sound => "Sound",
            Role::Color => "Color",
            Role::Shots => "Shots",
            Role::Reviewer => "Reviewer",
        };
        crate::i18n::tr_ctx("team.role", en)
    }

    /// The role a plan names (`"Montador"`, `"montador"`).
    pub fn from_plan(name: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.id().eq_ignore_ascii_case(name.trim()))
    }

    /// The plan's name for it (the id, capitalised), as the recipes write it.
    fn plan_name(self) -> String {
        let id = self.id();
        id.get(..1).map_or_else(String::new, str::to_ascii_uppercase) + id.get(1..).unwrap_or("")
    }

    /// Specialists edit; the Director and the Reviewer only read.
    pub fn edits(self) -> bool {
        !matches!(self, Role::Director | Role::Reviewer)
    }

    fn notes(self) -> &'static str {
        match self {
            Role::Editor => include_str!("team/recipes/editor.md"),
            Role::Graphics => include_str!("team/recipes/graphics.md"),
            Role::Sound => include_str!("team/recipes/sound.md"),
            Role::Color => include_str!("team/recipes/color.md"),
            Role::Shots => include_str!("team/recipes/shots.md"),
            Role::Director | Role::Reviewer => "",
        }
    }

    fn tracks(self) -> &'static str {
        match self {
            Role::Editor => "V1, A1",
            Role::Graphics => "V2 and above, captions",
            Role::Sound => "A2 and above",
            Role::Color => "lumetri.* on the clips of V1",
            Role::Shots => "the reserved gaps on V1 and V2",
            Role::Director | Role::Reviewer => "none",
        }
    }

    /// The agent's colour (cursor, card).
    pub fn color(self, t: &crate::theme::Tokens) -> egui::Color32 {
        match self {
            Role::Editor => t.agent[0],
            Role::Graphics => t.agent[1],
            Role::Sound => t.agent[2],
            Role::Color => t.agent[3],
            Role::Shots => t.agent[4],
            Role::Director | Role::Reviewer => t.accent,
        }
    }

    /// Whether this role may change `lane` ("V1", "A2", "C" for the captions) with `command`.
    pub fn may_edit(self, lane: &str, command: &str) -> bool {
        let (kind, n) = match lane.split_at_checked(1) {
            Some((k, n)) => (k, n.parse::<usize>().unwrap_or(0)),
            None => return false,
        };
        match (self, kind) {
            (Role::Editor, "V" | "A") => n == 1,
            (Role::Graphics, "V") => n >= 2,
            (Role::Graphics, "C") => true,
            (Role::Sound, "A") => n >= 2,
            (Role::Color, "V") => n == 1 && command.starts_with("lumetri."),
            (Role::Shots, "V") => n == 1 || n == 2,
            _ => false,
        }
    }

    /// The specialist that owns a lane.
    pub fn owner(lane: &str) -> Option<Role> {
        [Role::Editor, Role::Graphics, Role::Sound].into_iter().find(|r| r.may_edit(lane, ""))
    }
}

/// The product recipes (PLANO 3.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Recipe {
    TalkingReel,
    ProductAd,
    Tutorial,
}

impl Recipe {
    pub const ALL: [Recipe; 3] = [Recipe::TalkingReel, Recipe::ProductAd, Recipe::Tutorial];

    pub fn name(self) -> &'static str {
        match self {
            Recipe::TalkingReel => tl!("Talking reel"),
            Recipe::ProductAd => tl!("Product ad"),
            Recipe::Tutorial => tl!("Before and after / tutorial"),
        }
    }

    fn text(self) -> &'static str {
        match self {
            Recipe::TalkingReel => include_str!("team/recipes/talking_reel.md"),
            Recipe::ProductAd => include_str!("team/recipes/product_ad.md"),
            Recipe::Tutorial => include_str!("team/recipes/tutorial.md"),
        }
    }
}

/// What a run starts with (the "Create with the team" screen). The project, with its media in the
/// bin and the sequence to fill active, is ready before [`start`].
#[derive(Clone, Debug)]
pub struct TeamStart {
    pub briefing: String,
    pub recipe: Recipe,
    /// Target duration, 1 to 600 s.
    pub duration_s: f64,
    /// Aspect such as "9:16".
    pub format: String,
    pub provider: Provider,
    /// A Higgsfield account is connected (T5): the Tomadas agent may be planned and runs.
    pub shots: bool,
}

/// One agent process to open, as the host's [`TeamStartFn`] gets it.
#[derive(Clone, Debug)]
pub struct AgentSpec {
    /// The `--agent` id its bridge tags every request with.
    pub id: &'static str,
    pub role: Role,
    pub provider: Provider,
}

/// Opens the model process of one agent (the desktop app: `team_backend`). Dropping the link ends
/// the process.
pub type TeamStartFn = Box<dyn FnMut(&AgentSpec) -> Result<CodexLink, String>>;

/// The Director's plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub duracao_alvo: f64,
    pub tarefas: Vec<Task>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub papel: String,
    pub descricao: String,
    /// Indices of earlier tasks.
    #[serde(default)]
    pub depende_de: Vec<usize>,
    /// Tomadas only: the shot to generate, its length, aspect and gap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_visual: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duracao_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formato: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onde: Option<Where>,
}

impl Task {
    pub fn role(&self) -> Option<Role> {
        Role::from_plan(&self.papel)
    }
}

/// A gap for a generated shot: track "V1"/"V2" and seconds from the start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Where {
    pub trilha: String,
    pub tempo: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskState {
    Pending,
    Running,
    Done,
    /// A Tomadas task with no account connected.
    Skipped,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AgentState {
    Thinking,
    Editing,
    Waiting,
    Ready,
    Error(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    Planning,
    Working,
    /// Review round 1 or 2.
    Reviewing(usize),
    Done,
    Stopped,
    TakenOver,
    Failed(String),
}

/// An agent as the cards show it.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentView {
    pub role: Role,
    pub state: AgentState,
    /// The last `[[n]]` stage it announced.
    pub step: Option<usize>,
    /// Its last message.
    pub last: String,
}

/// The run as the screen shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct TeamView {
    pub stage: Stage,
    pub agents: Vec<AgentView>,
    pub plan: Option<Plan>,
    pub tasks: Vec<TaskState>,
}

struct Agent {
    role: Role,
    link: Option<CodexLink>,
    state: AgentState,
    busy: bool,
    step: Option<usize>,
    last: String,
    task: Option<usize>,
}

struct Run {
    start: TeamStart,
    stage: Stage,
    plan: Option<Plan>,
    tasks: Vec<TaskState>,
    agents: Vec<Agent>,
    reviews: usize,
    shots: shots::ShotRun,
}

struct Edit {
    agent: String,
    before: Arc<Project>,
    after: Arc<Project>,
}

#[derive(Default)]
pub struct Team {
    run: Option<Run>,
    edits: Vec<Edit>,
    overflow: bool,
    hold_until: HashMap<String, f64>,
    /// The Higgsfield account and downloads (the Tomadas agent).
    pub higgsfield: shots::Higgsfield,
}

impl Team {
    /// A run is going: the editor is locked.
    pub fn locked(&self) -> bool {
        self.run.as_ref().is_some_and(|r| matches!(r.stage, Stage::Planning | Stage::Working | Stage::Reviewing(_)))
    }

    /// The role of team agent `id` in the current (or last) run.
    fn member(&self, id: Option<&str>) -> Option<Role> {
        let id = id?;
        self.run.as_ref()?.agents.iter().map(|a| a.role).find(|r| r.id() == id)
    }
}

// ---- the API for the screen ----------------------------------------------------------------------

/// Start a run: opens the Director, which answers the plan. Errors say why nothing started.
pub fn start(app: &mut FilmcraftApp, mut s: TeamStart) -> Result<(), String> {
    if app.team.locked() {
        return Err(tl!("The team is already working.").into());
    }
    if app.session.active_sequence().is_none() {
        return Err(tl!("Open the sequence the team should edit first.").into());
    }
    if s.briefing.trim().is_empty() {
        return Err(tl!("Write the briefing: what the video should be.").into());
    }
    if !(1.0..=600.0).contains(&s.duration_s) {
        return Err(tl!("The duration must be between 1 and 600 seconds.").into());
    }
    if app.hooks.team.is_none() {
        return Err(tl!("The agent team is not available here.").into());
    }
    // the Tomadas agent runs on Claude, with a connected Higgsfield account that has credits
    s.shots &= s.provider == Provider::Claude && shots::available(app);
    for r in Role::ALL {
        app.agent_cursors.unregister(r.id());
    }
    app.team.edits.clear();
    app.team.overflow = false;
    app.team.hold_until.clear();
    let prompt = director_prompt(&s);
    app.team.run = Some(Run { start: s, stage: Stage::Planning, plan: None, tasks: Vec::new(), agents: Vec::new(), reviews: 0, shots: Default::default() });
    let i = match launch(app, Role::Director) {
        Ok(i) => i,
        Err(e) => {
            app.team.run = None;
            return Err(e);
        }
    };
    send(app, i, prompt);
    Ok(())
}

/// Longest briefing `team.start` takes, in characters.
pub const MAX_BRIEFING: usize = 8000;

/// `team.start {briefing, recipe?, duration?, format?}`: the chat's AI starts the team on the open
/// sequence, with the chat's provider, and the team's column shows. Only the chat may.
pub(crate) fn chat_start(app: &mut FilmcraftApp, req: &ControlRequest, args: &Value) -> Value {
    let reply = parse_start(app, req, args).and_then(|s| start(app, s));
    match reply {
        Ok(()) => {
            crate::studio::team_screen::show_run(app);
            serde_json::json!({"ok": true})
        }
        Err(e) => serde_json::json!({"ok": false, "error": e}),
    }
}

fn parse_start(app: &FilmcraftApp, req: &ControlRequest, args: &Value) -> Result<TeamStart, String> {
    if req.agent.as_deref() != Some(crate::agent_cursors::CHAT_AGENT) {
        return Err(tl!("only the chat's AI starts the team").into());
    }
    if !args.is_object() && !args.is_null() {
        return Err(tl!("team.start takes an object with a briefing.").into());
    }
    let briefing = match args.get("briefing") {
        Some(Value::String(b)) if b.chars().count() > MAX_BRIEFING => {
            return Err(tlf!("The briefing is too long (at most {max} characters).", max = MAX_BRIEFING));
        }
        Some(Value::String(b)) => b.trim().to_string(),
        Some(_) => return Err(tl!("`briefing` must be text.").into()),
        None => String::new(),
    };
    let recipe = match args.get("recipe") {
        None | Some(Value::Null) => Recipe::TalkingReel,
        Some(Value::String(r)) => match r.as_str() {
            "talking_reel" => Recipe::TalkingReel,
            "product_ad" => Recipe::ProductAd,
            "tutorial" => Recipe::Tutorial,
            _ => return Err(tl!("`recipe` must be talking_reel, product_ad or tutorial.").into()),
        },
        Some(_) => return Err(tl!("`recipe` must be talking_reel, product_ad or tutorial.").into()),
    };
    let duration_s = match args.get("duration") {
        None | Some(Value::Null) => 30.0,
        Some(v) => v.as_f64().ok_or_else(|| tl!("`duration` must be a number of seconds.").to_string())?,
    };
    let format = match args.get("format") {
        None | Some(Value::Null) => app.session.active_sequence().map_or("9:16", |q| {
            let (w, h) = (q.settings.width, q.settings.height);
            if w > h {
                "16:9"
            } else if w == h {
                "1:1"
            } else {
                "9:16"
            }
        }),
        Some(Value::String(f)) if matches!(f.as_str(), "9:16" | "1:1" | "16:9") => f.as_str(),
        Some(_) => return Err(tl!("`format` must be 9:16, 1:1 or 16:9.").into()),
    };
    let provider = crate::codex_panel::provider(app);
    Ok(TeamStart { briefing, recipe, duration_s, format: format.into(), provider, shots: true })
}

/// Stop: every agent process ends now (their links are dropped) and the editor unlocks. Cursors
/// stay where the last real command left them.
pub fn stop(app: &mut FilmcraftApp) {
    finish(app, Stage::Stopped);
}

/// Take over: the same as [`stop`], for the user who goes on editing by hand.
pub fn take_over(app: &mut FilmcraftApp) {
    finish(app, Stage::TakenOver);
}

/// The run's state, its agents and the plan, for the cards. `None` before the first run.
pub fn view(app: &FilmcraftApp) -> Option<TeamView> {
    let r = app.team.run.as_ref()?;
    Some(TeamView {
        stage: r.stage.clone(),
        agents: r.agents.iter().map(|a| AgentView { role: a.role, state: a.state.clone(), step: a.step, last: a.last.clone() }).collect(),
        plan: r.plan.clone(),
        tasks: r.tasks.clone(),
    })
}

/// "Undo everything by <agent>": one undo step that puts back every track agent `id` changed as it
/// was before its first change, keeping every other agent's work. Refused, with the reason, when
/// another edit changed one of those tracks in between or after, as that would undo it too.
/// Returns how many of the agent's edits were taken back.
pub fn undo_agent(app: &mut FilmcraftApp, id: &str) -> Result<usize, String> {
    let name = Role::ALL.into_iter().find(|r| r.id() == id).map_or(id, |r| r.name());
    if app.team.overflow {
        return Err(tl!("Too many edits to undo one agent's work; use Undo.").into());
    }
    let mine: Vec<&Edit> = app.team.edits.iter().filter(|e| e.agent == id).collect();
    if mine.is_empty() {
        return Err(tlf!("{agent} has no edits to undo.", agent = name));
    }
    // For each part it changed: the snapshot holding the part before its first change (`base`)
    // and after its last (`expect`). Any other change of the part breaks the chain.
    let mut base: HashMap<Key, Arc<Project>> = HashMap::new();
    let mut expect: HashMap<Key, Arc<Project>> = HashMap::new();
    let conflict =
        |k: Key, p: &Project| tlf!("Another edit changed {track} after {agent}: undo that first.", track = lane(p, k).unwrap_or_default(), agent = name);
    for e in &mine {
        for seq in seqs(&e.before, &e.after) {
            for k in touched(&e.before, &e.after, seq) {
                match expect.get(&k) {
                    Some(p) if !same(p, &e.before, k) => return Err(conflict(k, &e.before)),
                    Some(_) => {}
                    None => {
                        base.insert(k, e.before.clone());
                    }
                }
                expect.insert(k, e.after.clone());
            }
        }
    }
    let now = app.session.project.clone();
    if let Some((k, p)) = expect.iter().find(|(k, p)| !same(p, &now, **k)) {
        return Err(conflict(*k, p));
    }
    let n = mine.len();
    let label = tlf!("Undo everything by {agent}", agent = name);
    app.session
        .edit(&label, |p, _| {
            for (k, from) in &base {
                restore(p, *k, from).map_err(filmcraft_engine::EngineError::Other)?;
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    app.team.edits.retain(|e| e.agent != id);
    Ok(n)
}

// ---- tracks: what a command touches --------------------------------------------------------------

/// A part of a sequence an agent owns: a track, or (`None`) the captions.
type Key = (ItemId, Option<TrackId>);

fn track_of(p: &Project, seq: ItemId, t: TrackId) -> Option<&Track> {
    p.sequence(seq)?.track(t)
}

fn same(a: &Project, b: &Project, (seq, t): Key) -> bool {
    match t {
        Some(t) => track_of(a, seq, t) == track_of(b, seq, t),
        None => a.sequence(seq).map(|s| &s.caption_tracks) == b.sequence(seq).map(|s| &s.caption_tracks),
    }
}

/// The sequences in either project.
fn seqs(a: &Project, b: &Project) -> BTreeSet<ItemId> {
    a.sequences().chain(b.sequences()).map(|i| i.id).collect()
}

/// The tracks (and captions) of `seq` that differ between `a` and `b`.
fn touched(a: &Project, b: &Project, seq: ItemId) -> Vec<Key> {
    if a.sequence(seq) == b.sequence(seq) {
        return Vec::new();
    }
    let ids: BTreeSet<TrackId> = [a, b].iter().filter_map(|p| p.sequence(seq)).flat_map(|s| s.all_tracks().map(|t| t.id)).collect();
    let mut out: Vec<Key> = ids.into_iter().map(|t| (seq, Some(t))).filter(|k| !same(a, b, *k)).collect();
    if !same(a, b, (seq, None)) {
        out.push((seq, None));
    }
    out
}

/// "V2", "A1" or "C" (captions), from the track's place in `p`.
fn lane(p: &Project, (seq, t): Key) -> Option<String> {
    let s = p.sequence(seq)?;
    let Some(t) = t else { return Some("C".into()) };
    if let Some(i) = s.video_tracks.iter().position(|x| x.id == t) {
        return Some(format!("V{}", i + 1));
    }
    s.audio_tracks.iter().position(|x| x.id == t).map(|i| format!("A{}", i + 1))
}

/// Put part `k` of `p` back as it is in `from` (a track `from` lacks was added: it goes).
fn restore(p: &mut Project, (seq, t): Key, from: &Project) -> Result<(), String> {
    let gone = || tl!("A track was deleted; it can't be put back by agent. Use Undo.").to_string();
    let src = from.sequence(seq).ok_or_else(gone)?;
    let dst = p.sequence_mut(seq).ok_or_else(gone)?;
    match t {
        None => dst.caption_tracks = src.caption_tracks.clone(),
        Some(t) => match src.track(t) {
            Some(old) => *dst.all_tracks_mut().find(|x| x.id == t).ok_or_else(gone)? = old.clone(),
            None => {
                dst.video_tracks.retain(|x| x.id != t);
                dst.audio_tracks.retain(|x| x.id != t);
            }
        },
    }
    Ok(())
}

/// The lanes a command's parameters name; `None` when they don't say (and it isn't a command
/// that touches no track).
fn declared(app: &FilmcraftApp, command: &str, p: &Value) -> Option<Vec<String>> {
    let seq = app.session.active_sequence()?;
    let mut out = Vec::new();
    if command.starts_with("captions.") || command == "transcript.createCaptions" {
        out.push("C".to_string());
    }
    for key in ["track", "audioTrack", "tracks", "toTrack"] {
        let values = match p.get(key) {
            None | Some(Value::Null) => continue,
            Some(Value::Array(a)) => a.iter().collect(),
            Some(v) => vec![v],
        };
        for v in values {
            let lane = if let (Some(i), true) = (v.as_u64(), command.starts_with("graphics.")) {
                // graphics commands take the video track's index (V2 is 1)
                format!("V{}", i.checked_add(1)?)
            } else if v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("new")) {
                let audio = key == "audioTrack";
                let n = if audio { seq.audio_tracks.len() } else { seq.video_tracks.len() };
                format!("{}{}", if audio { 'A' } else { 'V' }, n + 1)
            } else if let Some(id) = v.as_u64() {
                let k = (app.session.state.active_sequence?, Some(TrackId(id)));
                lane(&app.session.project, k)?
            } else {
                let s = v.as_str()?.trim().to_ascii_uppercase();
                let (kind, n) = s.split_at_checked(1)?;
                if !matches!(kind, "V" | "A") || n.parse::<usize>().ok()? == 0 {
                    return None;
                }
                s
            };
            out.push(lane);
        }
    }
    let clips = p.get("clips").and_then(Value::as_array).map(|a| a.iter().collect::<Vec<_>>()).unwrap_or_default();
    for v in p.get("clip").into_iter().chain(clips) {
        let c = filmcraft_project::ClipId(v.as_u64()?);
        let l = match seq.find_item(c) {
            Some((t, _)) => lane(&app.session.project, (app.session.state.active_sequence?, Some(t)))?,
            None if seq.find_caption(c).is_some() => "C".into(),
            None => return None,
        };
        out.push(l);
    }
    if out.is_empty() && !LANE_FREE.iter().any(|f| command.starts_with(f)) {
        return None;
    }
    Some(out)
}

/// Why `role` may not change `lane` with `command`.
fn not_yours(role: Role, lane: &str) -> String {
    match Role::owner(lane) {
        _ if !role.edits() => tlf!("{agent} doesn't edit: it only reads the project.", agent = role.name()),
        _ if role == Role::Color && lane == "V1" => tlf!("{agent} only adjusts the color and doesn't move clips.", agent = role.name()),
        Some(o) if o != role => tlf!("track {track} belongs to {agent}", track = lane, agent = o.name()),
        _ => tlf!("track {track} is not one of {agent}'s tracks", track = lane, agent = role.name()),
    }
}

/// A team agent's request refused before it runs: an edit outside its tracks, or one whose track
/// can't be told from its parameters. Reads are free.
pub(crate) fn refuse(app: &FilmcraftApp, req: &ControlRequest) -> Option<String> {
    let role = app.team.member(req.agent.as_deref())?;
    match req.method.as_str() {
        "engine.execute" | "ui.menu.invoke" => {
            let p = &req.params;
            let command = p.get("command").or_else(|| p.get("id")).and_then(Value::as_str)?;
            let args = p.get("params").unwrap_or(&Value::Null);
            let spec = filmcraft_engine::find_command(command)?;
            let empty = args.is_null() || args.as_object().is_some_and(|m| m.is_empty());
            if !spec.journal || (command == "sequence.settings" && empty) {
                return None;
            }
            if !role.edits() {
                return Some(not_yours(role, ""));
            }
            let Some(lanes) = declared(app, command, args) else {
                return Some(tl!("Say which track this command changes: give `track` or `clip`.").into());
            };
            lanes.iter().find(|l| !role.may_edit(l, command)).map(|l| not_yours(role, l))
        }
        "ui.click" | "ui.drag" | "ui.key" | "ui.type" => Some(tl!("Team agents edit with commands, not with clicks or keys.").into()),
        _ => None,
    }
}

/// The project before a team agent's command, to check its effect.
pub(crate) struct Before {
    mark: UndoMark,
    project: Arc<Project>,
}

pub(crate) fn before(app: &FilmcraftApp, req: &ControlRequest) -> Option<Before> {
    app.team.member(req.agent.as_deref())?;
    matches!(req.method.as_str(), "engine.execute" | "ui.menu.invoke").then(|| Before { mark: app.session.undo_mark(), project: app.session.project.clone() })
}

/// A team agent's command ran with `reply`: an effect outside its tracks is taken back and the
/// reply becomes the refusal; an edit inside them is recorded for [`undo_agent`] and paces the
/// agent's next request.
pub(crate) fn after(app: &mut FilmcraftApp, req: &ControlRequest, before: Option<Before>, reply: Value) -> Value {
    let (Some(b), Some(id)) = (before, req.agent.as_deref()) else { return reply };
    let Some(role) = app.team.member(Some(id)) else { return reply };
    let now = app.session.project.clone();
    if Arc::ptr_eq(&b.project, &now) || reply.get("ok") != Some(&Value::Bool(true)) {
        return reply;
    }
    let command = req.params.get("command").or_else(|| req.params.get("id")).and_then(Value::as_str).unwrap_or_default();
    for seq in seqs(&b.project, &now) {
        for k in touched(&b.project, &now, seq) {
            let l = lane(&now, k).or_else(|| lane(&b.project, k)).unwrap_or_default();
            if !role.may_edit(&l, command) {
                app.session.revert_to(b.mark);
                return serde_json::json!({"ok": false, "error": not_yours(role, &l)});
            }
        }
    }
    if app.team.edits.len() >= MAX_EDITS {
        app.team.overflow = true;
    } else {
        app.team.edits.push(Edit { agent: id.to_string(), before: b.project, after: now });
    }
    if role == Role::Shots {
        shots::placed(app);
    }
    let until = app.now() + crate::create_ai::PACE;
    app.team.hold_until.insert(id.to_string(), until);
    reply
}

/// How long to hold `agent`'s next request, so each edit can be seen; `None`: now.
pub(crate) fn hold(app: &FilmcraftApp, agent: Option<&str>, now: f64) -> Option<f64> {
    let until = *app.team.hold_until.get(agent?)?;
    (until > now).then_some(until - now)
}

// ---- the plan ------------------------------------------------------------------------------------

/// The JSON object in a model's answer (between its first `{` and its last `}`).
fn json_in(text: &str) -> Result<&str, String> {
    if text.len() > MAX_PLAN_BYTES {
        return Err(tl!("the answer is too long").into());
    }
    let (Some(a), Some(b)) = (text.find('{'), text.rfind('}')) else { return Err(tl!("there is no JSON in the answer").into()) };
    text.get(a..=b).ok_or_else(|| tl!("there is no JSON in the answer").into())
}

fn sane_text(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= MAX_TEXT
}

/// Read and check the Director's plan. With `shots` off, Tomadas tasks are allowed but will be
/// skipped. Errors are for the user.
pub fn validate_plan(text: &str) -> Result<Plan, String> {
    let why = |w: String| tlf!("The Director's plan is invalid: {why}", why = w);
    let plan: Plan = serde_json::from_str(json_in(text).map_err(why)?).map_err(|_| why(tl!("it doesn't follow the plan's format").into()))?;
    if !(1.0..=600.0).contains(&plan.duracao_alvo) {
        return Err(why(tl!("the target duration must be between 1 and 600 seconds").into()));
    }
    if plan.tarefas.is_empty() || plan.tarefas.len() > MAX_TASKS {
        return Err(why(tlf!("it needs 1 to {n} tasks", n = MAX_TASKS)));
    }
    for (i, t) in plan.tarefas.iter().enumerate() {
        let n = i;
        let role =
            t.role().filter(|r| r.edits()).ok_or_else(|| why(tlf!("task {n}: unknown role {role}", n, role = t.papel.chars().take(40).collect::<String>())))?;
        if !sane_text(&t.descricao) {
            return Err(why(tlf!("task {n}: the description is empty or too long", n)));
        }
        if t.depende_de.iter().any(|d| *d >= i) {
            return Err(why(tlf!("task {n}: it can only depend on earlier tasks", n)));
        }
        if role == Role::Shots {
            let ok = t.prompt_visual.as_deref().is_some_and(sane_text)
                && t.duracao_s.is_some_and(|d| d > 0.0 && d <= 60.0)
                && t.formato.as_deref().is_some_and(|f| !f.trim().is_empty() && f.len() <= 16)
                && t.onde.as_ref().is_some_and(|w| matches!(w.trilha.as_str(), "V1" | "V2") && w.tempo >= 0.0 && w.tempo < plan.duracao_alvo);
            if !ok {
                return Err(why(tlf!("task {n}: a Shots task needs prompt_visual, duracao_s (up to 60), formato and onde (V1 or V2, inside the video)", n)));
            }
        }
    }
    Ok(plan)
}

#[derive(Deserialize)]
struct Review {
    problemas: Vec<Problem>,
}

#[derive(Deserialize)]
struct Problem {
    trilha: String,
    descricao: String,
}

/// The Reviewer's findings as fix tasks for each track's owner.
fn validate_review(text: &str) -> Result<Vec<Task>, String> {
    let why = |w: String| tlf!("The Reviewer's answer is invalid: {why}", why = w);
    let r: Review = serde_json::from_str(json_in(text).map_err(why)?).map_err(|_| why(tl!("it doesn't follow the review's format").into()))?;
    if r.problemas.len() > 20 {
        return Err(why(tl!("more than 20 problems").into()));
    }
    let mut out = Vec::new();
    for p in r.problemas {
        let lane = p.trilha.trim().to_ascii_uppercase();
        let owner = Role::owner(&lane).ok_or_else(|| why(tlf!("unknown track {track}", track = lane.chars().take(8).collect::<String>())))?;
        if !sane_text(&p.descricao) {
            return Err(why(tl!("a problem without a description").into()));
        }
        out.push(Task {
            papel: owner.plan_name(),
            descricao: format!("Fix what the Reviewer found on {lane}: {}", p.descricao),
            depende_de: Vec::new(),
            prompt_visual: None,
            duracao_s: None,
            formato: None,
            onde: None,
        });
    }
    Ok(out)
}

// ---- the run -------------------------------------------------------------------------------------

fn fill(text: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = text.replace("{app}", crate::brand::APP_NAME).replace("{language}", crate::i18n::current().bcp47());
    // the briefing (what the user wrote) goes last, so it is never read as a placeholder
    for (k, v) in pairs {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

fn director_prompt(s: &TeamStart) -> String {
    let shots = if s.shots { SHOTS_ON.to_string() } else { "There is no Tomadas agent: plan with the material only.".to_string() };
    let shots = shots.replace("{format}", &s.format);
    fill(
        DIRECTOR,
        &[("shots", &shots), ("duration", &format!("{}", s.duration_s)), ("format", &s.format), ("recipe", s.recipe.text()), ("briefing", &s.briefing)],
    )
}

fn task_prompt(run: &Run, role: Role, j: usize) -> String {
    let Some(task) = run.plan.as_ref().and_then(|p| p.tarefas.get(j)) else { return String::new() };
    let mut text = task.descricao.clone();
    if let (Some(prompt), Some(d), Some(f), Some(w)) = (&task.prompt_visual, task.duracao_s, &task.formato, &task.onde) {
        text = format!("{text}\nShot: {prompt}\nLength: {d} s; aspect {f}; place it on {} at {} s.", w.trilha, w.tempo);
    }
    if role == Role::Editor && run.start.shots {
        let gaps: Vec<String> = run
            .plan
            .iter()
            .flat_map(|p| p.tarefas.iter().enumerate())
            .filter(|(j, t)| t.role() == Some(Role::Shots) && !run.shots.gave_up.contains(j))
            .map(|(_, t)| t)
            .filter_map(|t| Some(format!("- leave {} empty from {} s for {} s", t.onde.as_ref()?.trilha, t.onde.as_ref()?.tempo, t.duracao_s?)))
            .collect();
        if !gaps.is_empty() {
            text = format!("{text}\nGaps reserved for generated shots:\n{}", gaps.join("\n"));
        }
    }
    let notes = role.notes();
    fill(SPECIALIST, &[("role", &role.plan_name()), ("tracks", role.tracks()), ("role_notes", notes), ("task", &text), ("briefing", &run.start.briefing)])
}

/// Open `role`'s process and cursor; the agent's index.
fn launch(app: &mut FilmcraftApp, role: Role) -> Result<usize, String> {
    let Some(run) = app.team.run.as_ref() else { return Err(tl!("The team is not working.").into()) };
    let spec = AgentSpec { id: role.id(), role, provider: run.start.provider };
    let Some(hook) = app.hooks.team.as_mut() else { return Err(tl!("The agent team is not available here.").into()) };
    let link = hook(&spec).map_err(|e| tlf!("{agent} could not start: {error}", agent = role.name(), error = e))?;
    let color = role.color(&app.tokens);
    app.agent_cursors.register(role.id(), role.name(), color);
    let Some(run) = app.team.run.as_mut() else { return Err(tl!("The team is not working.").into()) };
    // a Tomadas process per shot: the next one takes the agent's place
    if let Some(i) = run.agents.iter().position(|a| a.role == role) {
        if let Some(a) = run.agents.get_mut(i) {
            (a.link, a.state) = (Some(link), AgentState::Waiting);
        }
        return Ok(i);
    }
    run.agents.push(Agent { role, link: Some(link), state: AgentState::Waiting, busy: false, step: None, last: String::new(), task: None });
    Ok(run.agents.len() - 1)
}

fn send(app: &mut FilmcraftApp, i: usize, text: String) {
    let Some(a) = app.team.run.as_mut().and_then(|r| r.agents.get_mut(i)) else { return };
    let sent = a.link.as_ref().is_some_and(|l| l.tx.send(CodexRequest::Send { text, files: Vec::new() }).is_ok());
    let (role, id) = (a.role, a.role.id());
    if sent {
        (a.busy, a.state) = (true, AgentState::Thinking);
        app.agent_cursors.set_thinking(id, true);
    } else {
        fail(app, tlf!("{agent} stopped.", agent = role.name()));
    }
}

/// End the run: every process ends (its link dropped) and every cursor stops where it is.
fn finish(app: &mut FilmcraftApp, stage: Stage) {
    let Some(run) = app.team.run.as_mut() else { return };
    if !matches!(run.stage, Stage::Planning | Stage::Working | Stage::Reviewing(_)) {
        return;
    }
    run.stage = stage;
    let ids: Vec<&'static str> = run.agents.iter().map(|a| a.role.id()).collect();
    for a in &mut run.agents {
        a.link = None;
        a.busy = false;
        if matches!(a.state, AgentState::Thinking | AgentState::Editing | AgentState::Waiting) {
            a.state = AgentState::Ready;
        }
    }
    for id in ids {
        app.agent_cursors.set_thinking(id, false);
    }
}

fn fail(app: &mut FilmcraftApp, why: String) {
    finish(app, Stage::Failed(why));
}

/// Move the run along what the agents report. Every frame.
pub(crate) fn tick(app: &mut FilmcraftApp) {
    if !app.team.locked() {
        return;
    }
    let mut events = Vec::new();
    if let Some(run) = app.team.run.as_ref() {
        for (i, a) in run.agents.iter().enumerate() {
            let Some(link) = &a.link else { continue };
            loop {
                match link.rx.try_recv() {
                    Ok(e) => events.push((i, e)),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        events.push((i, CodexEvent::Exited(String::new())));
                        break;
                    }
                }
            }
        }
    }
    for (i, e) in events {
        if !app.team.locked() {
            return;
        }
        let Some(a) = app.team.run.as_mut().and_then(|r| r.agents.get_mut(i)) else { continue };
        let (role, id) = (a.role, a.role.id());
        match e {
            CodexEvent::TurnStarted => {
                a.state = AgentState::Thinking;
                app.agent_cursors.set_thinking(id, true);
            }
            CodexEvent::Activity(_) => a.state = AgentState::Editing,
            CodexEvent::AssistantDone { text, .. } => {
                a.step = crate::codex_panel::stage_tag(&text).or(a.step);
                a.last = text;
            }
            // a Tomadas failure is the shot's: it turns red and the run goes on
            CodexEvent::Error(why) if role == Role::Shots => {
                if let Some(run) = app.team.run.as_mut() {
                    shots::failed(run, &why);
                }
            }
            CodexEvent::Exited(why) if role == Role::Shots => {
                a.busy = false;
                app.agent_cursors.set_thinking(id, false);
                if let Some(run) = app.team.run.as_mut() {
                    shots::failed(run, if why.is_empty() { tl!("the model stopped") } else { &why });
                }
                turn_done(app, i);
            }
            CodexEvent::Error(why) | CodexEvent::Exited(why) => {
                let why = if why.is_empty() { tl!("the model stopped").to_string() } else { why };
                a.state = AgentState::Error(why.clone());
                fail(app, tlf!("{agent} stopped: {error}", agent = role.name(), error = why));
            }
            CodexEvent::TurnFinished => {
                a.busy = false;
                app.agent_cursors.set_thinking(id, false);
                turn_done(app, i);
            }
            _ => {}
        }
    }
    if app.team.run.as_ref().is_some_and(|r| r.stage == Stage::Working) {
        dispatch(app);
    }
}

/// Agent `i` finished its turn.
fn turn_done(app: &mut FilmcraftApp, i: usize) {
    let Some(run) = app.team.run.as_mut() else { return };
    let Some(a) = run.agents.get_mut(i) else { return };
    let (role, last) = (a.role, a.last.clone());
    match role {
        Role::Director => {
            a.state = AgentState::Ready;
            a.link = None;
            match validate_plan(&last) {
                Ok(plan) => {
                    let shots = run.start.shots;
                    run.tasks =
                        plan.tarefas.iter().map(|t| if t.role() == Some(Role::Shots) && !shots { TaskState::Skipped } else { TaskState::Pending }).collect();
                    run.plan = Some(plan);
                    run.stage = Stage::Working;
                }
                Err(e) => fail(app, e),
            }
        }
        Role::Reviewer => {
            a.state = AgentState::Ready;
            match validate_review(&last) {
                Ok(fixes) if fixes.is_empty() => finish(app, Stage::Done),
                Ok(fixes) => {
                    let Some(plan) = run.plan.as_mut() else { return };
                    if plan.tarefas.len() + fixes.len() > MAX_TASKS {
                        return finish(app, Stage::Done);
                    }
                    run.tasks.extend(fixes.iter().map(|_| TaskState::Pending));
                    plan.tarefas.extend(fixes);
                    run.stage = Stage::Working;
                }
                Err(e) => fail(app, e),
            }
        }
        _ => {
            let task = a.task.take();
            if role == Role::Shots {
                // the shot's process ends with its shot
                a.link = None;
            }
            if let Some(j) = task
                && let Some(t) = run.tasks.get_mut(j)
            {
                *t = TaskState::Done;
                if role == Role::Shots {
                    shots::finished(run, j);
                }
            }
        }
    }
}

/// Hand each ready task to its agent (opening it the first time), then review or end.
fn dispatch(app: &mut FilmcraftApp) {
    let Some(run) = app.team.run.as_ref() else { return };
    let Some(plan) = run.plan.as_ref() else { return };
    let done = |d: &usize| matches!(run.tasks.get(*d), Some(TaskState::Done | TaskState::Skipped));
    let ready: Vec<(usize, Role)> = plan
        .tarefas
        .iter()
        .enumerate()
        .filter(|(j, t)| run.tasks.get(*j) == Some(&TaskState::Pending) && t.depende_de.iter().all(done))
        .filter_map(|(j, t)| Some((j, t.role()?)))
        .collect();
    // shots start only once the user confirmed them, within the run's limit
    let shot_tasks: Vec<usize> = ready.iter().filter(|(_, r)| *r == Role::Shots).map(|(j, _)| *j).collect();
    let go = if shot_tasks.is_empty() { Vec::new() } else { shots::gate(app, &shot_tasks) };
    for (j, role) in ready {
        if role == Role::Shots && !go.contains(&j) {
            continue;
        }
        let Some(run) = app.team.run.as_ref() else { return };
        let i = match run.agents.iter().position(|a| a.role == role) {
            Some(i) if run.agents.get(i).is_some_and(|a| a.busy) => continue,
            Some(i) if run.agents.get(i).is_some_and(|a| a.link.is_none()) => match launch(app, role) {
                Ok(i) => i,
                Err(e) => return fail(app, e),
            },
            Some(i) => i,
            None => match launch(app, role) {
                Ok(i) => i,
                Err(e) => return fail(app, e),
            },
        };
        let Some(run) = app.team.run.as_mut() else { return };
        let text = task_prompt(run, role, j);
        if let (Some(t), Some(a)) = (run.tasks.get_mut(j), run.agents.get_mut(i)) {
            *t = TaskState::Running;
            a.task = Some(j);
        }
        if role == Role::Shots {
            shots::started(run, j);
        }
        send(app, i, text);
        if !app.team.locked() {
            return;
        }
    }
    let Some(run) = app.team.run.as_mut() else { return };
    let tasks = &run.tasks;
    for a in run.agents.iter_mut().filter(|a| a.role.edits() && !a.busy && !matches!(a.state, AgentState::Error(_))) {
        let left = run
            .plan
            .iter()
            .flat_map(|p| p.tarefas.iter().enumerate())
            .any(|(j, t)| t.role() == Some(a.role) && matches!(tasks.get(j), Some(TaskState::Pending | TaskState::Running)));
        a.state = if left { AgentState::Waiting } else { AgentState::Ready };
    }
    let all_done = run.tasks.iter().all(|t| matches!(t, TaskState::Done | TaskState::Skipped));
    if !all_done || run.agents.iter().any(|a| a.busy) {
        return;
    }
    if run.reviews >= MAX_REVIEWS {
        return finish(app, Stage::Done);
    }
    run.reviews += 1;
    run.stage = Stage::Reviewing(run.reviews);
    let text = fill(REVIEWER, &[("briefing", &run.start.briefing)]);
    let i = match run.agents.iter().position(|a| a.role == Role::Reviewer) {
        Some(i) => i,
        None => match launch(app, Role::Reviewer) {
            Ok(i) => i,
            Err(e) => return fail(app, e),
        },
    };
    send(app, i, text);
}

/// Every frame: the run moves on and, while it works, the editor is locked.
pub(crate) fn show(app: &mut FilmcraftApp, ctx: &egui::Context) {
    shots::poll(app, ctx);
    tick(app);
    shots::paint(app, ctx);
    if app.team.locked() {
        crate::create_ai::lock(app, ctx);
        shots::dialog(app, ctx);
    }
}

#[cfg(test)]
mod tests;
