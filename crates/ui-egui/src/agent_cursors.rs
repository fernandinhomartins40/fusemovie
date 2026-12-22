//! One real cursor per agent. A cursor moves only when its agent ran a command ([`observe`], called
//! after the command ran, for `ok` replies only) and goes where that command's effect is: the clip or
//! cut on the Timeline, the layer in the Program monitor, the exact point of a click. Nothing here is
//! scripted: with no command the target never changes and the cursor stays where it is.
//!
//! [`paint`] draws all cursors above everything on the tooltip layer, takes no input, and asks for
//! repaints only while a cursor moves or an agent is thinking. Create with AI is a team of one
//! (`create_ai::CURSOR`): its untagged requests during a run go to that cursor.

use egui::{Color32, Context, Pos2, Rect, Stroke, pos2, vec2};
use filmcraft_project::{ClipId, Sequence, TrackId};
use filmcraft_time::Tick;
use serde_json::Value;

use crate::FilmcraftApp;
use crate::theme::Tokens;

/// The agent id the chat's requests carry, with either provider (Claude Code or Codex).
pub const CHAT_AGENT: &str = "chat";

/// The balloon holds at most this many characters.
const BALLOON_MAX: usize = 40;
/// How far a cursor is moved aside when another one already points at the same place.
const SPREAD: f32 = 18.0;

/// A place on the Timeline: a time, on a track when the command names one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub time: Tick,
    pub track: Option<TrackId>,
}

/// Where a command's effect is, resolved to the screen at every frame (panels scroll and resize).
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// The clip or cut on the Timeline.
    Timeline(Spot),
    /// A graphic layer in the Program monitor (the picture when the layer isn't named or drawn).
    Layer { clip: Option<u64>, layer: Option<u64> },
    /// An exact point on the screen (`ui.click`, `ui.drag`, `ui.scroll`).
    Screen(Pos2),
}

struct AgentCursor {
    id: String,
    name: String,
    color: Color32,
    place: Option<Place>,
    label: String,
    thinking: bool,
    /// Where it is drawn now.
    at: Option<Pos2>,
    /// When its target last changed, for the ring.
    landed: f64,
}

/// What a test or the team panel can see of a cursor.
#[derive(Clone, Debug, PartialEq)]
pub struct CursorView {
    pub place: Option<Place>,
    pub at: Option<Pos2>,
    pub label: String,
    pub thinking: bool,
}

/// The cursors of the agents working on the project, in registration order.
#[derive(Default)]
pub struct AgentCursors {
    list: Vec<AgentCursor>,
}

impl AgentCursors {
    /// Add agent `id` with its name and colour (`Tokens::agent`), or rename and recolour it.
    pub fn register(&mut self, id: &str, name: &str, color: Color32) {
        if let Some(c) = self.list.iter_mut().find(|c| c.id == id) {
            c.name = name.to_string();
            c.color = color;
        } else {
            self.list.push(AgentCursor { id: id.into(), name: name.into(), color, place: None, label: String::new(), thinking: false, at: None, landed: 0.0 });
        }
    }

    pub fn unregister(&mut self, id: &str) {
        self.list.retain(|c| c.id != id);
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    /// The model is thinking: the balloon says so and the arrow stays where it is.
    pub fn set_thinking(&mut self, id: &str, thinking: bool) {
        if let Some(c) = self.list.iter_mut().find(|c| c.id == id) {
            c.thinking = thinking;
        }
    }

    pub fn view(&self, id: &str) -> Option<CursorView> {
        self.list.iter().find(|c| c.id == id).map(|c| CursorView { place: c.place.clone(), at: c.at, label: c.label.clone(), thinking: c.thinking })
    }

    /// What the balloon says, when nothing else is going on.
    pub fn set_label(&mut self, id: &str, label: &str) {
        if let Some(c) = self.list.iter_mut().find(|c| c.id == id) {
            c.label = clip_text(label);
        }
    }

    pub fn is_registered(&self, id: &str) -> bool {
        self.list.iter().any(|c| c.id == id)
    }
}

/// The colour of the `i`-th agent: amber, violet, cyan, pink, green, then around again.
pub fn agent_color(t: &Tokens, i: usize) -> Color32 {
    t.agent[i % t.agent.len()]
}

/// At most [`BALLOON_MAX`] characters, with an ellipsis when cut.
fn clip_text(s: &str) -> String {
    if s.chars().count() <= BALLOON_MAX {
        return s.to_string();
    }
    let mut out: String = s.chars().take(BALLOON_MAX - 1).collect();
    out.push('…');
    out
}

/// What the user sees for an edit; `None` for commands that only read.
pub(crate) fn edit_label(command: &str) -> Option<&'static str> {
    let area = command.split('.').next().unwrap_or(command);
    Some(match (area, command) {
        (_, "file.import" | "mediaBrowser.import") => tl!("Importing"),
        (_, "timeline.place" | "source.insert" | "source.overwrite") => tl!("Placing a clip"),
        (_, "team.shot") => tl!("Generating a shot"),
        (_, "timeline.razor") => tl!("Cutting"),
        (_, "transcript.createCaptions") | ("captions", _) => tl!("Captions"),
        (_, c) if c.contains("Transition") => tl!("Transition"),
        ("graphics", _) => tl!("Writing the title"),
        ("lumetri" | "color", _) => tl!("Adjusting the color"),
        ("effects", _) => tl!("Applying an effect"),
        (_, "clip.audioGain") | ("audio" | "essentialSound", _) => tl!("Adjusting the audio"),
        ("timeline", _) => tl!("Adjusting"),
        _ => return None,
    })
}

/// A track as commands name it: its id, or "V2" / "A1".
fn track_in(seq: &Sequence, v: Option<&Value>) -> Option<TrackId> {
    let v = v?;
    if let Some(id) = v.as_u64() {
        return seq.track(TrackId(id)).map(|t| t.id);
    }
    let mut chars = v.as_str()?.chars();
    let tracks = match chars.next()? {
        'v' | 'V' => &seq.video_tracks,
        'a' | 'A' => &seq.audio_tracks,
        _ => return None,
    };
    let i: usize = chars.as_str().parse().ok()?;
    tracks.get(i.checked_sub(1)?).map(|t| t.id)
}

/// Where on the Timeline a command's own parameters point, if they say: the clip it names, else
/// its time (`time` ticks, `frame` or `seconds`) and `track`.
pub(crate) fn spot_in(app: &FilmcraftApp, params: &Value) -> Option<Spot> {
    let seq = app.session.active_sequence()?;
    let clip =
        params.get("clip").and_then(Value::as_u64).or_else(|| params.get("clips").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_u64));
    if let Some((track, it)) = clip.and_then(|c| seq.find_item(ClipId(c))) {
        let time = if params.get("edge").and_then(Value::as_str) == Some("out") { it.end() } else { it.start };
        return Some(Spot { time, track: Some(track) });
    }
    let time = if let Some(t) = params.get("time").and_then(Value::as_i64) {
        Some(Tick(t))
    } else if let Some(f) = params.get("frame").and_then(Value::as_i64) {
        Some(app.session.sequence_rate().tick_of(f))
    } else {
        params.get("seconds").and_then(Value::as_f64).filter(|s| s.is_finite()).map(Tick::from_seconds_f64)
    };
    let track = track_in(seq, params.get("track"));
    if time.is_none() && track.is_none() {
        return None;
    }
    Some(Spot { time: time.unwrap_or_else(|| app.session.playhead()), track })
}

/// A Timeline place on the screen, from the Timeline's last layout; `None` while it isn't drawn.
pub(crate) fn spot_pos(app: &FilmcraftApp, spot: Spot) -> Option<Pos2> {
    let layout = app.tl.layout.as_ref()?;
    let c = layout.content;
    let x = layout.x_of(spot.time);
    let x = if x.is_finite() { x.max(c.left()).min(c.right().max(c.left())) } else { c.left() };
    let row = spot.track.and_then(|t| layout.rows.iter().find(|r| r.track == t)).map(|r| layout.shown(r)).filter(|r| r.height() > 0.0);
    Some(pos2(x, row.map_or(c.center().y, |r| r.center().y)))
}

fn element_rect(e: &crate::automation::Element) -> Rect {
    Rect::from_min_size(pos2(e.rect[0], e.rect[1]), vec2(e.rect[2], e.rect[3]))
}

/// The layer's box in the Program monitor (registered by the graphics overlay), else the picture.
fn layer_pos(app: &FilmcraftApp, clip: Option<u64>, layer: Option<u64>) -> Option<Pos2> {
    let exact = clip.zip(layer).and_then(|(c, l)| app.auto.find(&format!("program.layer.{c}.{l}")));
    let of_clip = || clip.and_then(|c| app.auto.query(&format!("program.layer.{c}.")).into_iter().next());
    exact.or_else(of_clip).or_else(|| app.auto.find("program.picture")).map(|e| element_rect(e).center())
}

fn resolve(app: &FilmcraftApp, place: &Place) -> Option<Pos2> {
    match place {
        Place::Timeline(spot) => spot_pos(app, *spot),
        Place::Layer { clip, layer } => layer_pos(app, *clip, *layer),
        Place::Screen(p) => Some(*p),
    }
}

/// The cursor a request belongs to: the chat's and untagged ones go to Create with AI's while it
/// works (it drives the chat), else the chat's goes to the chat's own cursor; team agents keep theirs.
fn owner(app: &mut FilmcraftApp, agent: Option<&str>) -> Option<String> {
    if let Some(id) = agent.filter(|id| *id != CHAT_AGENT) {
        return Some(id.to_string());
    }
    if app.create_ai.working() {
        let color = app.tokens.accent;
        app.agent_cursors.register(crate::create_ai::CURSOR, tl!("Create with AI"), color);
        return Some(crate::create_ai::CURSOR.to_string());
    }
    agent.map(|_| chat_cursor(app))
}

/// Register the chat's cursor, named after the AI that answers, and return its id.
pub(crate) fn chat_cursor(app: &mut FilmcraftApp) -> String {
    let (name, color) = (crate::codex_panel::provider_name(app), app.tokens.accent);
    app.agent_cursors.register(CHAT_AGENT, name, color);
    CHAT_AGENT.to_string()
}

/// The command `agent` just ran, with the `reply` it got, moves its cursor to the effect's place and
/// changes its balloon. Replies that failed, and agents that aren't registered, change nothing.
pub fn observe(app: &mut FilmcraftApp, ctx: &Context, agent: Option<&str>, method: &str, params: &Value, reply: &Value) {
    if reply.get("ok") != Some(&Value::Bool(true)) {
        return;
    }
    let Some(id) = owner(app, agent) else { return };
    if !app.agent_cursors.is_registered(&id) {
        return;
    }
    let result = reply.get("result").unwrap_or(&Value::Null);
    let (place, label): (Option<Place>, &str) = match method {
        "engine.execute" | "ui.menu.invoke" => {
            let command = params.get("command").or_else(|| params.get("id")).and_then(Value::as_str).unwrap_or_default();
            let args = params.get("params").unwrap_or(&Value::Null);
            match (edit_label(command), command.split('.').next()) {
                (Some(label), Some("graphics" | "lumetri" | "color" | "effects")) => {
                    let n = |k: &str| args.get(k).and_then(Value::as_u64).or_else(|| result.get(k).and_then(Value::as_u64));
                    (Some(Place::Layer { clip: n("clip"), layer: n("layer") }), label)
                }
                (Some(label), _) => {
                    // a command may answer its place (`team.shot`: the shot's gap)
                    let spot = spot_in(app, args).or_else(|| spot_in(app, result)).unwrap_or(Spot { time: app.session.playhead(), track: None });
                    (Some(Place::Timeline(spot)), label)
                }
                (None, _) => (None, tl!("Looking at the project")),
            }
        }
        "ui.click" => (crate::control::point(app, params).ok().map(Place::Screen), tl!("Clicking")),
        "ui.drag" => (params.get("to").and_then(|to| crate::control::point(app, to).ok()).map(Place::Screen), tl!("Dragging")),
        "ui.scroll" => (crate::control::point(app, params).ok().map(Place::Screen), tl!("Scrolling")),
        "ui.renderPreview" | "ui.screenshot" => (None, tl!("Checking the frame")),
        _ => return,
    };
    let now = app.now();
    if let Some(c) = app.agent_cursors.list.iter_mut().find(|c| c.id == id) {
        c.label = clip_text(label);
        c.thinking = false;
        if place.is_some() {
            c.place = place;
            c.landed = now;
        }
    }
    ctx.request_repaint();
}

/// Draw every cursor. Takes no input; repaints only while something moves or thinks.
pub fn paint(app: &mut FilmcraftApp, ctx: &Context) {
    if app.agent_cursors.list.is_empty() {
        return;
    }
    let (now, t) = (app.now(), app.tokens);
    let mut goals: Vec<Option<Pos2>> = app.agent_cursors.list.iter().map(|c| c.place.as_ref().and_then(|p| resolve(app, p))).collect();
    // two cursors never hide each other: a later one pointing at the same place steps aside
    for i in 0..goals.len() {
        let Some(mut g) = goals[i] else { continue };
        while goals[..i].iter().flatten().any(|o| o.distance(g) < 6.0) {
            g += vec2(SPREAD, SPREAD);
        }
        goals[i] = Some(g);
    }
    let dt = ctx.input(|i| i.stable_dt).min(0.1);
    let k = 1.0 - (-dt * 9.0).exp();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("agent-cursors")));
    let (mut moving, mut thinking) = (false, false);
    for (c, goal) in app.agent_cursors.list.iter_mut().zip(goals) {
        let Some(goal) = goal else { continue };
        let at = c.at.unwrap_or(goal);
        let pos = at + (goal - at) * k;
        // close enough: land, so a settled cursor is exactly still
        let pos = if pos.distance(goal) < 0.5 { goal } else { pos };
        c.at = Some(pos);
        let ring = ((now - c.landed) / 0.45) as f32;
        moving |= pos.distance(goal) > 0.5 || ring < 1.0;
        thinking |= c.thinking;
        if ring < 1.0 && pos.distance(goal) < 12.0 {
            p.circle_stroke(goal, 6.0 + ring * 22.0, Stroke::new(1.5, c.color.gamma_multiply(1.0 - ring)));
        }
        paint_pointer(&p, pos, c.color, t.agent_ink);
        let name = p.layout_no_wrap(c.name.clone(), Tokens::semibold(12.0), t.agent_ink);
        let pill = Rect::from_min_size(pos + vec2(16.0, 18.0), name.size() + vec2(14.0, 6.0));
        p.rect_filled(pill, 9.0, c.color);
        p.galley(pill.min + vec2(7.0, 3.0), name, t.agent_ink);
        let text = if c.thinking { format!("{}{}", tl!("Thinking"), ".".repeat((now * 3.0) as usize % 3 + 1)) } else { c.label.clone() };
        if !text.is_empty() {
            let line = p.layout_no_wrap(text, Tokens::ui(11.0), t.agent_bubble_text);
            let bubble = Rect::from_min_size(pill.left_bottom() + vec2(0.0, 4.0), line.size() + vec2(12.0, 6.0));
            p.rect_filled(bubble.translate(vec2(0.0, 1.0)), 7.0, Color32::from_black_alpha(50));
            p.rect_filled(bubble, 7.0, t.agent_bubble);
            p.galley(bubble.min + vec2(6.0, 3.0), line, t.agent_bubble_text);
        }
    }
    if moving {
        ctx.request_repaint();
    } else if thinking {
        ctx.request_repaint_after(std::time::Duration::from_millis(300));
    }
}

/// An arrow with its tip at `tip`: filled, a 1.5 px outline and a soft shadow under it.
fn paint_pointer(p: &egui::Painter, tip: Pos2, fill: Color32, line: Color32) {
    let arrow = |origin: Pos2, fill: Color32, stroke: Stroke| {
        let pts: Vec<Pos2> =
            [(0.0, 0.0), (0.0, 17.0), (4.5, 13.0), (8.0, 20.0), (11.0, 18.5), (7.5, 12.0), (13.0, 12.0)].iter().map(|&(x, y)| origin + vec2(x, y)).collect();
        p.add(egui::Shape::convex_polygon(pts[..3].to_vec(), fill, Stroke::NONE));
        p.add(egui::Shape::convex_polygon(vec![pts[0], pts[2], pts[5], pts[6]], fill, Stroke::NONE));
        p.add(egui::Shape::convex_polygon(vec![pts[2], pts[3], pts[4], pts[5]], fill, Stroke::NONE));
        let mut outline = pts;
        outline.push(origin);
        p.add(egui::Shape::line(outline, stroke));
    };
    let shadow = Color32::from_black_alpha(70);
    arrow(tip + vec2(1.5, 2.0), shadow, Stroke::new(1.5, shadow));
    arrow(tip, fill, Stroke::new(1.5, line));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_balloon_is_cut_at_forty_characters() {
        assert_eq!(clip_text("Cutting"), "Cutting");
        let long = "x".repeat(60);
        let cut = clip_text(&long);
        assert_eq!(cut.chars().count(), BALLOON_MAX);
        assert!(cut.ends_with('…'));
        assert_eq!(clip_text(&"é".repeat(40)).chars().count(), 40);
    }

    #[test]
    fn register_renames_and_unregister_removes() {
        let mut c = AgentCursors::default();
        c.register("a", "Montador", Color32::RED);
        c.register("a", "Editor", Color32::BLUE);
        c.register("b", "Grafismo", Color32::GREEN);
        assert_eq!(c.list.len(), 2);
        assert_eq!(c.list[0].name, "Editor");
        c.set_thinking("b", true);
        assert!(c.view("b").is_some_and(|v| v.thinking));
        c.unregister("a");
        assert!(c.view("a").is_none());
        c.clear();
        assert!(c.list.is_empty());
    }

    #[test]
    fn failed_replies_and_unknown_agents_move_nothing() {
        let mut app = FilmcraftApp::new_classic(filmcraft_engine::Session::default());
        let ctx = Context::default();
        app.agent_cursors.register("a", "A", Color32::RED);
        let p = serde_json::json!({"x": 10.0, "y": 20.0});
        observe(&mut app, &ctx, Some("a"), "ui.click", &p, &serde_json::json!({"ok": false, "error": "no"}));
        observe(&mut app, &ctx, Some("ghost"), "ui.click", &p, &serde_json::json!({"ok": true}));
        assert_eq!(app.agent_cursors.view("a").and_then(|v| v.place), None);
        observe(&mut app, &ctx, Some("a"), "ui.click", &p, &serde_json::json!({"ok": true}));
        assert_eq!(app.agent_cursors.view("a").and_then(|v| v.place), Some(Place::Screen(pos2(10.0, 20.0))));
        // a command without a place changes the balloon only
        observe(&mut app, &ctx, Some("a"), "ui.renderPreview", &serde_json::json!({}), &serde_json::json!({"ok": true}));
        let v = app.agent_cursors.view("a").unwrap();
        assert_eq!((v.place, v.label.as_str()), (Some(Place::Screen(pos2(10.0, 20.0))), "Checking the frame"));
    }
}
