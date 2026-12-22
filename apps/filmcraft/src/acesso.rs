//! Entrar no Fuse (`docs/fusemovie/ACESSO.md`, S2): the friend-access gate's host side.
//!
//! Only builds with `FUSE_ACESSO_CHAVE` (the access server's public Ed25519 key, standard base64)
//! have the gate; without it nothing here runs. The app keeps `{aparelho, passe}` in
//! `acesso.json` beside the other per-user files: a random device id and the pass the server
//! signed. The password is never stored, and neither the password nor the pass is logged.
//!
//! A valid stored pass opens the app at once and is renewed on a worker thread; a blocked access
//! forgets the pass and brings the gate back. No pass, or an expired or invalid one, shows the gate.

use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, VerifyingKey};
use filmcraft_ui_egui::FilmcraftApp;
use filmcraft_ui_egui::studio::gate::{SignInFn, SignInResult};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[cfg(not(test))]
const SERVER: &str = "https://acesso.fusai.com.br";
/// Tests never reach the real server: a closed local port.
#[cfg(test)]
const SERVER: &str = "https://127.0.0.1:9";
const APP: &str = "fusemovie";
const FILE: &str = "acesso.json";
/// A real pass is a few hundred bytes.
const PASS_MAX: usize = 4096;
/// Largest server reply or `acesso.json` read.
const BODY_MAX: u64 = 64 * 1024;
const TIMEOUT: Duration = Duration::from_secs(10);

/// The access server's public key, set only for the installer's build (`build-windows.yml`).
const KEY: Option<&str> = option_env!("FUSE_ACESSO_CHAVE");

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct Store {
    aparelho: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    passe: Option<String>,
}

/// Sets up the gate when this build has the key.
pub fn install(app: &mut FilmcraftApp, ctx: &egui::Context) {
    if let Some(key) = KEY {
        install_with(app, ctx, key, crate::codex::base_dir().map(|d| d.join(FILE)));
    }
}

fn install_with(app: &mut FilmcraftApp, ctx: &egui::Context, key_b64: &str, path: Option<PathBuf>) {
    // A key that does not parse keeps the gate closed (docs/fusemovie/DECISOES.md).
    let key = verifying_key(key_b64);
    if key.is_none() {
        log::error!("acesso: FUSE_ACESSO_CHAVE is not a valid Ed25519 public key");
    }
    let mut store = path.as_deref().map(load).unwrap_or_else(Store::new);
    let passe = store.passe.take().filter(|p| key.is_some_and(|k| valid(p, &k, &store.aparelho, now())));
    if let (Some(k), Some(p)) = (key, &passe) {
        app.studio.gate.renewal = Some(renew(ctx.clone(), k, p.clone(), store.aparelho.clone(), path.clone()));
    } else {
        app.studio.gate.shown = true;
    }
    store.passe = passe;
    // Keeps the device id from the first run on.
    save(path.as_deref(), &store);
    app.hooks.fuse_sign_in = Some(sign_in_service(ctx.clone(), key, store.aparelho.clone(), path.clone()));
    let device = store.aparelho;
    app.hooks.fuse_sign_out = Some(Box::new(move || save(path.as_deref(), &Store { aparelho: device.clone(), passe: None })));
}

impl Store {
    fn new() -> Self {
        Store { aparelho: new_device(), passe: None }
    }
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

pub fn verifying_key(b64: &str) -> Option<VerifyingKey> {
    let bytes: [u8; 32] = STANDARD.decode(b64.trim()).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&bytes).ok()
}

/// Two base64url parts, a strict Ed25519 signature over the payload's bytes, version 1, not
/// expired, for this app and this device.
fn valid(passe: &str, key: &VerifyingKey, device: &str, now: i64) -> bool {
    let check = || -> Option<bool> {
        if passe.len() > PASS_MAX {
            return None;
        }
        let mut parts = passe.split('.');
        let (p, s) = (parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        let payload = URL_SAFE_NO_PAD.decode(p).ok()?;
        let sig = Signature::from_slice(&URL_SAFE_NO_PAD.decode(s).ok()?).ok()?;
        key.verify_strict(&payload, &sig).ok()?;
        let v: Value = serde_json::from_slice(&payload).ok()?;
        Some(v["v"] == 1 && v["expira"].as_i64()? > now && v["app"] == APP && v["aparelho"] == device && v["apps"].as_array()?.iter().any(|a| a == APP))
    };
    check() == Some(true)
}

fn device_ok(d: &str) -> bool {
    d.len() == 32 && d.bytes().all(|b| b.is_ascii_hexdigit())
}

/// 128 random bits in hex.
fn new_device() -> String {
    let mut b = [0u8; 16];
    if getrandom::fill(&mut b).is_err() {
        // shortcut: clock and process id when the OS random source fails; unique enough for a device id.
        let n = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default() as u128 ^ (u128::from(std::process::id()) << 64);
        b = n.to_le_bytes();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The stored file; anything missing, too large or malformed gives a fresh device and no pass.
fn load(path: &Path) -> Store {
    std::fs::read(path)
        .ok()
        .filter(|b| b.len() as u64 <= BODY_MAX)
        .and_then(|b| serde_json::from_slice::<Store>(&b).ok())
        .filter(|s| device_ok(&s.aparelho))
        .unwrap_or_else(Store::new)
}

fn save(path: Option<&Path>, store: &Store) {
    let Some(path) = path else { return };
    let r = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| {
        let bytes = serde_json::to_vec(store).map_err(std::io::Error::other)?;
        filmcraft_format::atomic_write(path, &bytes)
    });
    if let Err(e) = r {
        log::warn!("acesso: could not save {}: {e}", path.display());
    }
}

/// POST JSON to the access server: the status and the reply's JSON (`Null` when it is not JSON).
fn post(route: &str, body: &Value) -> Result<(u16, Value), String> {
    let agent: ureq::Agent = crate::higgsfield::tls_config().https_only(true).http_status_as_error(false).timeout_global(Some(TIMEOUT)).build().into();
    let mut resp = agent.post(format!("{SERVER}{route}")).header("content-type", "application/json").send(body.to_string()).map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().with_config().limit(BODY_MAX).read_to_string().map_err(|e| e.to_string())?;
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

/// `/v1/entrar`'s answer: a pass that checks, or the server's message (`erro`).
fn signed_in(reply: Result<(u16, Value), String>, key: &VerifyingKey, device: &str, now: i64) -> Result<String, Option<String>> {
    match reply {
        Ok((200, v)) => v["passe"].as_str().filter(|p| valid(p, key, device, now)).map(str::to_owned).ok_or(None),
        Ok((_, v)) => Err(v["erro"].as_str().map(|m| m.chars().take(300).collect())),
        Err(_) => Err(None),
    }
}

#[derive(Debug, PartialEq)]
enum Renewal {
    Renewed(String),
    Blocked,
    /// Offline, a server error, or a reply that does not check: keep the stored pass while it lasts.
    Keep,
}

fn renewal(reply: Result<(u16, Value), String>, key: &VerifyingKey, device: &str, now: i64) -> Renewal {
    match reply {
        Ok((200, v)) => v["passe"].as_str().filter(|p| valid(p, key, device, now)).map_or(Renewal::Keep, |p| Renewal::Renewed(p.to_owned())),
        Ok((403, v)) if v["bloqueado"] == true => Renewal::Blocked,
        _ => Renewal::Keep,
    }
}

/// Renews `passe` on a worker thread; sends on the channel only when the access is blocked.
fn renew(ctx: egui::Context, key: VerifyingKey, passe: String, device: String, path: Option<PathBuf>) -> std::sync::mpsc::Receiver<()> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(move || {
            let outcome = renewal(post("/v1/renovar", &json!({ "passe": passe })), &key, &device, now());
            match outcome {
                Renewal::Renewed(p) => save(path.as_deref(), &Store { aparelho: device, passe: Some(p) }),
                Renewal::Blocked => {
                    save(path.as_deref(), &Store { aparelho: device, passe: None });
                    return true;
                }
                Renewal::Keep => {}
            }
            false
        });
        if r.unwrap_or(false) {
            let _ = tx.send(());
            ctx.request_repaint();
        }
    });
    rx
}

fn sign_in_service(ctx: egui::Context, key: Option<VerifyingKey>, device: String, path: Option<PathBuf>) -> SignInFn {
    Box::new(move |email, senha| {
        let (tx, rx) = channel();
        let name = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).ok();
        let body = json!({ "email": email, "senha": senha, "app": APP, "aparelho": device, "nome_aparelho": name });
        let (ctx, device, path) = (ctx.clone(), device.clone(), path.clone());
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(move || -> SignInResult {
                let key = key.ok_or(None)?;
                let passe = signed_in(post("/v1/entrar", &body), &key, &device, now())?;
                save(path.as_deref(), &Store { aparelho: device, passe: Some(passe) });
                Ok(())
            });
            let _ = tx.send(r.unwrap_or(Err(None)));
            ctx.request_repaint();
        });
        rx
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    const DEVICE: &str = "0123456789abcdef0123456789abcdef";
    const NOW: i64 = 1_800_000_000;

    fn signer() -> SigningKey {
        SigningKey::from_bytes(&[7; 32])
    }

    fn pass_with(key: &SigningKey, payload: &Value) -> String {
        let json = serde_json::to_vec(payload).unwrap();
        format!("{}.{}", URL_SAFE_NO_PAD.encode(&json), URL_SAFE_NO_PAD.encode(key.sign(&json).to_bytes()))
    }

    fn payload() -> Value {
        json!({"v": 1, "amigo": 3, "aparelho": DEVICE, "app": "fusemovie", "apps": ["fusemovie", "fuseopenphoto"], "emitido": NOW - 10, "expira": NOW + 7 * 86_400})
    }

    fn pass() -> String {
        pass_with(&signer(), &payload())
    }

    fn with(k: &str, v: Value) -> String {
        let mut p = payload();
        p[k] = v;
        pass_with(&signer(), &p)
    }

    #[test]
    fn acesso_pass_checks_signature_expiry_app_device_and_version() {
        let key = signer().verifying_key();
        assert!(valid(&pass(), &key, DEVICE, NOW));
        assert!(!valid(&pass(), &key, DEVICE, NOW + 7 * 86_400), "expired");
        assert!(!valid(&pass(), &SigningKey::from_bytes(&[8; 32]).verifying_key(), DEVICE, NOW), "other key");
        assert!(!valid(&pass_with(&SigningKey::from_bytes(&[8; 32]), &payload()), &key, DEVICE, NOW), "signed by another key");
        assert!(!valid(&with("app", json!("fuseopenphoto")), &key, DEVICE, NOW), "other app");
        assert!(!valid(&with("apps", json!(["fuseopenphoto"])), &key, DEVICE, NOW), "app not enabled");
        assert!(!valid(&with("aparelho", json!("ffffffffffffffffffffffffffffffff")), &key, DEVICE, NOW), "other device");
        assert!(!valid(&pass(), &key, "ffffffffffffffffffffffffffffffff", NOW), "other device");
        assert!(!valid(&with("v", json!(2)), &key, DEVICE, NOW), "version");
        let good = pass();
        let mut corrupt = good.clone().into_bytes();
        corrupt[5] ^= 1;
        let corrupt = String::from_utf8(corrupt).unwrap();
        for bad in [&corrupt, &good[..good.len() - 3], &good[..good.len() / 2], &format!("{good}.x"), "", ".", "a.b", &"x".repeat(5000)] {
            assert!(!valid(bad, &key, DEVICE, NOW), "{bad:.40}");
        }
        // Every truncation and every bit flip of the signature part is refused, without panicking.
        let dot = good.find('.').unwrap();
        for i in 0..good.len() {
            assert!(!valid(&good[..i], &key, DEVICE, NOW));
        }
        for i in dot + 1..good.len() {
            let mut b = good.clone().into_bytes();
            b[i] ^= 0x20;
            if let Ok(s) = String::from_utf8(b) {
                assert!(!valid(&s, &key, DEVICE, NOW), "flip at {i}");
            }
        }
    }

    #[test]
    fn acesso_installer_key_parses() {
        assert!(verifying_key("t48/jZTTH5CBgUxMMI/x+bo8DfgvDb8IRoYRLqi6wOo=").is_some());
        assert!(verifying_key("").is_none());
        assert!(verifying_key("not base64!").is_none());
        assert!(verifying_key("AAAA").is_none());
    }

    #[test]
    fn acesso_file_round_trips_and_a_corrupt_one_gives_no_pass() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join(FILE);
        let fresh = load(&path);
        assert!(device_ok(&fresh.aparelho) && fresh.passe.is_none());
        let store = Store { aparelho: DEVICE.into(), passe: Some(pass()) };
        save(Some(&path), &store);
        assert_eq!(load(&path), store);
        for bad in [&b"{not json"[..], b"[]", b"{\"aparelho\": 5}", b"{\"aparelho\": \"short\", \"passe\": \"x\"}", b"\xff\xfe"] {
            std::fs::write(&path, bad).unwrap();
            let s = load(&path);
            assert!(s.passe.is_none() && device_ok(&s.aparelho));
        }
        std::fs::write(&path, vec![b' '; BODY_MAX as usize + 1]).unwrap();
        assert!(load(&path).passe.is_none());
        assert_ne!(new_device(), new_device());
    }

    #[test]
    fn acesso_renewal_outcomes() {
        let key = signer().verifying_key();
        let fresh = with("expira", json!(NOW + 14 * 86_400));
        assert_eq!(renewal(Ok((200, json!({"passe": fresh, "expira_em": 0}))), &key, DEVICE, NOW), Renewal::Renewed(fresh));
        assert_eq!(renewal(Ok((403, json!({"bloqueado": true}))), &key, DEVICE, NOW), Renewal::Blocked);
        // Network errors, other statuses and passes that do not check keep the stored one.
        assert_eq!(renewal(Err("timed out".into()), &key, DEVICE, NOW), Renewal::Keep);
        assert_eq!(renewal(Ok((401, json!({"erro": "Passe inválido"}))), &key, DEVICE, NOW), Renewal::Keep);
        assert_eq!(renewal(Ok((403, json!({"erro": "x"}))), &key, DEVICE, NOW), Renewal::Keep);
        assert_eq!(renewal(Ok((500, Value::Null)), &key, DEVICE, NOW), Renewal::Keep);
        assert_eq!(renewal(Ok((200, json!({"passe": "forged.pass"}))), &key, DEVICE, NOW), Renewal::Keep);
        // Offline within the 7 days the stored pass still opens the app; after them the gate shows.
        assert!(valid(&pass(), &key, DEVICE, NOW + 6 * 86_400));
        assert!(!valid(&pass(), &key, DEVICE, NOW + 8 * 86_400));
    }

    #[test]
    fn acesso_sign_in_reply_mapping() {
        let key = signer().verifying_key();
        assert_eq!(signed_in(Ok((200, json!({"passe": pass(), "expira_em": 1}))), &key, DEVICE, NOW), Ok(pass()));
        assert_eq!(signed_in(Ok((401, json!({"erro": "E-mail ou senha incorretos"}))), &key, DEVICE, NOW), Err(Some("E-mail ou senha incorretos".into())));
        assert_eq!(signed_in(Ok((200, json!({"passe": with("app", json!("x"))}))), &key, DEVICE, NOW), Err(None));
        assert_eq!(signed_in(Ok((502, Value::Null)), &key, DEVICE, NOW), Err(None));
        assert_eq!(signed_in(Err("dns".into()), &key, DEVICE, NOW), Err(None));
    }

    #[test]
    fn acesso_install_opens_with_a_valid_pass_and_gates_otherwise() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        let key_b64 = STANDARD.encode(signer().verifying_key().to_bytes());
        let ctx = egui::Context::default();
        let app = || FilmcraftApp::new(filmcraft_engine::Session::default());

        // First run: a device id is kept and the gate shows.
        let mut a = app();
        install_with(&mut a, &ctx, &key_b64, Some(path.clone()));
        assert!(a.studio.gate.shown && a.hooks.fuse_sign_in.is_some());
        let device = load(&path).aparelho;
        assert!(device_ok(&device));

        // A valid pass for this device opens the app (the renewal runs in the background).
        let mut p = payload();
        p["aparelho"] = json!(device);
        p["expira"] = json!(now() + 3600);
        save(Some(&path), &Store { aparelho: device.clone(), passe: Some(pass_with(&signer(), &p)) });
        let mut a = app();
        install_with(&mut a, &ctx, &key_b64, Some(path.clone()));
        assert!(!a.studio.gate.shown && a.studio.gate.renewal.is_some());

        // Sign out forgets the pass but keeps the device.
        (a.hooks.fuse_sign_out.as_mut().unwrap())();
        assert_eq!(load(&path), Store { aparelho: device.clone(), passe: None });

        // A bad embedded key keeps the gate closed.
        let mut a = app();
        install_with(&mut a, &ctx, "broken", Some(path.clone()));
        assert!(a.studio.gate.shown);
    }
}
