//! Headless UI tests of the agents' cursors (docs/fusemovie/PLANO.md, 3.2 and 10): three fake agents send real
//! commands tagged with their id; each cursor ends where its own command had its effect, a command of one
//! never moves another's cursor, and with no command no target ever changes.
//!
//! With `FILMCRAFT_UI_SHOTS=<dir>` the test also renders the UI with wgpu and saves `equipe-cursores.png` there.

use std::sync::mpsc::{Sender, channel};

use egui::{Pos2, Rect, pos2};
use egui_kittest::Harness;
use filmcraft_engine::Session;
use filmcraft_ui_egui::FilmcraftApp;
use filmcraft_ui_egui::agent_cursors::{CursorView, Place};
use filmcraft_ui_egui::control::ControlRequest;
use serde_json::{Value, json};

struct Driver {
    harness: Harness<'static, FilmcraftApp>,
    tx: Sender<ControlRequest>,
}

impl Driver {
    fn new(wgpu: bool) -> Self {
        let mut s = Session::default();
        s.execute("file.openDemoProject", json!({})).unwrap();
        let (tx, rx) = channel();
        let app = FilmcraftApp::new(s).with_control(rx);
        let mut b = Harness::builder().with_size(egui::vec2(1600.0, 980.0)).with_step_dt(1.0 / 60.0).with_max_steps(10_000);
        if wgpu {
            b = b.wgpu().with_pixels_per_point(1.0);
        }
        let harness = b.build_eframe(move |cc| {
            filmcraft_ui_egui::install_ime_reset_callbacks(&cc.egui_ctx);
            app
        });
        let mut d = Driver { harness, tx };
        d.frames(4);
        d
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            let ctx = self.harness.ctx.clone();
            let mut raw = std::mem::take(self.harness.input_mut());
            eframe::App::raw_input_hook(self.harness.state_mut(), &ctx, &mut raw);
            *self.harness.input_mut() = raw;
            self.harness.step();
        }
    }

    /// A request from `agent` (`None`: an untagged client), answered.
    fn call(&mut self, agent: Option<&str>, method: &str, params: Value) -> Value {
        let (mut req, reply) = ControlRequest::new(method, params.clone());
        req.agent = agent.map(str::to_string);
        self.tx.send(req).unwrap();
        for _ in 0..600 {
            self.frames(1);
            if let Ok(v) = reply.try_recv() {
                return v;
            }
        }
        panic!("no reply to {method} {params}");
    }

    fn ok(&mut self, agent: Option<&str>, method: &str, params: Value) -> Value {
        let v = self.call(agent, method, params.clone());
        assert_eq!(v["ok"], json!(true), "{method} {params} failed: {v}");
        v["result"].clone()
    }

    fn exec(&mut self, agent: &str, command: &str, params: Value) -> Value {
        self.ok(Some(agent), "engine.execute", json!({"command": command, "params": params}))
    }

    fn rect(&mut self, id: &str) -> Rect {
        let v = self.ok(None, "ui.elements", json!({"prefix": id}));
        let e = v.as_array().unwrap().iter().find(|e| e["id"] == json!(id)).unwrap_or_else(|| panic!("no element {id}")).clone();
        let r = |i: usize| e["rect"][i].as_f64().unwrap() as f32;
        Rect::from_min_size(pos2(r(0), r(1)), egui::vec2(r(2), r(3)))
    }

    fn view(&self, id: &str) -> CursorView {
        self.harness.state().agent_cursors.view(id).unwrap_or_else(|| panic!("no cursor {id}"))
    }
}

fn at(v: &CursorView) -> Pos2 {
    v.at.expect("the cursor was drawn")
}

#[test]
fn each_agent_cursor_goes_to_its_own_effect_and_stops_without_commands() {
    let shots = std::env::var_os("FILMCRAFT_UI_SHOTS").map(std::path::PathBuf::from);
    let mut d = Driver::new(shots.is_some());
    let t = d.harness.state().tokens;
    {
        let cursors = &mut d.harness.state_mut().agent_cursors;
        cursors.register("montador", "Montador", t.agent[0]);
        cursors.register("grafismo", "Grafismo", t.agent[1]);
        cursors.register("tomadas", "Tomadas", t.agent[4]);
    }
    // nothing ran: nothing moves, nothing is drawn
    d.frames(10);
    assert!(["montador", "grafismo", "tomadas"].iter().all(|id| d.view(id).place.is_none() && d.view(id).at.is_none()));

    // Montador cuts the first clip of V1 in the middle
    let (clip, mid) = {
        let seq = d.harness.state().session.active_sequence().unwrap();
        let it = &seq.video_tracks[0].items[0];
        (it.id.0, it.start.0 + (it.end().0 - it.start.0) / 2)
    };
    let (a, b) = {
        let a = d.ok(None, "ui.timeline.locate", json!({"clip": clip, "edge": "in"}));
        let b = d.ok(None, "ui.timeline.locate", json!({"clip": clip, "edge": "out"}));
        (pos2(a["x"].as_f64().unwrap() as f32, a["y"].as_f64().unwrap() as f32), pos2(b["x"].as_f64().unwrap() as f32, b["y"].as_f64().unwrap() as f32))
    };
    d.exec("montador", "timeline.razor", json!({"time": mid, "track": "V1"}));
    d.frames(90);
    let m = d.view("montador");
    assert!(matches!(m.place, Some(Place::Timeline(_))), "{m:?}");
    assert_eq!(m.label, "Cutting");
    let pos = at(&m);
    assert!(pos.x > a.x && pos.x < b.x && (pos.y - a.y).abs() < 12.0, "{pos:?} not inside the clip {a:?}..{b:?}");
    assert!(d.view("grafismo").place.is_none() && d.view("tomadas").place.is_none(), "another agent's command moved a cursor");

    // Grafismo writes a title: its cursor goes to the layer's box in the Program monitor
    let r = d.exec("grafismo", "graphics.newText", json!({"text": "Abertura", "position": [600, 500], "size": 120}));
    let (gclip, layer) = (r["clip"].as_u64().unwrap(), r["layer"].as_u64().unwrap_or(0));
    d.frames(90);
    let g = d.view("grafismo");
    assert!(matches!(g.place, Some(Place::Layer { clip: Some(c), .. }) if c == gclip), "{g:?}");
    let layer_box = d.rect(&format!("program.layer.{gclip}.{layer}"));
    assert!(layer_box.expand(1.0).contains(at(&g)), "{:?} outside the layer {layer_box:?}", at(&g));
    assert_eq!(d.view("montador"), m, "Montador's cursor moved with Grafismo's command");

    // Tomadas clicks a point
    let target = pos2(300.0, 250.0);
    d.ok(Some("tomadas"), "ui.click", json!({"x": target.x, "y": target.y}));
    d.frames(90);
    let c = d.view("tomadas");
    assert_eq!(c.place, Some(Place::Screen(target)));
    assert!(at(&c).distance(target) < 1.0, "{:?} is not at the click {target:?}", at(&c));
    assert_eq!(d.view("montador"), m);
    assert_eq!(d.view("grafismo").place, g.place);

    // A read only changes the balloon
    d.exec("tomadas", "project.inspect", json!({}));
    d.frames(5);
    let c2 = d.view("tomadas");
    assert_eq!((c2.place.clone(), c2.label.as_str()), (c.place.clone(), "Looking at the project"));

    // A failed command and an untagged one move nothing
    let before = ["montador", "grafismo", "tomadas"].map(|id| d.view(id));
    let bad = d.call(Some("montador"), "engine.execute", json!({"command": "timeline.razor", "params": {"time": -5, "track": "Z9"}}));
    let _ = bad;
    d.ok(None, "ui.click", json!({"x": 900.0, "y": 100.0}));
    d.frames(30);
    // no command at all: many frames change no target
    let settled = ["montador", "grafismo", "tomadas"].map(|id| d.view(id));
    d.frames(60);
    let later = ["montador", "grafismo", "tomadas"].map(|id| d.view(id));
    // targets and balloons never change; the arrow only follows its place if the panels still settle
    for (a, b) in settled.iter().zip(&later) {
        assert_eq!((&a.place, &a.label), (&b.place, &b.label), "a target changed with no command");
        assert!(at(a).distance(at(b)) < 6.0, "a cursor moved with no command: {:?} -> {:?}", at(a), at(b));
    }
    for (b, s) in before.iter().zip(&settled) {
        assert_eq!(b.place, s.place, "an untagged or failed command moved a cursor");
    }

    if let Some(dir) = shots {
        // Grafismo is thinking; the others show their last action
        d.harness.state_mut().agent_cursors.set_thinking("grafismo", true);
        // the picture shows a project of its own, and not the refused command's message
        std::sync::Arc::make_mut(&mut d.harness.state_mut().session.project).name = "Reel Marina".into();
        d.harness.state_mut().ui.status.clear();
        d.frames(20);
        let img = d.harness.render().expect("wgpu render");
        std::fs::create_dir_all(&dir).unwrap();
        img.save(dir.join("equipe-cursores.png")).unwrap();
    }
}

#[test]
fn two_cursors_on_the_same_place_do_not_hide_each_other() {
    let mut d = Driver::new(false);
    let t = d.harness.state().tokens;
    d.harness.state_mut().agent_cursors.register("a", "A", t.agent[0]);
    d.harness.state_mut().agent_cursors.register("b", "B", t.agent[1]);
    let p = json!({"x": 400.0, "y": 300.0});
    d.ok(Some("a"), "ui.click", p.clone());
    d.ok(Some("b"), "ui.click", p);
    d.frames(90);
    let (a, b) = (at(&d.view("a")), at(&d.view("b")));
    assert!(a.distance(pos2(400.0, 300.0)) < 1.0);
    assert!((b - a).length() > 17.0, "{a:?} {b:?}");
}
