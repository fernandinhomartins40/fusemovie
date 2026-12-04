use serde_json::json;

use super::*;
use crate::i18n::{Language, set_current};

const PLAN: &str = r#"Here is the plan:
{"duracao_alvo": 30, "tarefas": [
  {"papel": "Montador", "descricao": "Cut the three clips in order.", "depende_de": []},
  {"papel": "grafismo", "descricao": "Opening title.", "depende_de": [0]},
  {"papel": "Tomadas", "descricao": "Drone shot.", "depende_de": [0], "prompt_visual": "a drone over the city",
   "duracao_s": 3, "formato": "9:16", "onde": {"trilha": "V1", "tempo": 4}}
]}"#;

fn invalid(text: &str) -> String {
    validate_plan(text).expect_err(text)
}

#[test]
fn a_good_plan_is_read() {
    let plan = validate_plan(PLAN).unwrap();
    assert_eq!(plan.duracao_alvo, 30.0);
    let roles: Vec<_> = plan.tarefas.iter().map(Task::role).collect();
    assert_eq!(roles, [Some(Role::Editor), Some(Role::Graphics), Some(Role::Shots)]);
    assert_eq!(plan.tarefas[2].onde, Some(Where { trilha: "V1".into(), tempo: 4.0 }));
}

#[test]
fn a_bad_plan_is_a_clear_error_never_a_panic() {
    let task = |extra: &str| format!(r#"{{"duracao_alvo": 30, "tarefas": [{{"papel": "Montador", "descricao": "Cut.", "depende_de": []}}{extra}]}}"#);
    let cases = [
        ("no plan at all".to_string(), "there is no JSON"),
        ("{not json}".into(), "format"),
        (r#"{"duracao_alvo": "long", "tarefas": []}"#.into(), "format"),
        (r#"{"duracao_alvo": 0, "tarefas": []}"#.into(), "between 1 and 600"),
        (r#"{"duracao_alvo": 30, "tarefas": []}"#.into(), "1 to 40 tasks"),
        (task(r#", {"papel": "Diretor", "descricao": "x"}"#), "unknown role Diretor"),
        (task(r#", {"papel": "Dancer", "descricao": "x"}"#), "unknown role"),
        (task(r#", {"papel": "Som", "descricao": "  "}"#), "description is empty"),
        (task(r#", {"papel": "Som", "descricao": "x", "depende_de": [1]}"#), "earlier tasks"),
        (task(r#", {"papel": "Som", "descricao": "x", "depende_de": [-1]}"#), "format"),
        (task(r#", {"papel": "Tomadas", "descricao": "x"}"#), "Shots task needs"),
        (
            task(r#", {"papel": "Tomadas", "descricao": "x", "prompt_visual": "p", "duracao_s": 3, "formato": "9:16", "onde": {"trilha": "A1", "tempo": 1}}"#),
            "Shots task needs",
        ),
        (
            task(r#", {"papel": "Tomadas", "descricao": "x", "prompt_visual": "p", "duracao_s": 3, "formato": "9:16", "onde": {"trilha": "V1", "tempo": 31}}"#),
            "Shots task needs",
        ),
        (format!("{{\"duracao_alvo\": 30, \"x\": \"{}\"}}", "a".repeat(MAX_PLAN_BYTES)), "too long"),
    ];
    for (text, want) in cases {
        let e = invalid(&text);
        assert!(e.starts_with("The Director's plan is invalid: ") && e.contains(want), "{e} (wanted {want})");
    }
    let many: Vec<String> = (0..=MAX_TASKS).map(|_| r#"{"papel": "Som", "descricao": "x"}"#.to_string()).collect();
    assert!(invalid(&format!(r#"{{"duracao_alvo": 30, "tarefas": [{}]}}"#, many.join(","))).contains("1 to 40"));
    // truncations and byte flips of a good plan never panic
    for n in 0..PLAN.len() {
        if let Some(cut) = PLAN.get(..n) {
            let _ = validate_plan(cut);
        }
    }
}

#[test]
fn review_findings_go_to_the_owner_of_the_track() {
    let fixes = validate_review(r#"{"problemas": [{"trilha": "v2", "descricao": "The title is cut at 3 s."}, {"trilha": "A1", "descricao": "Jump in the voice."}, {"trilha": "C", "descricao": "Typo."}]}"#).unwrap();
    let roles: Vec<_> = fixes.iter().map(Task::role).collect();
    assert_eq!(roles, [Some(Role::Graphics), Some(Role::Editor), Some(Role::Graphics)]);
    assert!(validate_review(r#"{"problemas": []}"#).unwrap().is_empty());
    assert!(validate_review(r#"{"problemas": [{"trilha": "X9", "descricao": "?"}]}"#).unwrap_err().contains("unknown track"));
    assert!(validate_review("looks fine").unwrap_err().starts_with("The Reviewer's answer is invalid"));
}

#[test]
fn lanes_belong_to_their_roles() {
    assert!(Role::Editor.may_edit("V1", "timeline.razor") && Role::Editor.may_edit("A1", "x"));
    assert!(!Role::Editor.may_edit("V2", "x") && !Role::Editor.may_edit("A2", "x"));
    assert!(Role::Graphics.may_edit("V2", "x") && Role::Graphics.may_edit("V7", "x") && Role::Graphics.may_edit("C", "x"));
    assert!(!Role::Graphics.may_edit("V1", "x") && !Role::Graphics.may_edit("A2", "x"));
    assert!(Role::Sound.may_edit("A2", "x") && !Role::Sound.may_edit("A1", "x"));
    assert!(Role::Color.may_edit("V1", "lumetri.setSection") && !Role::Color.may_edit("V1", "timeline.razor"));
    assert!(!Role::Director.may_edit("V1", "x") && !Role::Reviewer.may_edit("V2", "x"));
    assert_eq!(Role::owner("V1"), Some(Role::Editor));
    assert_eq!(Role::owner("C"), Some(Role::Graphics));
    assert_eq!(Role::owner("A3"), Some(Role::Sound));
    assert_eq!(Role::owner(""), None);
}

fn app_with_team(roles: &[Role]) -> FilmcraftApp {
    let mut s = filmcraft_engine::Session::default();
    s.execute("file.openDemoProject", json!({})).unwrap();
    let mut app = FilmcraftApp::new(s);
    let start =
        TeamStart { briefing: "b".into(), recipe: Recipe::TalkingReel, duration_s: 30.0, format: "9:16".into(), provider: Provider::Claude, shots: false };
    let agents =
        roles.iter().map(|&role| Agent { role, link: None, state: AgentState::Waiting, busy: false, step: None, last: String::new(), task: None }).collect();
    app.team.run = Some(Run { start, stage: Stage::Working, plan: None, tasks: Vec::new(), agents, reviews: 0, shots: Default::default() });
    app
}

fn ask(app: &FilmcraftApp, agent: Option<&str>, method: &str, params: Value) -> Option<String> {
    let (mut req, _rx) = ControlRequest::new(method, params);
    req.agent = agent.map(str::to_string);
    refuse(app, &req)
}

fn run(app: &FilmcraftApp, agent: &str, command: &str, params: Value) -> Option<String> {
    ask(app, Some(agent), "engine.execute", json!({"command": command, "params": params}))
}

#[test]
fn the_lock_reads_the_track_from_the_parameters() {
    let app = app_with_team(&[Role::Editor, Role::Graphics, Role::Color, Role::Director]);
    let seq = app.session.active_sequence().unwrap();
    let (v1, v2) = (seq.video_tracks[0].items[0].id.0, seq.video_tracks[1].items[0].id.0);
    // inside its tracks: runs
    assert_eq!(run(&app, "montador", "timeline.razor", json!({"time": 1, "track": "V1"})), None);
    assert_eq!(run(&app, "montador", "clip.audioGain", json!({"clip": v1, "gain": -3})), None);
    assert_eq!(run(&app, "grafismo", "graphics.newText", json!({"text": "T", "track": 1})), None);
    assert_eq!(run(&app, "grafismo", "timeline.razor", json!({"time": 1, "clip": v2})), None);
    assert_eq!(run(&app, "cor", "lumetri.setSection", json!({"clip": v1, "section": "basic"})), None);
    // outside: refused, saying whose it is
    assert_eq!(run(&app, "montador", "graphics.newText", json!({"text": "T", "track": 1})).as_deref(), Some("track V2 belongs to Graphics"));
    assert_eq!(run(&app, "grafismo", "timeline.razor", json!({"time": 1, "clip": v1})).as_deref(), Some("track V1 belongs to Editor"));
    assert_eq!(
        run(&app, "montador", "timeline.place", json!({"item": 1, "track": "V1", "audioTrack": "new"})).as_deref(),
        Some(format!("track A{} belongs to Sound", seq.audio_tracks.len() + 1).as_str())
    );
    assert!(run(&app, "cor", "timeline.razor", json!({"time": 1, "track": "V1"})).unwrap().contains("only adjusts the color"));
    assert!(run(&app, "diretor", "timeline.razor", json!({"time": 1, "track": "V1"})).unwrap().contains("only reads"));
    // can't tell: refused
    assert!(run(&app, "montador", "timeline.razor", json!({"time": 1})).unwrap().contains("give `track` or `clip`"));
    assert!(run(&app, "montador", "edit.undo", json!({})).unwrap().contains("give `track` or `clip`"));
    assert!(run(&app, "montador", "timeline.razor", json!({"time": 1, "track": "Z1"})).is_some());
    assert!(ask(&app, Some("montador"), "ui.click", json!({"x": 1, "y": 1})).is_some());
    // reads, commands that touch no track, other clients and other agents: free
    assert_eq!(run(&app, "diretor", "command.list", json!({})), None);
    assert_eq!(run(&app, "montador", "playhead.set", json!({"seconds": 1})), None);
    assert_eq!(ask(&app, Some("montador"), "ui.elements", json!({})), None);
    assert_eq!(ask(&app, None, "engine.execute", json!({"command": "timeline.razor", "params": {"time": 1}})), None);
    assert_eq!(run(&app, "som", "timeline.razor", json!({"time": 1})), None);

    set_current(Language::PtBr);
    let pt = run(&app, "montador", "graphics.newText", json!({"text": "T", "track": 1}));
    set_current(Language::En);
    assert_eq!(pt.as_deref(), Some("a trilha V2 é do Grafismo"));
}

#[test]
fn an_effect_that_spills_onto_another_track_is_taken_back() {
    let mut app = app_with_team(&[Role::Editor]);
    let (mut req, _rx) = ControlRequest::new("engine.execute", json!({"command": "timeline.razor", "params": {"time": 1, "track": "V1"}}));
    req.agent = Some("montador".into());
    let start = app.session.project.clone();
    let seq = app.session.state.active_sequence.unwrap();
    let edit_track = |app: &mut FilmcraftApp, i: usize| {
        let b = before(app, &req);
        app.session
            .edit("x", |p, _| {
                p.sequence_mut(seq).unwrap().video_tracks[i].name = "changed".into();
                Ok(())
            })
            .unwrap();
        after(app, &req, b, json!({"ok": true}))
    };
    // what a command did to V2 (sync lock, an implied destination) is undone, and refused
    assert_eq!(edit_track(&mut app, 1), json!({"ok": false, "error": "track V2 belongs to Graphics"}));
    assert!(Arc::ptr_eq(&app.session.project, &start));
    assert!(app.team.edits.is_empty());
    // on its own track it stays and is recorded
    assert_eq!(edit_track(&mut app, 0), json!({"ok": true}));
    assert_eq!(app.team.edits.len(), 1);
}
