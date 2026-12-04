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
    /// Every process the app opened, by agent.
    launched: Arc<Mutex<Vec<String>>>,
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
        shared.launched.lock().unwrap().push(spec.id.into());
        let (ui_tx, ui_rx) = channel::<CodexRequest>();
        let (ev_tx, ev_rx) = channel::<CodexEvent>();
        let (control, shared, id) = (control.clone(), shared.clone(), spec.id);
        std::thread::spawn(move || {
            while let Ok(r) = ui_rx.recv() {
                let CodexRequest::Send { .. } = r else { continue };
                let turn = shared.script.lock().unwrap().get_mut(id).and_then(VecDeque::pop_front).unwrap_or_else(|| says("nothing to do"));
                let _ = ev_tx.send(CodexEvent::TurnStarted);
                // `"$item"` stands for the item the last command answered (an import)
                let mut item = Value::Null;
                for (method, mut params) in turn.commands {
                    if params["params"]["item"] == json!("$item") {
                        params["params"]["item"] = item.clone();
                    }
                    let _ = ev_tx.send(CodexEvent::Activity(method.into()));
                    let command = params["command"].as_str().unwrap_or(method).to_string();
                    let (mut req, reply) = ControlRequest::new(method, params);
                    req.agent = Some(id.into());
                    if control.send(req).is_err() {
                        return;
                    }
                    let v = reply.recv_timeout(Duration::from_secs(30)).unwrap_or(json!({"ok": false, "error": "no reply"}));
                    if v["result"]["item"].is_u64() {
                        item = v["result"]["item"].clone();
                    }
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
    /// The control channel, as an agent's bridge reaches it.
    control: Sender<ControlRequest>,
}

impl Driver {
    fn new() -> Self {
        let mut s = Session::default();
        s.execute("file.openDemoProject", json!({})).unwrap();
        let (tx, rx) = channel();
        let shared = Shared::default();
        let mut app = FilmcraftApp::new(s).with_control(rx);
        app.hooks.team = Some(fake(tx.clone(), shared.clone()));
        app.ui.language = Language::PtBr;
        app.session.prefs.general.interface_language = "pt-br".into();
        let start = app.session.project.clone();
        let harness = Harness::builder().with_size(egui::vec2(1600.0, 980.0)).with_step_dt(1.0 / 60.0).with_max_steps(10_000).build_eframe(move |_| app);
        let mut d = Driver { harness, shared, start, control: tx };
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

// ---- the Tomadas agent with a simulated Higgsfield (docs/fusemovie/PLANO.md 3.6) ------------------

mod shots {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::{Path, PathBuf};

    use filmcraft_engine::project::{ItemKind, Label, MediaClip, MediaRef, SequenceSettings, TrackKind};
    use filmcraft_media::generators::GeneratorSource;
    use filmcraft_media::{DemoScene, Generator, MediaSource};
    use filmcraft_time::{FrameRate, Tick, TimeRange};
    use filmcraft_ui_egui::team::shots::{self as sh, Account, Fetched};

    const GAP: f64 = 2.0;
    const PROMPT: &str = "drone sobre a cidade ao amanhecer";

    fn tmp_dir(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("fusemovie-shots-{name}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A one-second 320×180 ProRes movie: what Higgsfield's link serves.
    fn movie(path: &Path) {
        let (w, h, rate) = (320, 180, FrameRate::FPS_24);
        let dur = rate.tick_of(24);
        let scene = DemoScene::CityNight;
        let src = GeneratorSource::new(Generator::Demo(scene), w, h, rate, dur);
        let clip = MediaClip {
            media: MediaRef::Generator(Generator::Demo(scene)),
            info: src.info().clone(),
            interpret: Default::default(),
            mark_in: None,
            mark_out: None,
            markers: vec![],
            offline: false,
            proxy: None,
            identity: None,
        };
        let mut p = Project::new("fixture");
        let item = p.add_item("scene", Label::Iris, ItemKind::Media(Box::new(clip)), None);
        let seq = p.new_sequence("s", SequenceSettings { width: w, height: h, frame_rate: rate, ..Default::default() }, 1, 0, None);
        let v = p.make_track_item(item, TrackKind::Video, Tick::ZERO, TimeRange::new(Tick::ZERO, dur), rate).unwrap();
        p.sequence_mut(seq).unwrap().video_tracks[0].items.push(v);
        let settings = filmcraft_engine::export::ExportSettings {
            format: filmcraft_engine::export::Format::ProRes,
            path: path.to_string_lossy().into_owned(),
            include_audio: false,
            ..Default::default()
        };
        let shared: filmcraft_media::SharedSource = Arc::new(src);
        let provider = move |id| (id == item).then(|| shared.clone());
        filmcraft_engine::export::export(&Arc::new(p), seq, &settings, &provider, &Default::default()).unwrap();
    }

    /// A local HTTP server for the result links: `/drone.mov` is the movie, `/page.mp4` a web page.
    fn server(movie: Vec<u8>) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let Ok(mut s) = s else { continue };
                // the whole request, so closing never resets the connection over unread bytes
                let (mut req, mut buf) = (Vec::new(), [0u8; 1024]);
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let req = String::from_utf8_lossy(&req).to_string();
                let (kind, body) =
                    if req.starts_with("GET /drone.mov ") { ("video/quicktime", movie.clone()) } else { ("text/html", b"<html>oi</html>".to_vec()) };
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(&body);
            }
        });
        port
    }

    /// The download hook: `https://shots.test/<path>` is fetched from the local server.
    fn fetch(port: u16) -> sh::FetchFn {
        Arc::new(move |url: &str| {
            let path = url.strip_prefix("https://shots.test").ok_or("unknown host")?;
            let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
            s.write_all(format!("GET {path} HTTP/1.1\r\nHost: shots.test\r\n\r\n").as_bytes()).map_err(|e| e.to_string())?;
            let mut all = Vec::new();
            s.read_to_end(&mut all).map_err(|e| e.to_string())?;
            let at = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or("no headers")?;
            let head = String::from_utf8_lossy(&all[..at]).to_string();
            let header = |k: &str| head.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().to_string());
            let body = all[at + 4..].to_vec();
            Ok(Fetched {
                content_type: header("Content-Type:").unwrap_or_default(),
                length: header("Content-Length:").and_then(|v| v.parse().ok()),
                body: Box::new(std::io::Cursor::new(body)),
            })
        })
    }

    struct Setup {
        d: Driver,
        dir: PathBuf,
    }

    /// The demo project saved in a folder, Higgsfield connected (unless `account` is false), the
    /// simulated Higgsfield link server and limit `limit`.
    fn setup(account: bool, limit: u32) -> Setup {
        let mut d = Driver::new();
        let dir = tmp_dir("run");
        let file = dir.join("drone.mov");
        movie(&file);
        let port = server(std::fs::read(&file).unwrap());
        std::fs::remove_file(&file).unwrap();
        let app = d.app();
        app.session.path = Some(dir.join("Marina.fcproj").to_string_lossy().into_owned());
        app.team.higgsfield.account = if account { Account::Connected } else { Account::NotConnected };
        app.session.prefs.plugins.higgsfield_shots_per_run = limit;
        app.hooks.fetch = Some(fetch(port));
        Setup { d, dir }
    }

    fn shot_task(at: f64) -> Value {
        json!({"papel": "Tomadas", "descricao": "Tomada aérea", "depende_de": [0], "prompt_visual": PROMPT, "duracao_s": 1, "formato": "9:16", "onde": {"trilha": "V1", "tempo": at}})
    }

    fn shot_plan(shots: usize) -> Turn {
        let mut t = vec![json!({"papel": "Montador", "descricao": "Montagem com buraco", "depende_de": []})];
        t.extend((0..shots).map(|k| shot_task(GAP + 3.0 * k as f64)));
        says(&json!({"duracao_alvo": 30, "tarefas": t}).to_string())
    }

    fn start(d: &mut Driver) {
        let s = TeamStart {
            briefing: "Reel da Marina".into(),
            recipe: Recipe::TalkingReel,
            duration_s: 30.0,
            format: "9:16".into(),
            provider: Provider::Claude,
            shots: true,
        };
        team::start(d.app(), s).unwrap();
    }

    fn launches(d: &Driver, id: &str) -> usize {
        d.shared.launched.lock().unwrap().iter().filter(|l| *l == id).count()
    }

    fn cut(d: &mut Driver) -> Turn {
        let ids = d.ids();
        edits(vec![exec("timeline.razor", json!({"time": ids.v1_mid, "track": "V1"}))])
    }

    #[test]
    fn team_shot_lands_in_its_gap_from_media_higgsfield_with_the_ai_label() {
        let Setup { mut d, dir } = setup(true, 5);
        let sh_ = d.shared.clone();
        sh_.script("diretor", vec![shot_plan(1)]);
        let c = cut(&mut d);
        sh_.script("montador", vec![c]);
        sh_.script(
            "tomadas",
            vec![edits(vec![
                exec("team.shot", json!({"progress": 0})),
                exec("team.shot", json!({"progress": 0.5})),
                exec("media.importUrl", json!({"url": "https://shots.test/drone.mov"})),
                exec("timeline.place", json!({"item": "$item", "track": "V1", "seconds": GAP, "audio": false})),
            ])],
        );
        sh_.script("revisor", vec![says(r#"{"problemas": []}"#)]);
        start(&mut d);
        // nothing is generated before the user says so
        d.until(|d| sh::asking(d.harness.state()).is_some());
        assert_eq!(sh::asking(d.harness.state()), Some(1));
        d.frames(30);
        assert_eq!(launches(&d, "tomadas"), 0, "no Tomadas process before Generate");
        sh::answer(d.app(), true, false);
        d.until(|d| !d.harness.state().team.locked());
        assert_eq!(d.stage(), Stage::Done);
        let log = d.shared.log();
        assert!(log.iter().filter(|(who, ..)| who == "tomadas").all(|(_, _, v)| v["ok"] == json!(true)), "{log:#?}");
        let item = log.iter().find(|(_, c, _)| c == "media.importUrl").and_then(|(_, _, v)| v["result"]["item"].as_u64()).unwrap();
        // the file is in the project's Media/Higgsfield folder, labelled, with its prompt
        let file = dir.join("Media").join("Higgsfield").join("drone.mov");
        assert!(file.is_file());
        let app = d.harness.state();
        let it = app.session.project.item(filmcraft_engine::project::ItemId(item)).unwrap();
        assert_eq!(it.metadata.get(sh::LABEL_KEY).map(String::as_str), Some("Gerado por IA (Higgsfield)"));
        assert_eq!(it.metadata.get(sh::PROMPT_KEY).map(String::as_str), Some(PROMPT));
        // the clip is in the gap: V1 at 2 s
        let seq = app.session.active_sequence().unwrap();
        let clip = seq.video_tracks[0].items.iter().find(|c| c.item.0 == item).unwrap();
        assert!((clip.start.0 - Tick::from_seconds_f64(GAP).0).abs() < Tick::from_seconds_f64(0.05).0, "{:?}", clip.start);
        // the placeholder is gone, the process ended with its shot, and the cursor is on the clip
        assert!(sh::placeholders(app).iter().all(|p| p.done && p.failed.is_none()));
        assert!(d.shared.closed.lock().unwrap().iter().any(|(id, _)| id == "tomadas"));
        let place = app.agent_cursors.view("tomadas").and_then(|v| v.place);
        assert!(matches!(place, Some(filmcraft_ui_egui::agent_cursors::Place::Timeline(s)) if s.time == Tick::from_seconds_f64(GAP)), "{place:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn team_shot_still_generating_shows_the_striped_placeholder_with_its_progress() {
        let Setup { mut d, dir } = setup(true, 5);
        let sh_ = d.shared.clone();
        sh_.script("diretor", vec![shot_plan(1)]);
        let c = cut(&mut d);
        sh_.script("montador", vec![c]);
        let slow = Turn { commands: vec![exec("team.shot", json!({"progress": 0.4}))], hang: true, ..Default::default() };
        sh_.script("tomadas", vec![slow]);
        start(&mut d);
        d.until(|d| sh::asking(d.harness.state()).is_some());
        sh::answer(d.app(), true, true);
        d.until(|d| sh::placeholders(d.harness.state()).first().is_some_and(|p| p.progress == Some(0.4)));
        d.frames(10);
        let p = sh::placeholders(d.harness.state()).remove(0);
        assert_eq!((p.lane.as_str(), p.start, p.prompt.as_str(), p.done, p.failed.clone()), ("V1", GAP, PROMPT, false, None));
        assert!(d.harness.state().team.locked(), "the run waits for the shot");
        let v = d.harness.state().agent_cursors.view("tomadas").unwrap();
        assert_eq!(v.label, "Gerando a tomada");
        team::stop(d.app());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn team_shot_that_fails_turns_red_and_the_editor_closes_the_gap() {
        let Setup { mut d, dir } = setup(true, 5);
        let sh_ = d.shared.clone();
        sh_.script("diretor", vec![shot_plan(1)]);
        let (a, b) = (cut(&mut d), cut(&mut d));
        sh_.script("montador", vec![a, b]);
        let fails = edits(vec![exec("team.shot", json!({"progress": 0})), exec("team.shot", json!({"failed": "créditos insuficientes", "credits": true}))]);
        sh_.script("tomadas", vec![fails]);
        sh_.script("revisor", vec![says(r#"{"problemas": []}"#)]);
        start(&mut d);
        d.until(|d| sh::asking(d.harness.state()).is_some());
        sh::answer(d.app(), true, false);
        d.until(|d| !d.harness.state().team.locked());
        assert_eq!(d.stage(), Stage::Done);
        let p = sh::placeholders(d.harness.state()).remove(0);
        assert_eq!((p.done, p.failed.as_deref()), (false, Some("créditos insuficientes")), "red, with the reason");
        assert!(d.harness.state().team.higgsfield.no_credits);
        assert!(!sh::available(d.app()), "no Tomadas in the next run until the account is checked again");
        let plan = team::view(d.harness.state()).unwrap().plan.unwrap();
        assert!(plan.tarefas.last().is_some_and(|t| t.papel == "Montador" && t.descricao.contains("close that gap")), "{plan:#?}");
        assert_eq!(d.shared.log().iter().filter(|(who, ..)| who == "montador").count(), 2, "the Montador closed the gap");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn team_without_a_higgsfield_account_runs_without_the_shots_agent() {
        let Setup { mut d, dir } = setup(false, 5);
        let sh_ = d.shared.clone();
        sh_.script("diretor", vec![shot_plan(1)]);
        let c = cut(&mut d);
        sh_.script("montador", vec![c]);
        sh_.script("revisor", vec![says(r#"{"problemas": []}"#)]);
        start(&mut d);
        d.until(|d| !d.harness.state().team.locked());
        assert_eq!(d.stage(), Stage::Done);
        assert_eq!(launches(&d, "tomadas"), 0);
        assert_eq!(sh::asking(d.harness.state()), None);
        assert_eq!(team::view(d.harness.state()).unwrap().tasks[1], team::TaskState::Skipped);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn team_shots_respect_the_run_limit_and_skip_generates_nothing() {
        // limit 1: of two shots one is offered and the other's gap goes to the Montador
        let Setup { mut d, dir } = setup(true, 1);
        let sh_ = d.shared.clone();
        sh_.script("diretor", vec![shot_plan(2)]);
        let cuts: Vec<Turn> = (0..3).map(|_| cut(&mut d)).collect();
        sh_.script("montador", cuts);
        sh_.script("tomadas", vec![edits(vec![exec("team.shot", json!({"failed": "recusado"}))])]);
        sh_.script("revisor", vec![says(r#"{"problemas": []}"#)]);
        start(&mut d);
        d.until(|d| sh::asking(d.harness.state()).is_some());
        assert_eq!(sh::asking(d.harness.state()), Some(1));
        sh::answer(d.app(), true, true);
        d.until(|d| !d.harness.state().team.locked());
        assert_eq!(launches(&d, "tomadas"), 1, "one process for the one shot allowed");

        // Skip: nothing is generated, the run ends
        let Setup { mut d, dir: dir2 } = setup(true, 5);
        let sh_ = d.shared.clone();
        sh_.script("diretor", vec![shot_plan(1)]);
        let cuts: Vec<Turn> = (0..2).map(|_| cut(&mut d)).collect();
        sh_.script("montador", cuts);
        sh_.script("revisor", vec![says(r#"{"problemas": []}"#)]);
        start(&mut d);
        d.until(|d| sh::asking(d.harness.state()).is_some());
        sh::answer(d.app(), false, false);
        d.until(|d| !d.harness.state().team.locked());
        assert_eq!(d.stage(), Stage::Done);
        assert_eq!(launches(&d, "tomadas"), 0);
        assert!(sh::placeholders(d.harness.state()).is_empty());
        for dir in [dir, dir2] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// `media.importUrl` from an agent, answered when done.
    fn import(d: &mut Driver, params: Value) -> Value {
        let (mut req, reply) = ControlRequest::new("engine.execute", json!({"command": "media.importUrl", "params": params}));
        req.agent = Some("tomadas".into());
        d.control.send(req).unwrap();
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            d.frames(1);
            if let Ok(v) = reply.try_recv() {
                return v;
            }
            assert!(Instant::now() < end, "no reply");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn team_media_import_url_refuses_hostile_links() {
        let Setup { mut d, dir } = setup(true, 5);
        d.english();
        d.frames(2);
        let err = |v: Value| v["error"].as_str().unwrap_or_default().to_string();
        assert_eq!(err(import(&mut d, json!({"url": "http://shots.test/drone.mov"}))), "only https:// links can be downloaded");
        assert!(err(import(&mut d, json!({"url": "https://shots.test/drone.mov", "name": "../../evil.mp4"}))).starts_with("the file name must be"));
        assert!(err(import(&mut d, json!({"url": "https://shots.test/drone.mov", "name": "..\\evil.mp4"}))).starts_with("the file name must be"));
        let page = err(import(&mut d, json!({"url": "https://shots.test/page.mp4"})));
        assert!(page.contains("text/html"), "{page}");
        assert!(err(import(&mut d, json!({}))).contains("url"));
        let higgsfield = dir.join("Media").join("Higgsfield");
        assert_eq!(std::fs::read_dir(&higgsfield).map(|r| r.count()).unwrap_or(0), 0, "nothing written");
        assert!(!dir.parent().unwrap().join("evil.mp4").exists());
        // an unsaved project has no Media folder
        d.app().session.path = None;
        assert!(err(import(&mut d, json!({"url": "https://shots.test/drone.mov"}))).starts_with("Save the project first"));
        // a plain import works and is not labelled as generated (no shot is running)
        d.app().session.path = Some(dir.join("Marina.fcproj").to_string_lossy().into_owned());
        let v = import(&mut d, json!({"url": "https://shots.test/drone.mov", "name": "my_clip.mov"}));
        assert_eq!(v["ok"], json!(true), "{v}");
        assert!(higgsfield.join("my_clip.mov").is_file());
        let _ = std::fs::remove_dir_all(dir);
    }
}
