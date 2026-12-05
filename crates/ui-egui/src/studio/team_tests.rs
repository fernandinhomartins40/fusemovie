//! Headless tests of "Create with the team" (kittest, off screen) with a simulated model: each agent
//! is a pair of channels the test answers through. Names contain `studio` so CI's filter runs them.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

use egui_kittest::Harness;
use filmcraft_engine::Session;

use super::home::tests::{assert_fits, snapshot};
use super::team_screen::{self, REEL_PRESET};
use super::tests::{click_id, harness_with, rect_of};
use crate::FilmcraftApp;
use crate::codex_panel::{CodexEvent, CodexLink, CodexRequest};
use crate::team::{self, Stage, TaskState};

type Links = Rc<RefCell<Vec<(&'static str, Sender<CodexEvent>, Receiver<CodexRequest>)>>>;

fn fake(links: Links) -> team::TeamStartFn {
    Box::new(move |spec| {
        let (tx, rx) = channel();
        let (etx, erx) = channel();
        links.borrow_mut().push((spec.id, etx, rx));
        Ok(CodexLink { tx, rx: erx })
    })
}

/// `agent` answers with `text` and ends its turn.
fn answer(links: &Links, agent: &str, text: &str) {
    let l = links.borrow();
    let (_, tx, _) = l.iter().find(|(id, ..)| *id == agent).unwrap_or_else(|| panic!("{agent} not started"));
    tx.send(CodexEvent::TurnStarted).unwrap();
    tx.send(CodexEvent::AssistantDone { item: "m".into(), text: text.into() }).unwrap();
    tx.send(CodexEvent::TurnFinished).unwrap();
}

const PLAN: &str = r#"{"duracao_alvo": 15, "tarefas": [{"papel": "Montador", "descricao": "Cut the clips to the beat", "depende_de": []}, {"papel": "Som", "descricao": "Music under the speech", "depende_de": [0]}]}"#;

struct Rig {
    h: Harness<'static, FilmcraftApp>,
    links: Links,
    _dir: tempfile::TempDir,
}

fn view(r: &Rig) -> team::TeamView {
    team::view(r.h.state()).expect("a run")
}

/// Home with the team's form open, a folder with a still, the briefing written.
fn form(w: f32, hgt: f32) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Reel Marina");
    std::fs::create_dir(&folder).unwrap();
    image::RgbaImage::from_pixel(64, 36, image::Rgba([40, 140, 220, 255])).save(folder.join("beach.png")).unwrap();
    let links = Links::default();
    let mut app = FilmcraftApp::new(Session::default());
    app.hooks.team = Some(fake(links.clone()));
    let mut h = harness_with(app, w, hgt);
    click_id(&mut h, "home.rail.createTeam");
    h.run_steps(2);
    Rig { h, links, _dir: dir }
}

fn fill(r: &mut Rig) {
    let path = r._dir.path().join("Reel Marina").to_string_lossy().into_owned();
    let f = r.h.state_mut().studio.team.form.as_mut().expect("the form");
    f.add(vec![path]);
    f.briefing = "A 15 s reel of the beach".into();
    f.format = 1;
    r.h.run_steps(2);
}

/// A run in progress: the Director answered, the Editor works.
fn working(w: f32, hgt: f32) -> Rig {
    let mut r = form(w, hgt);
    fill(&mut r);
    click_id(&mut r.h, "team.form.create");
    r.h.run_steps(3);
    answer(&r.links, "diretor", PLAN);
    r.h.run_steps(4);
    r
}

#[test]
fn studio_team_form_validates_then_prepares_the_project_and_starts() {
    for (w, hgt) in [(1440.0, 900.0), (1100.0, 620.0)] {
        let mut r = form(w, hgt);
        assert_fits(&r.h, w, hgt, "team.form.");
        for id in [
            "team.form.material",
            "team.form.briefing",
            "team.form.recipe",
            "team.form.duration",
            "team.form.format.2",
            "team.form.provider.claude",
            "team.form.create",
            "team.form.back",
        ] {
            assert!(r.h.state().auto.find(id).is_some(), "{id} missing at {w}×{hgt}");
        }
        if w > 1400.0 {
            snapshot(&mut r.h, "equipe-formulario");
        }
        // nothing yet: the error says what is missing and no project is made
        click_id(&mut r.h, "team.form.create");
        r.h.run_steps(2);
        assert!(!r.h.state().studio.team.form.as_ref().unwrap().error.is_empty());
        assert!(r.h.state().session.active_sequence().is_none());
        fill(&mut r);
        click_id(&mut r.h, "team.form.create");
        r.h.run_steps(3);
        let s = &r.h.state().session;
        let q = s.active_sequence().unwrap_or_else(|| panic!("a sequence; status: {}", r.h.state().ui.status));
        assert_eq!((q.settings.width, q.settings.height), (1080, 1080), "the chosen format");
        assert!(r.h.state().studio.team.form.is_none());
        assert_eq!(view(&r).stage, Stage::Planning);
        assert!(r.h.state().team.locked());
        assert!(rect_of(&r.h, "team.card.diretor").is_some(), "the Director's card at {w}×{hgt}");
    }
}

#[test]
fn studio_team_form_shows_the_error_when_the_team_cannot_start() {
    let mut r = form(1440.0, 900.0);
    fill(&mut r);
    r.h.state_mut().hooks.team = None;
    click_id(&mut r.h, "team.form.create");
    r.h.run_steps(2);
    let f = r.h.state().studio.team.form.as_ref().expect("the form stays");
    assert!(!f.error.is_empty());
    assert!(r.h.state().session.active_sequence().is_none(), "no project for a team that cannot start");
    click_id(&mut r.h, "team.form.back");
    r.h.run_steps(2);
    assert!(r.h.state().studio.team.form.is_none());
}

#[test]
fn studio_team_cards_follow_the_view_and_the_end_offers_save_redo_export() {
    let mut r = working(1440.0, 900.0);
    let v = view(&r);
    assert_eq!(v.stage, Stage::Working);
    for id in ["team.card.diretor", "team.card.montador", "team.task.0", "team.task.1", "team.progress", "team.stop", "team.takeOver", "team.undo.montador"] {
        assert!(r.h.state().auto.find(id).is_some(), "{id} missing");
    }
    assert_eq!(v.tasks, vec![TaskState::Running, TaskState::Pending]);
    snapshot(&mut r.h, "equipe-corrida");
    // the Editor and the Sound agent finish, then the Reviewer finds nothing
    answer(&r.links, "montador", "[[3]] cut done");
    r.h.run_steps(4);
    assert_eq!(view(&r).tasks.first(), Some(&TaskState::Done));
    assert!(rect_of(&r.h, "team.card.som").is_some());
    answer(&r.links, "som", "[[2]] music in");
    r.h.run_steps(4);
    assert!(matches!(view(&r).stage, Stage::Reviewing(_)), "{:?}", view(&r).stage);
    answer(&r.links, "revisor", r#"{"problemas": []}"#);
    r.h.run_steps(4);
    assert_eq!(view(&r).stage, Stage::Done);
    assert!(rect_of(&r.h, "team.stop").is_none() && rect_of(&r.h, "team.save").is_some());
    snapshot(&mut r.h, "equipe-fim");

    click_id(&mut r.h, "team.exportReel");
    r.h.run_steps(3);
    assert_eq!(r.h.state().ui.export.preset, REEL_PRESET);
    assert_eq!(r.h.state().ui.mode, crate::state::Mode::Export, "status: {}", r.h.state().ui.status);
    r.h.state_mut().ui.mode = crate::state::Mode::Edit;
    r.h.run_steps(3);

    click_id(&mut r.h, "team.redo");
    r.h.run_steps(3);
    let f = r.h.state().studio.team.form.as_ref().expect("the form again");
    assert_eq!(f.briefing, "A 15 s reel of the beach");
    assert!(!team_screen::active(r.h.state()), "the column makes way");
}

#[test]
fn studio_team_stop_take_over_and_undo_call_the_team() {
    let mut r = working(1440.0, 900.0);
    // Undo everything by the Editor: it has no edits, and the reason is shown
    let at = rect_of(&r.h, "team.undo.montador");
    click_id(&mut r.h, "team.undo.montador");
    r.h.run_steps(3);
    let m = r.h.state().studio.team.message.clone();
    assert!(matches!(m, Some(Err(_))), "{m:?} at {at:?} stage {:?} status {}", view(&r).stage, r.h.state().ui.status);
    click_id(&mut r.h, "team.stop");
    r.h.run_steps(3);
    assert_eq!(view(&r).stage, Stage::Stopped);
    assert!(!r.h.state().team.locked());
    click_id(&mut r.h, "team.close");
    r.h.run_steps(2);
    assert!(rect_of(&r.h, "team.card.diretor").is_none());

    let mut r = working(1440.0, 900.0);
    click_id(&mut r.h, "team.takeOver");
    r.h.run_steps(3);
    assert_eq!(view(&r).stage, Stage::TakenOver);
}

#[test]
fn studio_team_column_leaves_the_timeline_in_compact_windows() {
    let (w, hgt) = (1100.0, 620.0);
    let r = working(w, hgt);
    assert_fits(&r.h, w, hgt, "team.");
    let timeline = rect_of(&r.h, "panel.Timeline").expect("the Timeline");
    let card = rect_of(&r.h, "team.card.diretor").expect("a card");
    assert!(timeline.width() >= 300.0 && timeline.right() <= card.left(), "{timeline:?} vs {card:?}");
    for id in ["team.stop", "team.takeOver", "team.undo.montador"] {
        assert!(rect_of(&r.h, id).is_some_and(|b| b.left() >= card.left() - 12.0), "{id}");
    }
}
