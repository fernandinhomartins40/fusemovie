//! Entrar no Fuse: the friend-access gate (`docs/fusemovie/ACESSO.md`, S2). The desktop app checks
//! the signed pass and talks to the access server ([`crate::hooks::HostHooks::fuse_sign_in`]); this
//! module only draws the screen and picks up the answers, as the Codex panel does with its backend.

use std::sync::mpsc::{Receiver, TryRecvError};

use egui::{Align2, Rect, StrokeKind, pos2, vec2};

use crate::FilmcraftApp;
use crate::theme::Tokens;

/// Signs in with (email, password) on a worker thread: `Ok` once the pass is kept, else the
/// server's message, or `None` when there was no usable answer (no connection, a bad reply).
pub type SignInFn = Box<dyn FnMut(&str, &str) -> Receiver<SignInResult>>;
pub type SignInResult = Result<(), Option<String>>;

/// What the gate keeps in [`super::StudioState`].
#[derive(Default)]
pub struct Gate {
    /// The gate covers the app.
    pub shown: bool,
    pub email: String,
    pub password: String,
    /// The last error, or why the gate came back.
    pub message: Option<String>,
    /// The sign-in running on its thread.
    pub pending: Option<Receiver<SignInResult>>,
    /// The background renewal of a stored pass: a message on it means the server blocked this
    /// access; it closes without one otherwise.
    pub renewal: Option<Receiver<()>>,
}

pub fn blocked_message() -> &'static str {
    tl!("Your access to {app} is not enabled. Talk to Fernando.")
}

fn failed() -> &'static str {
    tl!("Could not sign in. Check your connection and try again.")
}

/// Picks up the renewal's and the sign-in's answers. `true` while the gate covers the app.
pub fn poll(app: &mut FilmcraftApp, ctx: &egui::Context) -> bool {
    let g = &mut app.studio.gate;
    if let Some(rx) = &g.renewal {
        match rx.try_recv() {
            Ok(()) => {
                g.renewal = None;
                g.shown = true;
                g.message = Some(blocked_message().to_owned());
            }
            Err(TryRecvError::Disconnected) => g.renewal = None,
            Err(TryRecvError::Empty) => {}
        }
    }
    if let Some(rx) = &g.pending {
        match rx.try_recv() {
            Ok(Ok(())) => {
                g.pending = None;
                g.shown = false;
                g.password.clear();
                g.message = None;
            }
            Ok(Err(e)) => {
                g.pending = None;
                g.message = Some(e.unwrap_or_else(|| failed().to_owned()));
            }
            Err(TryRecvError::Disconnected) => {
                g.pending = None;
                g.message = Some(failed().to_owned());
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
        }
    }
    g.shown
}

/// Sair do Fuse: forget the pass and show the gate.
pub fn sign_out(app: &mut FilmcraftApp) {
    if let Some(f) = app.hooks.fuse_sign_out.as_mut() {
        f();
    }
    let g = &mut app.studio.gate;
    g.shown = true;
    g.renewal = None;
    g.message = None;
}

fn submit(app: &mut FilmcraftApp) {
    let g = &mut app.studio.gate;
    if g.pending.is_some() {
        return;
    }
    let email = g.email.trim().to_owned();
    if email.is_empty() || g.password.is_empty() {
        g.message = Some(tl!("Enter your email and password.").to_owned());
        return;
    }
    let Some(f) = app.hooks.fuse_sign_in.as_mut() else {
        g.message = Some(failed().to_owned());
        return;
    };
    g.pending = Some(f(&email, &g.password));
    g.message = None;
}

/// The gate over the whole window: a card with email, password and Sign In.
pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, full: Rect) {
    let t = app.tokens;
    ui.painter().rect_filled(full, 0.0, t.canvas);
    let busy = app.studio.gate.pending.is_some();
    let w = 380.0_f32.min(full.width() - 32.0).max(200.0);
    let card = Rect::from_center_size(full.center(), vec2(w + 48.0, 380.0));
    ui.painter().rect(card, super::home::RADIUS, t.card, egui::Stroke::new(1.0, t.card_border), StrokeKind::Inside);
    let inner = card.shrink(24.0);
    ui.painter().text(inner.left_top(), Align2::LEFT_TOP, super::home::BRAND, Tokens::semibold(14.0), t.text_dim);
    let mut y = inner.top() + 26.0;
    y += super::home::paragraph(ui, pos2(inner.left(), y), inner.width(), tl!("Sign in to Fuse"), Tokens::semibold(24.0), t.text);
    y += 14.0;
    let fields = Rect::from_min_max(pos2(inner.left(), y), inner.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(fields), |ui| {
        super::new_doc::field_style(t, ui);
        ui.add_enabled_ui(!busy, |ui| {
            let g = &mut app.studio.gate;
            super::new_doc::field_label(t, ui, tl!("Email"));
            let email = ui.add(egui::TextEdit::singleline(&mut g.email).desired_width(inner.width()).margin(vec2(10.0, 7.0)));
            super::new_doc::field_label(t, ui, tl!("Password"));
            let password = ui.add(egui::TextEdit::singleline(&mut g.password).password(true).desired_width(inner.width()).margin(vec2(10.0, 7.0)));
            if g.email.is_empty() && !email.has_focus() && !password.has_focus() {
                email.request_focus();
            }
            app.auto.add_response("gate.email", &email, tl!("Email"));
            app.auto.add_response("gate.password", &password, tl!("Password"));
        });
    });
    let by = inner.bottom() - 40.0 - 56.0;
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let button = super::home::button(app, ui, (pos2(inner.left(), by), 40.0), "gate.signIn", tl!("Sign In"), None, true);
    if busy {
        let r = Rect::from_center_size(pos2(button.rect.right() + 22.0, button.rect.center().y), vec2(18.0, 18.0));
        ui.put(r, egui::Spinner::new().size(18.0).color(t.accent));
    } else if button.clicked() || enter {
        submit(app);
    }
    if let Some(m) = &app.studio.gate.message {
        let m = m.clone();
        let top = button.rect.bottom() + 10.0;
        let r = Rect::from_min_max(pos2(inner.left(), top), pos2(inner.right(), card.bottom() - 8.0));
        super::home::paragraph(ui, r.left_top(), r.width(), &m, Tokens::ui(13.0), t.danger);
        app.auto.add("gate.message", r, &m);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use filmcraft_engine::Session;

    use super::*;

    fn gated() -> FilmcraftApp {
        let mut app = FilmcraftApp::new(Session::default());
        app.studio.gate.shown = true;
        app
    }

    #[test]
    fn studio_gate_covers_the_app_signs_in_and_shows_the_server_message() {
        let answers: std::rc::Rc<std::cell::RefCell<Vec<SignInResult>>> = Default::default();
        let mut app = gated();
        let queue = answers.clone();
        let asked: std::rc::Rc<std::cell::RefCell<Vec<(String, String)>>> = Default::default();
        let log = asked.clone();
        app.hooks.fuse_sign_in = Some(Box::new(move |e, p| {
            log.borrow_mut().push((e.to_owned(), p.to_owned()));
            let (tx, rx) = channel();
            let _ = tx.send(queue.borrow_mut().remove(0));
            rx
        }));
        let mut h = super::super::tests::harness_with(app, 1280.0, 800.0);
        assert!(super::super::tests::rect_of(&h, "gate.email").is_some(), "the gate is drawn");
        assert!(super::super::tests::rect_of(&h, "studio.menu").is_none(), "nothing behind it");

        // Empty fields: a hint, no request.
        super::super::tests::click_id(&mut h, "gate.signIn");
        assert!(asked.borrow().is_empty());
        assert_eq!(h.state().studio.gate.message.as_deref(), Some("Enter your email and password."));

        answers.borrow_mut().push(Err(Some("E-mail ou senha incorretos".into())));
        h.state_mut().studio.gate.email = "ana@exemplo.com".into();
        h.state_mut().studio.gate.password = "segredo".into();
        super::super::tests::click_id(&mut h, "gate.signIn");
        h.step();
        assert_eq!(asked.borrow().as_slice(), [("ana@exemplo.com".to_owned(), "segredo".to_owned())]);
        assert_eq!(h.state().studio.gate.message.as_deref(), Some("E-mail ou senha incorretos"));
        assert!(h.state().studio.gate.shown);

        // Enter submits too.
        answers.borrow_mut().push(Ok(()));
        h.event(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        for _ in 0..4 {
            h.step();
        }
        assert_eq!(asked.borrow().len(), 2);
        assert!(!h.state().studio.gate.shown);
        assert!(h.state().studio.gate.password.is_empty(), "the password is not kept");
        assert!(super::super::tests::rect_of(&h, "studio.menu").is_some(), "the app shows");
    }

    #[test]
    fn studio_gate_comes_back_when_the_renewal_is_blocked_or_on_sign_out() {
        let mut app = FilmcraftApp::new(Session::default());
        let (tx, rx) = channel();
        app.studio.gate.renewal = Some(rx);
        let signed_out = std::rc::Rc::new(std::cell::Cell::new(false));
        let flag = signed_out.clone();
        app.hooks.fuse_sign_out = Some(Box::new(move || flag.set(true)));
        let mut h = super::super::tests::harness_with(app, 1280.0, 800.0);
        assert!(!h.state().studio.gate.shown);
        tx.send(()).unwrap();
        h.step();
        assert!(h.state().studio.gate.shown);
        assert_eq!(h.state().studio.gate.message.as_deref(), Some(blocked_message()));

        // A renewal that closes without a message leaves the app open.
        let (tx, rx) = channel::<()>();
        drop(tx);
        h.state_mut().studio.gate = Gate { renewal: Some(rx), ..Default::default() };
        h.step();
        assert!(!h.state().studio.gate.shown);

        sign_out(h.state_mut());
        assert!(signed_out.get());
        assert!(h.state().studio.gate.shown);
    }
}
