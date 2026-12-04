//! The agent team's processes (docs/fusemovie/PLANO.md 3.3, `filmcraft_ui_egui::team`): one model
//! process per agent, on the provider the run chose, each bridged to this window's control channel
//! with its own `--agent` id. The control token reaches them only through the environment.

use filmcraft_ui_egui::codex_panel::Provider;
use filmcraft_ui_egui::team::{AgentSpec, TeamStartFn};

use crate::{SharedControl, claude, codex};

/// Opens an agent: Claude Code (the user's own CLI) or a `codex app-server` of its own. Dropping
/// the returned link ends the process.
pub fn service(control: SharedControl) -> TeamStartFn {
    Box::new(move |spec: &AgentSpec| {
        let base = codex::base_dir().ok_or("no folder for the Codex accounts")?;
        let (port, token) = control.borrow_mut().port_and_token()?;
        let ctx = control.borrow().ctx.clone();
        match spec.provider {
            Provider::Claude => {
                let claude = claude::find_claude().ok_or(claude::NOT_FOUND)?;
                let dir = base.join("claude");
                std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
                claude::start(&claude, port, &token, &dir, spec.id, ctx)
            }
            Provider::Codex => {
                let codex = codex::find_codex().ok_or(codex::NOT_FOUND)?;
                let dir = base.join("codex");
                std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
                // the same sign-in as the chat (the account last used)
                let home = codex::account_home(&base, None)?;
                codex::start(&codex, port, &token, &dir, &home, Some(spec.id), ctx)
            }
        }
    })
}
