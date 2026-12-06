//! Motion graphics with HyperFrames (heygen-com/hyperframes, Apache-2.0): the AI writes an animated
//! HTML composition and the HyperFrames CLI renders it to MP4 (headless Chrome, then FFmpeg), which
//! the AI imports into the project with the editor's tools.
//!
//! Everything happens in the motion folder ([`dir`]): `Motion` beside the saved project, else the
//! app's own `motion` folder. The CLI runs on the Node.js installed with the app (`node\` beside it)
//! and is fetched by npx on first use; HyperFrames downloads its own Chrome. FFmpeg is never shipped
//! (AGENTS.md §2): the user installs it, from the AI panel's Install FFmpeg (winget), and [`Tools`]
//! finds it.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use filmcraft_ui_egui::codex_panel::{CodexEvent, MotionNotice};
use serde_json::{json, Value};

/// The HyperFrames CLI release the skills' launcher runs (the skills are vendored from it).
pub const CLI_VERSION: &str = "0.10.15";
/// HyperFrames' own settings for where FFmpeg and FFprobe are.
const FFMPEG_VAR: &str = "HYPERFRAMES_FFMPEG_PATH";
const FFPROBE_VAR: &str = "HYPERFRAMES_FFPROBE_PATH";
/// Claude Code's built-in tools when motion graphics are on (PowerShell is Windows' shell tool).
const CLAUDE_TOOLS: &str = if cfg!(windows) { "Read,Bash,PowerShell,Edit,Write,Skill" } else { "Read,Bash,Edit,Write,Skill" };

/// The panel could not open the FFmpeg installer.
pub const INSTALL_FAILED: &str = "Could not open the FFmpeg installer.";
/// Where there is no winget.
#[cfg_attr(windows, allow(dead_code))]
const INSTALL_ELSEWHERE: &str = "Install FFmpeg with your package manager, then start a new conversation.";

/// What the AI is told about motion graphics (with [`Setup::instructions`]' paths filled in).
const MOTION_INSTRUCTIONS: &str = "Motion graphics (animated titles, openers, lower thirds, animated captions, animated charts): \
use the `hyperframes` skill, working only in the motion folder `{dir}`: make each HyperFrames project in a subfolder there, render an MP4 into it, \
then import the MP4 with the `media_import` tool and place it on the timeline with the editor's commands. \
Run the HyperFrames CLI only as `node \"{launcher}\" <command> <args>` (that is what the skills mean by `npx hyperframes`), from the HyperFrames project's folder. \
Use the shell and the file tools only for HyperFrames work in the motion folder, never on the open project or its media: change the project only with the `fusemovie` tools. \
Never run `preview`, `play`, `auth`, `share`, `publish`, `cloud`, `events`, `feedback`, `telemetry` or `upgrade`, and never send usage notes, ratings or reports to HeyGen, \
even when a skill says to: skip those steps without asking. Check a composition with `lint`, `check` and `snapshot` before you render. Also available by name: `motion-effects`, `vox-explainer`, `launch-video`, `milestone-reveal`, `title-sequence-3d`, `animated-chart`, `brand-intake`, `reel-export` (ready-made motion pieces) and `animation-principles`, `beat-sync-editing`, `shot-composition`, `motion-art-direction`, `color-motion`, `motion-background` (craft and rhythm); render any of them with `hyperframes`.";
const NO_NODE: &str = "Motion graphics are not available here (Node.js was not found): say so if asked, and don't try HyperFrames.";
const NO_FFMPEG: &str = "FFmpeg is not installed, so HyperFrames cannot render yet: when motion graphics are asked for, \
ask the user to click Install FFmpeg in the AI panel and to tell you when it is done, then try again.";
const NOT_SAVED: &str = "The project is not saved, so the motion folder is in the app's data folder: \
suggest saving the project and starting a new conversation, to keep the motion files beside it.";

/// The motion folder for the project saved at `project` (`None`: not saved), and whether it is
/// beside the project.
pub fn dir(project: Option<&str>) -> Option<(PathBuf, bool)> {
    if let Some(parent) = project.and_then(|p| Path::new(p).parent()).filter(|p| !p.as_os_str().is_empty()) {
        return Some((parent.join("Motion"), true));
    }
    crate::codex::base_dir().map(|d| (d.join("motion"), false))
}

/// The programs HyperFrames needs, where they are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tools {
    pub node: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
    pub ffprobe: Option<PathBuf>,
}

impl Tools {
    /// Looks for Node.js (`FILMCRAFT_NODE`, the copy installed with the app, `PATH`) and FFmpeg and
    /// FFprobe (HyperFrames' own variables, `PATH`, then where winget installs Gyan.FFmpeg).
    pub fn find() -> Self {
        let path = std::env::var_os("PATH");
        let local = std::env::var_os("LOCALAPPDATA").filter(|v| cfg!(windows) && !v.is_empty()).map(PathBuf::from);
        let bundled = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("node").join(exe_name("node"))));
        Self {
            node: find_node(std::env::var_os("FILMCRAFT_NODE"), bundled, path.as_deref()),
            ffmpeg: find_ff("ffmpeg", std::env::var_os(FFMPEG_VAR), path.as_deref(), local.as_deref()),
            ffprobe: find_ff("ffprobe", std::env::var_os(FFPROBE_VAR), path.as_deref(), local.as_deref()),
        }
    }

    /// What is missing for motion graphics, if anything.
    pub fn notice(&self) -> Option<MotionNotice> {
        if self.node.is_none() {
            Some(MotionNotice::NoNode)
        } else if self.ffmpeg.is_none() || self.ffprobe.is_none() {
            Some(MotionNotice::NoFfmpeg)
        } else {
            None
        }
    }

    /// The AI process's variables: `path` with Node.js and FFmpeg first (npx comes with Node.js),
    /// FFmpeg for HyperFrames, its telemetry off and its release pinned.
    pub fn env(&self, path: Option<&OsStr>) -> Vec<(String, OsString)> {
        let mut dirs: Vec<PathBuf> = [&self.node, &self.ffmpeg].into_iter().flatten().filter_map(|p| p.parent().map(Path::to_path_buf)).collect();
        dirs.extend(path.map(|p| std::env::split_paths(p).collect::<Vec<_>>()).unwrap_or_default());
        let mut env = Vec::new();
        if let Ok(joined) = std::env::join_paths(dirs) {
            env.push(("PATH".to_string(), joined));
        }
        for (var, tool) in [(FFMPEG_VAR, &self.ffmpeg), (FFPROBE_VAR, &self.ffprobe)] {
            if let Some(tool) = tool {
                env.push((var.to_string(), tool.clone().into_os_string()));
            }
        }
        // HyperFrames' opt-outs (packages/cli/src/telemetry): no usage events to HeyGen.
        for (var, value) in [
            ("HYPERFRAMES_NO_TELEMETRY", "1"),
            ("DO_NOT_TRACK", "1"),
            ("HYPERFRAMES_NO_UPDATE_CHECK", "1"),
            ("HYPERFRAMES_STANDALONE_CLI_VERSION", CLI_VERSION),
        ] {
            env.push((var.to_string(), value.into()));
        }
        env
    }
}

fn exe_name(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// `name` in a directory of `path`.
fn on_path(name: &str, path: Option<&OsStr>) -> Option<PathBuf> {
    std::env::split_paths(path?).map(|dir| dir.join(name)).find(|p| p.is_file())
}

/// Node.js: `configured` (trusted as given, like `FILMCRAFT_CLAUDE`), else `bundled` if it is
/// there, else on `path`.
fn find_node(configured: Option<OsString>, bundled: Option<PathBuf>, path: Option<&OsStr>) -> Option<PathBuf> {
    if let Some(node) = configured.filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(node));
    }
    bundled.filter(|p| p.is_file()).or_else(|| on_path(&exe_name("node"), path))
}

/// FFmpeg's `name` (ffmpeg or ffprobe): `configured` if that file exists, else on `path`, else in
/// winget's links or its Gyan.FFmpeg package under `local` (`%LOCALAPPDATA%`).
fn find_ff(name: &str, configured: Option<OsString>, path: Option<&OsStr>, local: Option<&Path>) -> Option<PathBuf> {
    let exe = exe_name(name);
    if let Some(file) = configured.filter(|p| !p.is_empty()).map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(file);
    }
    if let Some(file) = on_path(&exe, path) {
        return Some(file);
    }
    let winget = local?.join("Microsoft").join("WinGet");
    let link = winget.join("Links").join(&exe);
    if link.is_file() {
        return Some(link);
    }
    // Packages\Gyan.FFmpeg_<source>\ffmpeg-<version>-full_build\bin\ffmpeg.exe
    let packages = std::fs::read_dir(winget.join("Packages")).ok()?;
    let gyan = packages.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("Gyan.FFmpeg")).map(|e| e.path());
    gyan.flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path().join("bin").join(&exe)).collect::<Vec<_>>())
        .find(|p| p.is_file())
}

/// `path` with forward slashes, as the AI writes it in a command.
fn slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// `path` as an absolute path in a Claude Code file rule: `C:\a` is `//c/a`, `/a` is `//a`.
fn rule_path(path: &Path) -> String {
    let s = slash(path);
    match s.split_once(":/") {
        Some((drive, rest)) if drive.len() == 1 => format!("//{}/{rest}", drive.to_ascii_lowercase()),
        _ => format!("/{s}"),
    }
}

/// Motion graphics for one AI process: its folder, the skills' launcher and the tools found.
#[derive(Debug, Clone)]
pub struct Setup {
    pub dir: PathBuf,
    pub launcher: PathBuf,
    /// The motion folder is beside the saved project.
    pub saved: bool,
    pub tools: Tools,
}

impl Setup {
    /// Creates the motion folder for `project` and installs the HyperFrames skills in the folder
    /// `skills` gives for it. `None` (logged) when there is no motion folder.
    pub fn new(project: Option<&str>, skills: impl FnOnce(&Path) -> PathBuf) -> Option<Self> {
        let (dir, saved) = dir(project)?;
        if let Err(e) = std::fs::create_dir_all(&dir) {
            log::warn!("no motion graphics: could not create {}: {e}", dir.display());
            return None;
        }
        let skills = skills(&dir);
        crate::skills::install_hyperframes(&skills);
        crate::skills::install_fusemovie(&skills);
        for root in cache_roots() {
            // Codex's sandbox takes only folders that exist; HyperFrames and npm fill them in.
            let _ = std::fs::create_dir_all(root);
        }
        Some(Self { launcher: skills.join(crate::skills::HYPERFRAMES_LAUNCHER), dir, saved, tools: Tools::find() })
    }

    /// The paragraph the AI's instructions end with.
    pub fn instructions(&self) -> String {
        let mut text = MOTION_INSTRUCTIONS.replace("{dir}", &slash(&self.dir)).replace("{launcher}", &slash(&self.launcher));
        match self.tools.notice() {
            Some(MotionNotice::NoNode) => text = NO_NODE.to_string(),
            Some(MotionNotice::NoFfmpeg) => text = format!("{text} {NO_FFMPEG}"),
            None => {}
        }
        if !self.saved {
            text = format!("{text} {NOT_SAVED}");
        }
        text
    }

    /// Claude Code's `--tools`.
    pub fn claude_tools(&self) -> &'static str {
        CLAUDE_TOOLS
    }

    /// Claude Code's permission rules for HyperFrames: the launcher (as the instructions write it,
    /// and with backslashes), `npx hyperframes`, `ffprobe` (the skills check renders with it), file
    /// edits in the motion folder and the two skills. Nothing else runs (`dontAsk`).
    pub fn claude_rules(&self) -> Vec<String> {
        let mut commands = vec![format!("node \"{}\" *", slash(&self.launcher)), "npx hyperframes *".to_string(), "ffprobe *".to_string()];
        if cfg!(windows) {
            commands.push(format!("node \"{}\" *", self.launcher.display()));
        }
        let shells: &[&str] = if cfg!(windows) { &["Bash", "PowerShell"] } else { &["Bash"] };
        let mut rules: Vec<String> = shells.iter().flat_map(|shell| commands.iter().map(move |c| format!("{shell}({c})"))).collect();
        let files = format!("{}/**", rule_path(&self.dir));
        rules.extend([format!("Edit({files})"), format!("Write({files})"), "Skill(hyperframes)".to_string(), "Skill(hyperframes-cli)".to_string()]);
        rules
    }

    /// Codex's per-conversation settings: the sandbox may reach the network (npx fetches the CLI and
    /// HyperFrames its Chrome on first use) and write their caches, and commands get [`Tools::env`].
    pub fn codex_config(&self) -> Value {
        let roots = cache_roots();
        let env: serde_json::Map<String, Value> =
            self.tools.env(std::env::var_os("PATH").as_deref()).into_iter().map(|(k, v)| (k, Value::String(v.to_string_lossy().into_owned()))).collect();
        json!({
            "sandbox_workspace_write.network_access": true,
            "sandbox_workspace_write.writable_roots": roots.iter().map(|r| r.to_string_lossy().into_owned()).collect::<Vec<_>>(),
            "shell_environment_policy.set": env,
        })
    }
}

/// Where npx keeps the CLI and HyperFrames its Chrome: outside the motion folder, so Codex's
/// sandbox must be allowed to write there.
fn cache_roots() -> Vec<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|v| !v.is_empty()).map(PathBuf::from);
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| cfg!(windows) && !v.is_empty()).map(PathBuf::from);
    let npm = if cfg!(windows) { local.map(|l| l.join("npm-cache")) } else { home.as_ref().map(|h| h.join(".npm")) };
    [home.map(|h| h.join(".cache").join("hyperframes")), npm].into_iter().flatten().collect()
}

/// Opens winget's install of Gyan.FFmpeg in a console window of its own (visible: the user sees it
/// and its agreements; `pause` keeps a failure readable).
#[cfg(windows)]
fn open_installer() -> Result<(), String> {
    use std::os::windows::process::CommandExt as _;
    let script = format!(
        "$Host.UI.RawUI.WindowTitle = '{}: FFmpeg'; winget install --id Gyan.FFmpeg -e --accept-source-agreements --accept-package-agreements; if ($LASTEXITCODE) {{ pause }}",
        filmcraft_ui_egui::codex_panel::APP_NAME
    );
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-Command", &script]);
    // CREATE_NEW_CONSOLE, as Claude's sign-in.
    cmd.creation_flags(0x0000_0010);
    cmd.spawn().map(drop).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn open_installer() -> Result<(), String> {
    Err(INSTALL_ELSEWHERE.into())
}

/// How long the app keeps looking for FFmpeg after opening its installer.
const INSTALL_WAIT: std::time::Duration = std::time::Duration::from_secs(30 * 60);

/// Install FFmpeg: opens the installer, then reports on `events` once FFmpeg is found.
pub fn install_ffmpeg(events: &Sender<CodexEvent>, ctx: &egui::Context) {
    if let Err(e) = open_installer() {
        log::warn!("FFmpeg installer: {e}");
        let message = if cfg!(windows) { INSTALL_FAILED.to_string() } else { e };
        let _ = events.send(CodexEvent::Error(message));
        ctx.request_repaint();
        return;
    }
    let (events, ctx) = (events.clone(), ctx.clone());
    std::thread::spawn(move || {
        let start = std::time::Instant::now();
        while start.elapsed() < INSTALL_WAIT {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let notice = Tools::find().notice();
            if notice != Some(MotionNotice::NoFfmpeg) {
                let _ = events.send(CodexEvent::Motion(notice));
                ctx.request_repaint();
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fusemovie-motion-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"").unwrap();
    }

    #[test]
    fn the_motion_folder_is_beside_the_saved_project() {
        let (dir, saved) = dir(Some("C:/work/Film/film.fcproj")).unwrap();
        assert_eq!(dir, Path::new("C:/work/Film").join("Motion"));
        assert!(saved);
        if let Some((dir, saved)) = super::dir(None) {
            assert!(dir.ends_with("motion") && !saved);
        }
    }

    #[test]
    fn ffmpeg_is_found_in_its_variable_then_path_then_winget() {
        let root = temp("ff");
        let exe = exe_name("ffmpeg");
        let (custom, on_path_dir, local) = (root.join("custom").join(&exe), root.join("bin"), root.join("local"));
        // Nothing anywhere: not found, and a configured file that is missing does not count.
        assert_eq!(find_ff("ffmpeg", Some(custom.clone().into()), None, Some(&local)), None);
        // winget's package folder.
        let package = local.join("Microsoft/WinGet/Packages/Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe/ffmpeg-9.0-full_build/bin").join(&exe);
        touch(&package);
        assert_eq!(find_ff("ffmpeg", None, None, Some(&local)), Some(package.clone()));
        assert_eq!(find_ff("ffprobe", None, None, Some(&local)), None);
        // winget's links come before the package folder.
        let link = local.join("Microsoft/WinGet/Links").join(&exe);
        touch(&link);
        assert_eq!(find_ff("ffmpeg", None, None, Some(&local)), Some(link));
        // PATH before winget, the variable before PATH.
        touch(&on_path_dir.join(&exe));
        let path = std::env::join_paths([root.join("empty"), on_path_dir.clone()]).unwrap();
        assert_eq!(find_ff("ffmpeg", None, Some(&path), Some(&local)), Some(on_path_dir.join(&exe)));
        touch(&custom);
        assert_eq!(find_ff("ffmpeg", Some(custom.clone().into()), Some(&path), Some(&local)), Some(custom));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn node_is_the_variable_then_the_bundled_copy_then_path() {
        let root = temp("node");
        let (bundled, path_dir) = (root.join("app/node").join(exe_name("node")), root.join("path"));
        let path = path_dir.clone().into_os_string();
        assert_eq!(find_node(None, Some(bundled.clone()), Some(&path)), None);
        touch(&path_dir.join(exe_name("node")));
        assert_eq!(find_node(None, Some(bundled.clone()), Some(&path)), Some(path_dir.join(exe_name("node"))));
        touch(&bundled);
        assert_eq!(find_node(None, Some(bundled.clone()), Some(&path)), Some(bundled));
        assert_eq!(find_node(Some("D:/n/node.exe".into()), None, None), Some(PathBuf::from("D:/n/node.exe")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn without_node_or_ffmpeg_the_ai_is_told_and_the_panel_warned() {
        let mut setup = Setup {
            dir: "C:/p/Motion".into(),
            launcher: "C:/a/claude/.claude/skills/hyperframes/scripts/plugin-cli.mjs".into(),
            saved: true,
            tools: Tools::default(),
        };
        assert_eq!(setup.tools.notice(), Some(MotionNotice::NoNode));
        assert_eq!(setup.instructions(), NO_NODE);
        setup.tools.node = Some("C:/app/node/node.exe".into());
        assert_eq!(setup.tools.notice(), Some(MotionNotice::NoFfmpeg));
        let text = setup.instructions();
        assert!(text.contains("Install FFmpeg") && text.contains("`hyperframes` skill") && text.contains("media_import"));
        assert!(text.contains("node \"C:/a/claude/.claude/skills/hyperframes/scripts/plugin-cli.mjs\""));
        assert!(text.contains("`events`") && text.contains("`feedback`"), "telemetry commands are forbidden");
        setup.tools.ffmpeg = Some("C:/ff/bin/ffmpeg.exe".into());
        setup.tools.ffprobe = Some("C:/ff/bin/ffprobe.exe".into());
        assert_eq!(setup.tools.notice(), None);
        assert!(!setup.instructions().contains("Install FFmpeg"));
        setup.saved = false;
        assert!(setup.instructions().contains("not saved"));
    }

    #[test]
    fn the_ai_gets_node_and_ffmpeg_first_on_path_and_telemetry_off() {
        let tools =
            Tools { node: Some("C:/app/node/node.exe".into()), ffmpeg: Some("C:/ff/bin/ffmpeg.exe".into()), ffprobe: Some("C:/ff/bin/ffprobe.exe".into()) };
        let env = tools.env(Some(OsStr::new("C:/Windows")));
        let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.to_string_lossy().into_owned());
        let path = get("PATH").unwrap();
        let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
        assert_eq!(dirs, [PathBuf::from("C:/app/node"), PathBuf::from("C:/ff/bin"), PathBuf::from("C:/Windows")]);
        assert_eq!(get(FFMPEG_VAR).as_deref(), Some("C:/ff/bin/ffmpeg.exe"));
        assert_eq!(get(FFPROBE_VAR).as_deref(), Some("C:/ff/bin/ffprobe.exe"));
        assert_eq!(get("HYPERFRAMES_NO_TELEMETRY").as_deref(), Some("1"));
        assert_eq!(get("DO_NOT_TRACK").as_deref(), Some("1"));
        assert_eq!(get("HYPERFRAMES_STANDALONE_CLI_VERSION").as_deref(), Some(CLI_VERSION));
    }

    #[test]
    fn claude_may_run_only_the_launcher_and_edit_only_the_motion_folder() {
        let setup = Setup {
            dir: PathBuf::from(r"C:\My Films\Motion"),
            launcher: PathBuf::from(r"C:\App\claude\.claude\skills\hyperframes\scripts\plugin-cli.mjs"),
            saved: true,
            tools: Tools::default(),
        };
        let rules = setup.claude_rules();
        assert!(rules.contains(&r#"Bash(node "C:/App/claude/.claude/skills/hyperframes/scripts/plugin-cli.mjs" *)"#.to_string()), "{rules:?}");
        assert!(rules.contains(&"Bash(npx hyperframes *)".to_string()));
        assert!(rules.contains(&"Edit(//c/My Films/Motion/**)".to_string()) && rules.contains(&"Write(//c/My Films/Motion/**)".to_string()));
        assert!(rules.contains(&"Skill(hyperframes)".to_string()));
        assert!(!rules.iter().any(|r| r == "Bash" || r.starts_with("Bash(node *") || r.starts_with("Bash(node:")), "no node or shell for anything else");
        if cfg!(windows) {
            assert!(rules.contains(&r#"PowerShell(node "C:\App\claude\.claude\skills\hyperframes\scripts\plugin-cli.mjs" *)"#.to_string()));
        }
        assert_eq!(rule_path(Path::new("/home/a/Motion")), "//home/a/Motion");
    }

    #[test]
    fn codex_may_reach_the_network_and_gets_the_same_variables() {
        let setup = Setup {
            dir: "C:/p/Motion".into(),
            launcher: "C:/p/Motion/.agents/skills/hyperframes/scripts/plugin-cli.mjs".into(),
            saved: true,
            tools: Tools::default(),
        };
        let config = setup.codex_config();
        assert_eq!(config["sandbox_workspace_write.network_access"], true);
        assert!(config["sandbox_workspace_write.writable_roots"].is_array());
        assert_eq!(config["shell_environment_policy.set"]["HYPERFRAMES_NO_TELEMETRY"], "1");
    }
}
