//! Headless runs of the agent team (docs/fusemovie/PLANO.md 3.3 and 10) with a simulated model: each
//! agent is a fake backend that answers with recorded turns and sends the real editor commands,
//! tagged with its `--agent` id, through the control channel, as the MCP bridge does.

use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use filmcraft_engine::Session;
use filmcraft_engine::project::Project;
use filmcraft_ui_egui::FilmcraftApp;
use filmcraft_ui_egui::codex_panel::{CodexEvent, CodexLink, CodexRequest, Provider};
use filmcraft_ui_egui::control::ControlRequest;
use filmcraft_ui_egui::i18n::Language;
use filmcraft_ui_egui::team::{self, AgentSpec, Recipe, Stage, TeamStart};
use serde_json::{Value, json};

/// One recorded turn of an agent.
#[derive(Default, Clone)]
struct Turn {
    commands: Vec<(&'static str, Value)>,
    text: String,
    /// The model dies after its commands.
    crash: bool,
    /// The turn never ends (until the process is stopped).
    hang: bool,
}

fn says(text: &str) -> Turn {
    Turn { text: text.into(), ..Default::default() }
}

fn edits(commands: Vec<(&'static str, Value)>) -> Turn {
    Turn { commands, text: "[[3]] done".into(), ..Default::default() }
}

fn exec(command: &str, params: Value) -> (&'static str, Value) {
    ("engine.execute", json!({"command": command, "params": params}))
}

#[derive(Default, Clone)]
struct Shared {
    script: Arc<Mutex<HashMap<&'static str, VecDeque<Turn>>>>,
    /// (agent, command, reply)
    log: Arc<Mutex<Vec<(String, String, Value)>>>,
    /// Agents whose process was ended by the app, and when.
    closed: Arc<Mutex<Vec<(String, Instant)>>>,
}

impl Shared {
    fn script(&self, agent: &'static str, turns: Vec<Turn>) {
        self.script.lock().unwrap().insert(agent, turns.into());
    }
    fn log(&self) -> Vec<(String, String, Value)> {
        self.log.lock().unwrap().clone()
    }
}

/// The simulated model: a thread per agent.
fn fake(control: Sender<ControlRequest>, shared: Shared) -> team::TeamStartFn {
    Box::new(move |spec: &AgentSpec| {
        assert_eq!(spec.provider, Provider::Claude);
        let (ui_tx, ui_rx) = channel::<CodexRequest>();
        let (ev_tx, ev_rx) = channel::<CodexEvent>();
        let (control, shared, id) = (control.clone(), shared.clone(), spec.id);
        std::thread::spawn(move || {
            while let Ok(r) = ui_rx.recv() {
                let CodexRequest::Send { .. } = r else { continue };
                let turn = shared.script.lock().unwrap().get_mut(id).and_then(VecDeque::pop_front).unwrap_or_else(|| says("nothing to do"));
                let _ = ev_tx.send(CodexEvent::TurnStarted);
                for (method, params) in turn.commands {
                    let _ = ev_tx.send(CodexEvent::Activity(method.into()));
                    let command = params["command"].as_str().unwrap_or(method).to_string();
                    let (mut req, reply) = ControlRequest::new(method, params);
                    req.agent = Some(id.into());
                    if control.send(req).is_err() {
                        return;
                    }
                    let v = reply.recv_timeout(Duration::from_secs(30)).unwrap_or(json!({"ok": false, "error": "no reply"}));
                    shared.log.lock().unwrap().push((id.into(), command, v));
                }
                if turn.crash {
                    let _ = ev_tx.send(CodexEvent::Exited("the model crashed".into()));
                    return;
                }
                if turn.hang {
                    continue;
                }
                let _ = ev_tx.send(CodexEvent::AssistantDone { item: "m".into(), text: turn.text });
                let _ = ev_tx.send(CodexEvent::TurnFinished);
            }
            shared.closed.lock().unwrap().push((id.into(), Instant::now()));
        });
        Ok(CodexLink { tx: ui_tx, rx: ev_rx })
    })
}

struct Driver {
    harness: Harness<'static, FilmcraftApp>,
    shared: Shared,
    start: Arc<Project>,
}

impl Driver {
    fn new() -> Self {
        let mut s = Session::default();
        s.execute("file.openDemoProject", json!({})).unwrap();
        let (tx, rx) = channel();
        let shared = Shared::default();
        let mut app = FilmcraftApp::new(s).with_control(rx);
        app.hooks.team = Some(fake(tx, shared.clone()));
        app.ui.language = Language::PtBr;
        app.session.prefs.general.interface_language = "pt-br".into();
        let start = app.session.project.clone();
        let harness = Harness::builder().with_size(egui::vec2(1600.0, 980.0)).with_step_dt(1.0 / 60.0).with_max_steps(10_000).build_eframe(move |_| app);
        let mut d = Driver { harness, shared, start };
        d.frames(4);
        d
    }

    fn english(&mut self) {
        self.app().ui.language = Language::En;
        self.app().session.prefs.general.interface_language = "en".into();
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.harness.step();
        }
    }

    fn app(&mut self) -> &mut FilmcraftApp {
        self.harness.state_mut()
    }

    fn stage(&self) -> Stage {
        team::view(self.harness.state()).map(|v| v.stage).unwrap_or(Stage::Planning)
    }

    fn start(&mut self) {
        let s = TeamStart {
            briefing: "Reel da Marina".into(),
            recipe: Recipe::TalkingReel,
            duration_s: 30.0,
            format: "9:16".into(),
            provider: Provider::Claude,
            shots: false,
        };
        team::start(self.app(), s).unwrap();
    }

    /// Frames until `done` (or 30 s of real time).
    fn until(&mut self, mut done: impl FnMut(&mut Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(30);
        while !done(self) {
            assert!(Instant::now() < end, "timed out at stage {:?}", self.stage());
            self.frames(1);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn run_to_end(&mut self) -> Stage {
        self.start();
        self.until(|d| !d.harness.state().team.locked());
        self.stage()
    }

    fn ids(&self) -> Ids {
        let seq = self.harness.state().session.active_sequence().unwrap();
        let v1 = &seq.video_tracks[0].items[0];
        let ov = &seq.video_tracks[1].items[0];
        Ids {
            v1: v1.id.0,
            v1_mid: v1.start.0 + (v1.end().0 - v1.start.0) / 2,
            v2: ov.id.0,
            v2_mid: ov.start.0 + (ov.end().0 - ov.start.0) / 2,
            music: seq.audio_tracks[1].items[0].id.0,
            a1: seq.audio_tracks[0].items[0].id.0,
        }
    }

    /// Track `kind`/`i` of the active sequence, now and at the start.
    fn track(&self, video: bool, i: usize) -> (Option<filmcraft_engine::project::Track>, Option<filmcraft_engine::project::Track>) {
        let get = |p: &Project| {
            let id = self.harness.state().session.state.active_sequence?;
            let s = p.sequence(id)?;
            (if video { &s.video_tracks } else { &s.audio_tracks }).get(i).cloned()
        };
        (get(&self.harness.state().session.project), get(&self.start))
    }

    fn changed(&self, video: bool, i: usize) -> bool {
        let (now, start) = self.track(video, i);
        now != start
    }
}

struct Ids {
    v1: u64,
    v1_mid: i64,
    v2: u64,
    v2_mid: i64,
    music: u64,
    a1: u64,
}

fn plan(tasks: &[(&str, &[usize])]) -> Turn {
    let t: Vec<Value> = tasks.iter().map(|(role, deps)| json!({"papel": role, "descricao": format!("{role} work"), "depende_de": deps})).collect();
    says(&format!("[[2]] Plano:\n{}", json!({"duracao_alvo": 30, "tarefas": t})))
}

#[test]
fn a_team_run_builds_a_reel_and_nobody_edits_outside_its_tracks() {
    let mut d = Driver::new();
    let ids = d.ids();
    let sh = d.shared.clone();
    sh.script("diretor", vec![plan(&[("Montador", &[]), ("Grafismo", &[0]), ("Som", &[0]), ("Cor", &[0])])]);
    sh.script(
        "montador",
        vec![edits(vec![
            exec("timeline.razor", json!({"time": ids.v1_mid, "track": "V1"})),
            // on purpose: a title is Grafismo's work
            exec("graphics.newText", json!({"text": "Intrusa", "track": 1})),
        ])],
    );
    sh.script(
        "grafismo",
        vec![
            edits(vec![exec("graphics.newText", json!({"text": "Abertura", "track": 2, "time": 0}))]),
            edits(vec![exec("timeline.razor", json!({"time": ids.v2_mid, "clip": ids.v2}))]),
        ],
    );
    sh.script("som", vec![edits(vec![exec("clip.audioGain", json!({"clips": [ids.music], "db": -6}))])]);
    sh.script("cor", vec![edits(vec![exec("lumetri.setSection", json!({"clip": ids.v1, "section": "basic"}))])]);
    sh.script("revisor", vec![says(r#"{"problemas": [{"trilha": "V2", "descricao": "O título some cedo."}]}"#), says(r#"{"problemas": []}"#)]);

    assert_eq!(d.run_to_end(), Stage::Done);
    let log = d.shared.log();
    let refused: Vec<_> = log.iter().filter(|(_, _, v)| v["ok"] != json!(true)).collect();
    assert_eq!(refused.len(), 1, "{log:#?}");
    let (who, command, reply) = refused[0];
    assert_eq!((who.as_str(), command.as_str()), ("montador", "graphics.newText"));
    assert_eq!(reply["error"], json!("a trilha V2 é do Grafismo"));
    assert_eq!(log.len(), 6, "every recorded command was sent: {log:#?}");
    // the Reviewer's finding went back to Grafismo, and the review ran twice
    assert_eq!(log.iter().filter(|(who, ..)| who == "grafismo").count(), 2);
    let view = team::view(d.harness.state()).unwrap();
    assert_eq!(view.plan.unwrap().tarefas.len(), 5);
    // the cut, the titles, the music and the color are in; A1 (nobody's task) is untouched
    assert!(d.changed(true, 0) && d.changed(true, 1) && d.changed(false, 1));
    assert!(!d.changed(false, 0));
    assert!(!d.harness.state().team.locked(), "the end unlocks the editor");
}

#[test]
fn an_invalid_director_plan_ends_the_run_with_a_clear_error() {
    let mut d = Driver::new();
    d.english();
    d.shared.script("diretor", vec![says("I could not make a plan, sorry.")]);
    let Stage::Failed(why) = d.run_to_end() else { panic!("{:?}", d.stage()) };
    assert_eq!(why, "The Director's plan is invalid: there is no JSON in the answer");
    assert!(d.shared.log().is_empty());
    assert!(!d.changed(true, 0));
}

#[test]
fn when_the_model_dies_every_cursor_stays_where_it_was() {
    let mut d = Driver::new();
    d.english();
    let ids = d.ids();
    let sh = d.shared.clone();
    sh.script("diretor", vec![plan(&[("Grafismo", &[]), ("Montador", &[0])])]);
    sh.script("grafismo", vec![edits(vec![exec("graphics.newText", json!({"text": "Abertura", "track": 2, "time": 0}))])]);
    let crash = Turn { commands: vec![exec("timeline.razor", json!({"time": ids.v1_mid, "track": "V1"}))], crash: true, ..Default::default() };
    sh.script("montador", vec![crash]);
    let Stage::Failed(why) = d.run_to_end() else { panic!("{:?}", d.stage()) };
    assert!(why.starts_with("Editor stopped"), "{why}");
    d.frames(60);
    let views = |d: &Driver| ["grafismo", "montador"].map(|id| d.harness.state().agent_cursors.view(id).unwrap());
    let before = views(&d);
    assert!(before.iter().all(|v| v.place.is_some() && !v.thinking), "{before:?}");
    d.frames(120);
    for (a, b) in before.iter().zip(&views(&d)) {
        assert_eq!((&a.place, &a.label), (&b.place, &b.label), "a target changed with no command");
        assert!(a.at.unwrap().distance(b.at.unwrap()) < 6.0, "a cursor moved with no command");
    }
}

#[test]
fn stop_ends_every_agent_process_within_two_seconds() {
    let mut d = Driver::new();
    let ids = d.ids();
    let sh = d.shared.clone();
    let hang = |c| Turn { commands: vec![c], hang: true, ..Default::default() };
    sh.script("diretor", vec![plan(&[("Montador", &[]), ("Grafismo", &[]), ("Som", &[]), ("Cor", &[])])]);
    sh.script("montador", vec![hang(exec("timeline.razor", json!({"time": ids.v1_mid, "track": "V1"})))]);
    sh.script("grafismo", vec![hang(exec("graphics.newText", json!({"text": "T", "track": 2, "time": 0})))]);
    sh.script("som", vec![hang(exec("clip.audioGain", json!({"clips": [ids.music], "db": -3})))]);
    sh.script("cor", vec![hang(exec("lumetri.setSection", json!({"clip": ids.v1, "section": "basic"})))]);
    d.start();
    d.until(|d| d.shared.log().len() == 4);
    assert!(d.harness.state().team.locked());
    let stopped = Instant::now();
    team::stop(d.app());
    assert_eq!(d.stage(), Stage::Stopped);
    assert!(!d.harness.state().team.locked());
    let end = stopped + Duration::from_secs(2);
    while d.shared.closed.lock().unwrap().len() < 5 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut closed: Vec<String> = d.shared.closed.lock().unwrap().iter().map(|(id, _)| id.clone()).collect();
    closed.sort();
    assert_eq!(closed, ["cor", "diretor", "grafismo", "montador", "som"]);
}

#[test]
fn undoing_one_agent_takes_back_only_its_edits() {
    let mut d = Driver::new();
    d.english();
    let ids = d.ids();
    let sh = d.shared.clone();
    // Montador and Grafismo edit at the same time; Cor colors V1 after Montador
    sh.script("diretor", vec![plan(&[("Montador", &[]), ("Grafismo", &[]), ("Cor", &[0])])]);
    sh.script(
        "montador",
        vec![edits(vec![exec("timeline.razor", json!({"time": ids.v1_mid, "track": "V1"})), exec("clip.audioGain", json!({"clips": [ids.a1], "db": -4}))])],
    );
    sh.script(
        "grafismo",
        vec![edits(vec![
            exec("graphics.newText", json!({"text": "Abertura", "track": 2, "time": 0})),
            exec("timeline.razor", json!({"time": ids.v2_mid, "clip": ids.v2})),
        ])],
    );
    sh.script("cor", vec![edits(vec![exec("lumetri.setSection", json!({"clip": ids.v1, "section": "basic"}))])]);
    sh.script("revisor", vec![says(r#"{"problemas": []}"#)]);
    assert_eq!(d.run_to_end(), Stage::Done);
    assert!(d.shared.log().iter().all(|(_, _, v)| v["ok"] == json!(true)), "{:#?}", d.shared.log());
    assert!(d.changed(true, 0), "V1");
    assert!(d.changed(false, 0), "A1");
    assert!(d.changed(true, 1), "V2");

    // Cor changed V1 after Montador: undoing Montador now would undo the color too
    let e = team::undo_agent(d.app(), "montador").unwrap_err();
    assert_eq!(e, "Another edit changed V1 after Editor: undo that first.");
    assert_eq!(team::undo_agent(d.app(), "cor"), Ok(1));
    assert_eq!(team::undo_agent(d.app(), "montador"), Ok(2));
    assert!(!d.changed(true, 0) && !d.changed(false, 0), "Montador's tracks are back");
    assert!(d.changed(true, 1), "Grafismo's work stays");
    assert_eq!(team::undo_agent(d.app(), "grafismo"), Ok(2));
    let seq = |p: &Project| p.sequences().next().and_then(|i| p.sequence(i.id)).map(|s| (s.video_tracks.clone(), s.audio_tracks.clone()));
    assert_eq!(seq(&d.harness.state().session.project), seq(&d.start), "every agent undone: the tracks are as they started");
    assert!(team::undo_agent(d.app(), "grafismo").is_err(), "nothing left");
    // each was one undo step
    d.frames(2);
}
