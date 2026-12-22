//! The Tomadas agent's host side (docs/fusemovie/PLANO.md 3.6, `filmcraft_ui_egui::team::shots`):
//! the user's Higgsfield connection as their Claude Code CLI has it, and the HTTPS client behind
//! `media.importUrl`.
//!
//! The Higgsfield MCP server is added to Claude Code in the user scope and signed in with Claude
//! Code's own OAuth flow (`claude mcp login`), only when the user clicks "Connect Higgsfield". The
//! app never sees the password or the token (docs/fusemovie/DECISOES.md).

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use filmcraft_ui_egui::team::shots::{Fetched, HiggsfieldFn};

use crate::claude;

/// The official Higgsfield MCP server (HTTP, OAuth).
pub const URL: &str = "https://mcp.higgsfield.ai/mcp";
/// Its name in Claude Code (the Tomadas agent's tools read `mcp__higgsfield__…`).
const NAME: &str = "higgsfield";
/// How long the user has to finish the sign-in in the browser.
const SIGN_IN: Duration = Duration::from_secs(300);
const QUICK: Duration = Duration::from_secs(60);
/// A download must end before the editor's bridge stops waiting for the reply (90 s).
const DOWNLOAD: Duration = Duration::from_secs(80);

/// Reads or makes the connection on a worker thread.
pub fn service(ctx: egui::Context) -> HiggsfieldFn {
    Box::new(move |connect| {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| if connect { sign_in() } else { status() });
            let _ = tx.send(r.unwrap_or_else(|_| Err("the Higgsfield check failed".into())));
            ctx.request_repaint();
        });
        rx
    })
}

/// `claude <args>`: whether it succeeded, and what it printed. Ended after `limit`.
fn run(args: &[&str], limit: Duration) -> Result<(bool, String), String> {
    let cli = claude::find_claude().ok_or(claude::NOT_FOUND)?;
    let mut cmd = Command::new(&cli);
    claude::own_env(&mut cmd).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // CREATE_NO_WINDOW: the GUI app has no console for Claude Code to borrow.
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("could not start Claude Code ({}): {e}", cli.display()))?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let read = |r: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(mut r) = r {
                let _ = r.by_ref().take(1 << 20).read_to_string(&mut s);
            }
            s
        })
    };
    let (out, err) = (read(out.map(|o| Box::new(o) as _)), read(err.map(|e| Box::new(e) as _)));
    let end = Instant::now() + limit;
    let ok = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(200)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Claude Code did not answer in time".into());
            }
        }
    };
    Ok((ok, format!("{}\n{}", out.join().unwrap_or_default(), err.join().unwrap_or_default())))
}

/// Whether `claude mcp get higgsfield` says it is connected (`Status: ✔ Connected`; not
/// `! Needs authentication` or `✘ Failed to connect`).
pub fn connected(text: &str) -> bool {
    text.lines().any(|l| l.contains("Connected") && !l.contains("Failed"))
}

fn status() -> Result<bool, String> {
    let (ok, text) = run(&["mcp", "get", NAME], QUICK)?;
    Ok(ok && connected(&text))
}

/// The last line Claude Code printed, as the reason.
fn last_line(text: &str) -> String {
    text.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect()
}

/// Add the server in the user scope (when missing), then Claude Code's own sign-in.
fn sign_in() -> Result<bool, String> {
    let (exists, _) = run(&["mcp", "get", NAME], QUICK)?;
    if !exists {
        let (added, text) = run(&["mcp", "add", "--scope", "user", "--transport", "http", NAME, URL], QUICK)?;
        if !added {
            return Err(last_line(&text));
        }
    }
    let (_, text) = run(&["mcp", "login", NAME], SIGN_IN)?;
    if status()? { Ok(true) } else { Err(last_line(&text)) }
}

/// GET `url` for `media.importUrl`: HTTPS only, redirects included.
pub fn fetch(url: &str) -> Result<Fetched, String> {
    get(&agent(true), url)
}

fn get(agent: &ureq::Agent, url: &str) -> Result<Fetched, String> {
    let resp = agent.get(url).call().map_err(|e| format!("the download failed: {e}"))?;
    let header = |k: &str| resp.headers().get(k).and_then(|v| v.to_str().ok()).map(str::to_owned);
    let content_type = header("content-type").unwrap_or_default();
    let length = header("content-length").and_then(|v| v.trim().parse().ok());
    Ok(Fetched { content_type, length, body: Box::new(resp.into_body().into_reader()) })
}

/// Pure Rust TLS with the operating system's certificate verifier (as the speech models' downloads).
pub(crate) fn tls_config() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    let provider = std::sync::Arc::new(rustls_rustcrypto::provider());
    ureq::Agent::config_builder().tls_config(
        ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(provider)
            .build(),
    )
}

fn agent(https_only: bool) -> ureq::Agent {
    tls_config().https_only(https_only).timeout_connect(Some(Duration::from_secs(20))).timeout_global(Some(DOWNLOAD)).build().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn higgsfield_status_reads_claude_mcp_get() {
        let connected_out =
            "higgsfield:\n  Scope: User config (available in all your projects)\n  Status: ✔ Connected\n  Type: http\n  URL: https://mcp.higgsfield.ai/mcp\n";
        let needs = "higgsfield:\n  Scope: User config (available in all your projects)\n  Status: ! Needs authentication\n  Type: http\n";
        let failed = "higgsfield:\n  Status: ✘ Failed to connect\n  Issue: Connection refused\n";
        let missing = "No MCP server found with name: higgsfield\n";
        assert!(connected(connected_out));
        for text in [needs, failed, missing] {
            assert!(!connected(text), "{text}");
        }
        assert_eq!(last_line("a\nError: OAuth failed  \n\n"), "Error: OAuth failed");
    }

    /// One HTTP response on a local port; the URL to it.
    fn serve(response: Vec<u8>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                let _ = s.write_all(&response);
            }
        });
        format!("http://127.0.0.1:{port}/shot.mp4")
    }

    #[test]
    fn higgsfield_fetch_reads_type_length_and_body_and_refuses_plain_http() {
        let url = serve(b"HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: 4\r\nConnection: close\r\n\r\nabcd".to_vec());
        let mut f = get(&agent(false), &url).unwrap();
        let mut body = String::new();
        f.body.read_to_string(&mut body).unwrap();
        assert_eq!((f.content_type.as_str(), f.length, body.as_str()), ("video/mp4", Some(4), "abcd"));
        // the real client only speaks HTTPS
        assert!(fetch(&serve(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_vec())).is_err());
        let missing = serve(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec());
        assert!(get(&agent(false), &missing).err().unwrap_or_default().contains("404"));
    }
}
