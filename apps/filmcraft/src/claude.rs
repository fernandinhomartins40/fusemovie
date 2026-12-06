//! Window › Codex with Claude chosen as the provider: runs the Claude Code CLI installed with the
//! app (`claude -p` with JSON streamed both ways), with this window as the MCP server
//! `fusemovie` (`filmcraft-cli mcp --bridge … --agent …`). It speaks the same [`CodexLink`] as
//! [`crate::codex`], so the chat and Create with AI work with either provider.
//!
//! Like Codex, Claude Code runs with its own folder ([`home`]: sign-in, sessions, the Higgsfield
//! server), apart from the user's own Claude Code. Sign in opens Claude Code's own `auth login` in a
//! console window; the app only checks that its sign-in file exists, never reads it, and keeps
//! keys and tokens from the user's environment out of the process. The control token reaches the bridge through
//! the environment only ([`TOKEN_VAR`]): the MCP config names it as `${FILMCRAFT_CONTROL_TOKEN}`,
//! which Claude Code expands, so it is never in an argument, a file or a log.
//!
//! One `claude` process serves a conversation; it starts with the first message and continues the
//! session (`--resume`) after Stop, a model change or a crash.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Sender, channel};

use filmcraft_ui_egui::codex_panel::{APP_NAME, CodexEvent, CodexLink, CodexModel, CodexRequest};
use serde_json::{Value, json};

use crate::codex::TOKEN_VAR;

/// The account the panel shows once signed in (Claude Code does not say who, without reading its file).
const ACCOUNT: &str = "Claude";

/// The MCP server name Claude sees (its tools read `mcp__fusemovie__tool`).
const SERVER: &str = "fusemovie";
/// The agent id the chat's requests carry (`--agent`), the same with Codex: its cursor.
pub use filmcraft_ui_egui::agent_cursors::CHAT_AGENT;
/// The Tomadas agent: it also gets the user's own `higgsfield` server (user scope, signed in by
/// Claude Code), so it runs without `--strict-mcp-config`, and may call every Higgsfield tool
/// (their names are not published).
pub const SHOTS_AGENT: &str = "tomadas";
/// The model a new chat uses.
const DEFAULT_MODEL: &str = "sonnet";

/// The error when [`find_claude`] finds nothing.
pub const NOT_FOUND: &str = "Claude Code not found: install it from code.claude.com, or set FILMCRAFT_CLAUDE";
/// Claude Code answered that nobody is signed in.
pub const SIGN_IN: &str = "Claude Code is not signed in: click Sign in with Claude, then send your message again.";
/// Where there is no sign-in window (not Windows).
#[cfg_attr(windows, allow(dead_code))]
const SIGN_IN_TERMINAL: &str = "Claude Code is not signed in. Open a terminal, run claude and sign in, then send your message again.";
/// Claude Code ended in the middle of a turn without saying why.
const STOPPED: &str = "Claude Code stopped.";
/// The editor's MCP server did not start inside Claude Code.
const NO_TOOLS: &str = "The editor's tools did not connect to Claude Code.";
/// The Tomadas agent tried a second paid Higgsfield call for one confirmed shot.
const SECOND_SPEND: &str = "Stopped the Shots agent: it tried a second Higgsfield generation that was not confirmed.";

/// What Claude is told about where it runs (appended to Claude Code's own system prompt).
const INSTRUCTIONS: &str = "You are running inside {app}, a video editor, as its built-in assistant. \
Act on the user's open project only with the `fusemovie` MCP tools: `command_list` finds the editor's commands \
(timeline, clips, tracks, effects, transitions, captions, markers, titles, audio, export), `command_run` and `command_batch` run them (every edit is undoable), \
`doc_inspect`, `project_inspect` and `sequence_inspect` read the project and the active sequence (ids, times, tracks, clips), \
`media_import` imports files by path, and `render_preview` renders the sequence frame at `seconds` (optionally only a `region` of it, to see details). \
Time is in ticks (254016000000 per second); commands also accept `seconds`, `frame` or `timecode`. \
Inspect before you edit, and check the result with a preview. \
Load the `fusemovie` skill before editing: it is the full guide to the commands, the workflow and the recipes. \
Every edit moves your cursor on screen to where it happened; never invent ids (read them with the inspect tools) and ask when media is missing. \
For a whole video from the user's material and a briefing, start the agent team instead of editing step by step: \
`command_run` with `{\"id\":\"team.start\",\"params\":{\"briefing\":\"...\",\"recipe\":\"talking_reel|product_ad|tutorial\",\"duration\":30,\"format\":\"9:16|1:1|16:9\"}}`. \
A `Reference file:` line gives the path of a file the user attached: look at images with the Read tool and follow their style, colours and composition; \
read scripts or subtitles the same way; import a file only when asked. \
You cannot generate images here. Answer in the user's language, briefly.";

/// The Claude Code CLI: `FILMCRAFT_CLAUDE`, else the copy installed with the app, else `PATH`
/// (the native installer's `claude.exe` first, then npm's `claude.cmd` shim on Windows).
pub fn find_claude() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("FILMCRAFT_CLAUDE").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(path));
    }
    crate::codex::sibling("claude").or_else(|| crate::codex::on_path(if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] }))
}

/// Claude Code's folder for this app (`CLAUDE_CONFIG_DIR`): `%APPDATA%\<brand>\claude-home`.
pub fn home() -> Option<PathBuf> {
    crate::codex::base_dir().map(|d| d.join("claude-home"))
}

/// Variables that would sign Claude Code in elsewhere or bill another account.
const FOREIGN: [&str; 6] =
    ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_BASE_URL", "ANTHROPIC_CUSTOM_HEADERS", "CLAUDE_CONFIG_DIR"];

/// Gives `cmd` this app's Claude Code folder and none of the user's keys or tokens.
pub fn own_env(cmd: &mut Command) -> &mut Command {
    for var in FOREIGN {
        cmd.env_remove(var);
    }
    if let Some(home) = home() {
        cmd.env("CLAUDE_CONFIG_DIR", home);
    }
    cmd
}

/// Whether Claude Code is signed in, in `home`: its sign-in file exists (never read here). Only
/// Windows and Linux keep it in a file; elsewhere the first message tells.
fn signed_in(home: Option<&Path>) -> bool {
    !cfg!(windows) || home.is_some_and(|h| h.join(".credentials.json").is_file())
}

/// Opens Claude Code's own sign-in (`claude auth login`) in a console window: the browser and the
/// account are Claude Code's business, the app only waits for its sign-in file.
#[cfg(windows)]
fn open_sign_in(claude: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt as _;
    if let Some(home) = home() {
        std::fs::create_dir_all(&home).map_err(|e| format!("could not create {}: {e}", home.display()))?;
    }
    // The path goes in the environment: no quoting to break. `pause` keeps a failure readable.
    let script = format!("$Host.UI.RawUI.WindowTitle = '{APP_NAME}: Claude'; & $env:FUSEMOVIE_CLAUDE auth login --claudeai; if ($LASTEXITCODE) {{ pause }}");
    let mut cmd = Command::new("powershell.exe");
    own_env(&mut cmd).env("FUSEMOVIE_CLAUDE", claude).args(["-NoProfile", "-Command", &script]);
    // CREATE_NEW_CONSOLE: a window of its own, visible, so the user sees the sign-in.
    cmd.creation_flags(0x0000_0010);
    cmd.spawn().map(drop).map_err(|e| format!("could not open the Claude sign-in: {e}"))
}

#[cfg(not(windows))]
fn open_sign_in(_claude: &Path) -> Result<(), String> {
    Err(SIGN_IN_TERMINAL.into())
}

/// How long the app waits for the sign-in file after opening the sign-in.
const SIGN_IN_WAIT: std::time::Duration = std::time::Duration::from_secs(600);

/// How one Claude Code process runs. The chat uses [`Options::chat`]; team agents add servers and
/// tools (the Shots agent adds the user-scope Higgsfield server, without `strict`).
#[derive(Debug, Clone)]
pub struct Options<'a> {
    /// The team agent id its editor requests carry (`--agent`: a-z, 0-9, -; 1-24).
    pub agent: &'a str,
    /// A model alias (`sonnet`, `opus`, `haiku`) or full name; `None` = Claude Code's default.
    pub model: Option<&'a str>,
    /// More MCP servers for `--mcp-config`, by name, each in Claude Code's server format.
    pub servers: &'a [(&'a str, Value)],
    /// More tools that run without asking (permission rules such as `mcp__higgsfield`).
    pub tools: &'a [&'a str],
    /// `--strict-mcp-config`: only the servers given here, none of the user's own.
    pub strict: bool,
    /// The session to continue (`--resume`).
    pub resume: Option<&'a str>,
    /// Motion graphics (HyperFrames): the chat's motion folder, shell and file rules.
    pub motion: Option<&'a crate::motion::Setup>,
}

impl<'a> Options<'a> {
    /// The chat: only the editor's server, strict.
    pub fn chat(model: Option<&'a str>, resume: Option<&'a str>) -> Self {
        Self { agent: CHAT_AGENT, model, servers: &[], tools: &[], strict: true, resume, motion: None }
    }
}

/// The `claude` arguments for a control server on `port`, bridged by `cli`. The token is never
/// among them: the server's `env` names it as `${FILMCRAFT_CONTROL_TOKEN}`, expanded by Claude Code
/// from the process environment.
pub fn args(cli: &Path, port: u16, o: &Options) -> Vec<String> {
    let mut servers = serde_json::Map::new();
    servers.insert(
        SERVER.into(),
        json!({
            "type": "stdio",
            "command": cli.to_string_lossy(),
            "args": ["mcp", "--bridge", format!("127.0.0.1:{port}"), "--agent", o.agent],
            "env": {TOKEN_VAR: format!("${{{TOKEN_VAR}}}")},
        }),
    );
    for (name, config) in o.servers {
        servers.insert((*name).into(), config.clone());
    }
    // `Skill`: the `fusemovie` skill (crate::skills) in the app's Claude Code folder
    let mut allowed = [format!("mcp__{SERVER}"), "Skill".into()].into_iter().chain(o.tools.iter().map(|t| (*t).to_owned())).collect::<Vec<_>>();
    allowed.extend(o.motion.map(crate::motion::Setup::claude_rules).unwrap_or_default());
    let allowed = allowed.join(",");
    let mut args: Vec<String> = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"].map(String::from).into();
    args.extend(["--mcp-config".into(), json!({"mcpServers": servers}).to_string()]);
    if o.strict {
        args.push("--strict-mcp-config".into());
    }
    // Only reading among the built-in tools (attached files, skills), and with motion graphics the
    // shell and file tools, which the rules limit to HyperFrames in the motion folder. `dontAsk` denies
    // whatever would prompt, as nobody answers prompts here, even if the user's settings say otherwise.
    let tools = o.motion.map_or("Read,Skill", crate::motion::Setup::claude_tools);
    args.extend(["--allowedTools".into(), allowed, "--tools".into(), tools.into(), "--permission-mode".into(), "dontAsk".into()]);
    if let Some(motion) = o.motion {
        // A working folder of its own (the process stays in the app's folder, away from the
        // project's settings); its `.claude/skills` are not where the skills come from.
        args.extend(["--add-dir".into(), motion.dir.to_string_lossy().into_owned()]);
    }
    if let Some(model) = o.model {
        args.extend(["--model".into(), model.into()]);
    }
    let mut prompt = INSTRUCTIONS.replace("{app}", APP_NAME);
    if let Some(motion) = o.motion {
        prompt = format!("{prompt} {}", motion.instructions());
    }
    args.extend(["--append-system-prompt".into(), prompt]);
    if let Some(session) = o.resume {
        args.extend(["--resume".into(), session.into()]);
    }
    args
}

/// A user message on Claude Code's input stream; files go as paths.
fn user_message(text: &str, files: &[String]) -> Value {
    let mut prompt = text.to_owned();
    for file in files {
        prompt.push_str(&format!("\n\nReference file: {file}"));
    }
    json!({"type": "user", "message": {"role": "user", "content": [{"type": "text", "text": prompt}]}})
}

/// The models offered in the chat (Claude Code's aliases follow the newest of each family).
fn models() -> Vec<CodexModel> {
    [("sonnet", "Sonnet"), ("opus", "Opus"), ("haiku", "Haiku")]
        .map(|(id, name)| CodexModel { id: id.into(), name: name.into(), description: String::new() })
        .into()
}

/// Claude Code's answer when nobody is signed in (or the key is wrong).
fn is_auth(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    ["/login", "not logged in", "invalid api key", "authentication_failed"].iter().any(|s| t.contains(s))
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// The text of a tool result's `content` (a string or text blocks).
fn content_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(blocks)) => blocks.iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// What one line of Claude Code's output means for the chat.
#[derive(Debug, Default, PartialEq)]
struct Line {
    events: Vec<CodexEvent>,
    /// The session the line belongs to.
    session: Option<String>,
    /// The turn ended (a `result`).
    done: bool,
    /// The tools the line calls (`mcp__server__tool`).
    tools: Vec<String>,
}

/// One confirmed shot is one paid Higgsfield call: a Tomadas process gets one. Its tool names are
/// not published, so any `higgsfield` tool that is not plainly a read counts as one that can spend.
fn spends_credits(tool: &str) -> bool {
    const READS: [&str; 10] = ["get", "list", "status", "balance", "credit", "search", "model", "history", "result", "wait"];
    tool.strip_prefix("mcp__higgsfield__").is_some_and(|t| {
        let t = t.to_ascii_lowercase();
        !READS.iter().any(|r| t.contains(r))
    })
}

/// Adds the paid calls in `tools` to `spent`; true once a process has made more than one.
fn over_one_spend(spent: &mut usize, tools: &[String]) -> bool {
    *spent += tools.iter().filter(|t| spends_credits(t)).count();
    *spent > 1
}

fn read_line(v: &Value) -> Line {
    let mut line = Line { session: text(v, "session_id"), ..Line::default() };
    let blocks = |v: &Value| v.get("message").and_then(|m| m.get("content")).and_then(Value::as_array).cloned().unwrap_or_default();
    match (v.get("type").and_then(Value::as_str), v.get("subtype").and_then(Value::as_str)) {
        (Some("system"), Some("init")) => {
            let servers = v.get("mcp_servers").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
            let failed =
                servers.iter().any(|s| text(s, "name").as_deref() == Some(SERVER) && !matches!(text(s, "status").as_deref(), Some("connected" | "pending")));
            let skipped = v.get("mcp_server_errors").and_then(Value::as_array).is_some_and(|e| e.iter().any(|s| text(s, "name").as_deref() == Some(SERVER)));
            if failed || skipped {
                line.events.push(CodexEvent::Error(NO_TOOLS.into()));
            }
        }
        (Some("assistant"), _) => {
            if let Some(error) = text(v, "error") {
                // A failed request (sign-in, billing, …): its text is Claude Code's own message.
                let said = blocks(v).iter().filter_map(|b| text(b, "text")).collect::<Vec<_>>().join("\n");
                line.events.push(CodexEvent::Error(if is_auth(&error) || is_auth(&said) { SIGN_IN.into() } else { said }));
                return line;
            }
            let id = v.get("message").and_then(|m| text(m, "id")).unwrap_or_default();
            for (i, block) in blocks(v).iter().enumerate() {
                match block.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        if let Some(t) = text(block, "text").filter(|t| !t.trim().is_empty()) {
                            line.events.push(CodexEvent::AssistantDone { item: format!("{id}-{i}"), text: t });
                        }
                    }
                    Some("tool_use") => {
                        let name = text(block, "name").unwrap_or_default();
                        line.tools.push(name.clone());
                        // `mcp__server__tool` reads `server › tool`, as Codex's steps do.
                        let step = match name.strip_prefix("mcp__").and_then(|n| n.split_once("__")) {
                            Some((server, tool)) => format!("{server} › {tool}"),
                            None => name,
                        };
                        line.events.push(CodexEvent::Activity(step));
                    }
                    _ => {}
                }
            }
        }
        (Some("user"), _) => {
            for block in blocks(v) {
                if block.get("type").and_then(Value::as_str) == Some("tool_result") && block.get("is_error").and_then(Value::as_bool) == Some(true) {
                    line.events.push(CodexEvent::Error(content_text(block.get("content"))));
                }
            }
        }
        (Some("result"), _) => {
            line.done = true;
            let said = text(v, "result").unwrap_or_default();
            if v.get("is_error").and_then(Value::as_bool) == Some(true) || is_auth(&said) {
                let error = if is_auth(&said) {
                    SIGN_IN.to_owned()
                } else if said.is_empty() {
                    text(v, "subtype").unwrap_or_else(|| STOPPED.into())
                } else {
                    said
                };
                line.events.push(CodexEvent::Error(error));
            }
        }
        _ => {}
    }
    line
}

enum Input {
    Ui(CodexRequest),
    /// A line from process number `.0`.
    Line(u64, Value),
    /// Process number `.0` ended; its last line on stderr.
    Exited(u64, Option<String>),
    /// The window dropped its end.
    Closed,
}

/// Ends `child` and whatever it started (the npm shim's node, the bridge) at once.
fn kill(child: &mut Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .creation_flags(0x0800_0000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

struct Driver {
    /// The `--agent` id its requests carry.
    agent: String,
    claude: PathBuf,
    cli: PathBuf,
    port: u16,
    token: String,
    cwd: PathBuf,
    /// The open project (`Some(None)`: not saved), as the chat last said: motion graphics go beside
    /// it. `None` (team agents): no motion graphics.
    project: Option<Option<String>>,
    /// The tools found when the running process started: when they change, the next message
    /// starts a new one (same session) that sees them.
    motion_tools: Option<crate::motion::Tools>,
    /// The running process, its number and its input.
    child: Option<(u64, Child, ChildStdin)>,
    spawned: u64,
    session: Option<String>,
    model: String,
    /// The model changed: the next message starts a new process.
    respawn: bool,
    busy: bool,
    /// Higgsfield calls that can spend credits, in this process (Tomadas only).
    spends: usize,
    /// This turn already said to sign in.
    told_sign_in: bool,
    inputs: Sender<Input>,
    events: Sender<CodexEvent>,
    ctx: egui::Context,
}

impl Driver {
    fn emit(&self, event: CodexEvent) {
        let _ = self.events.send(event);
        self.ctx.request_repaint();
    }

    fn stop_process(&mut self) {
        if let Some((_, mut child, stdin)) = self.child.take() {
            drop(stdin);
            kill(&mut child);
        }
    }

    fn spawn(&mut self) -> Result<(), String> {
        let shots = self.agent == SHOTS_AGENT;
        let tools: &[&str] = if shots { &["mcp__higgsfield"] } else { &[] };
        // The skills go in this process's own folder (project skills of the app's folder, out of the
        // AI's reach: `.claude` is protected), never in the project.
        let motion = self.project.as_ref().and_then(|p| crate::motion::Setup::new(p.as_deref(), |_| self.cwd.join(".claude").join("skills")));
        self.motion_tools = motion.as_ref().map(|m| m.tools.clone());
        let options =
            Options { agent: &self.agent, tools, strict: !shots, motion: motion.as_ref(), ..Options::chat(Some(&self.model), self.session.as_deref()) };
        self.spends = 0;
        let mut cmd = Command::new(&self.claude);
        if let Some(motion) = &motion {
            cmd.envs(motion.tools.env(std::env::var_os("PATH").as_deref()));
        }
        own_env(&mut cmd)
            .args(args(&self.cli, self.port, &options))
            .current_dir(&self.cwd)
            .env(TOKEN_VAR, &self.token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            // CREATE_NO_WINDOW: the GUI app has no console for Claude Code to borrow.
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn().map_err(|e| format!("could not start Claude Code ({}): {e}", self.claude.display()))?;
        let (Some(stdin), Some(stdout), Some(stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
            kill(&mut child);
            return Err("could not connect to Claude Code".into());
        };
        self.spawned += 1;
        let n = self.spawned;
        let (lines, errors) = (self.inputs.clone(), channel::<String>());
        std::thread::spawn(move || {
            let last = BufReader::new(stderr).lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()).last();
            let _ = errors.0.send(last.unwrap_or_default());
        });
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if let Ok(v) = serde_json::from_str::<Value>(&line)
                    && lines.send(Input::Line(n, v)).is_err()
                {
                    return;
                }
            }
            let why = errors.1.recv_timeout(std::time::Duration::from_secs(1)).ok().filter(|l| !l.is_empty());
            let _ = lines.send(Input::Exited(n, why));
        });
        self.child = Some((n, child, stdin));
        Ok(())
    }

    fn send(&mut self, message: &str, files: &[String]) {
        // FFmpeg installed (or gone) since the process started: start one that sees it.
        if self.motion_tools.is_some() && self.motion_tools != Some(crate::motion::Tools::find()) {
            self.respawn = true;
        }
        if self.respawn {
            self.respawn = false;
            self.stop_process();
        }
        if self.child.is_none()
            && let Err(e) = self.spawn()
        {
            self.emit(CodexEvent::Error(e));
            self.emit(CodexEvent::TurnFinished);
            return;
        }
        let Some((_, _, stdin)) = self.child.as_mut() else { return };
        let line = user_message(message, files).to_string();
        if writeln!(stdin, "{line}").and_then(|()| stdin.flush()).is_err() {
            self.stop_process();
            self.emit(CodexEvent::Error(STOPPED.into()));
            self.emit(CodexEvent::TurnFinished);
            return;
        }
        (self.busy, self.told_sign_in) = (true, false);
        self.emit(CodexEvent::TurnStarted);
    }

    fn finish(&mut self) {
        if std::mem::take(&mut self.busy) {
            self.emit(CodexEvent::TurnFinished);
        }
    }

    fn ui(&mut self, request: CodexRequest) {
        match request {
            CodexRequest::SignIn => self.sign_in(),
            CodexRequest::SignOut => {
                self.stop_process();
                self.finish();
                let (claude, events, ctx) = (self.claude.clone(), self.events.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let mut cmd = Command::new(&claude);
                    own_env(&mut cmd).args(["auth", "logout"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt as _;
                        cmd.creation_flags(0x0800_0000);
                    }
                    let _ = cmd.status();
                    let _ = events.send(CodexEvent::Account(signed_in(home().as_deref()).then(|| ACCOUNT.into())));
                    ctx.request_repaint();
                });
            }
            CodexRequest::Send { text, files } => self.send(&text, &files),
            CodexRequest::Stop => {
                self.stop_process();
                self.finish();
            }
            CodexRequest::NewChat => {
                self.stop_process();
                self.session = None;
                self.busy = false;
            }
            CodexRequest::SetModel(model) => {
                self.model = model;
                self.respawn = true;
            }
            // shortcut: no list of saved sessions (they live in Claude Code's own folders); add one if users ask.
            CodexRequest::ListThreads => self.emit(CodexEvent::Threads(Vec::new())),
            CodexRequest::Resume(id) => {
                self.stop_process();
                self.session = Some(id);
                self.busy = false;
                self.emit(CodexEvent::Resumed(Vec::new()));
            }
            CodexRequest::Project(path) => {
                // Another motion folder: the next message starts a process (same session) there.
                if self.project.as_ref() != Some(&path) {
                    self.respawn |= self.child.is_some();
                    self.project = Some(path);
                }
                self.emit(CodexEvent::Motion(crate::motion::Tools::find().notice()));
            }
            CodexRequest::InstallFfmpeg => crate::motion::install_ffmpeg(&self.events, &self.ctx),
        }
    }

    /// Opens the sign-in window, then reports the account once Claude Code wrote its sign-in.
    fn sign_in(&mut self) {
        if let Err(e) = open_sign_in(&self.claude) {
            self.emit(CodexEvent::Error(e));
            self.emit(CodexEvent::Account(None));
            return;
        }
        let (events, ctx) = (self.events.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let start = std::time::Instant::now();
            let home = home();
            while !signed_in(home.as_deref()) {
                if start.elapsed() > SIGN_IN_WAIT {
                    let _ = events.send(CodexEvent::Account(None));
                    ctx.request_repaint();
                    return;
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
            let _ = events.send(CodexEvent::Account(Some(ACCOUNT.into())));
            ctx.request_repaint();
        });
    }

    fn line(&mut self, v: &Value) {
        let line = read_line(v);
        if line.session.is_some() {
            self.session = line.session;
        }
        if self.agent == SHOTS_AGENT && over_one_spend(&mut self.spends, &line.tools) {
            // A second paid call was never confirmed on screen: end the process before it runs.
            self.stop_process();
            self.emit(CodexEvent::Error(SECOND_SPEND.into()));
            self.finish();
            return;
        }
        for event in line.events {
            if let CodexEvent::Error(e) = &event
                && e == SIGN_IN
            {
                if self.told_sign_in {
                    continue;
                }
                self.told_sign_in = true;
                // The panel shows its Sign in card again.
                self.emit(CodexEvent::Account(None));
            }
            self.emit(event);
        }
        if line.done {
            self.finish();
        }
    }
}

/// Start the Claude backend for a control server on `port` with `token`, working in `cwd`, its
/// requests tagged `agent` ([`CHAT_AGENT`] for the chat). The process itself starts with the first
/// message, and ends when the link is dropped.
pub fn start(claude: &Path, port: u16, token: &str, cwd: &Path, agent: &str, ctx: egui::Context) -> Result<CodexLink, String> {
    let cli = crate::codex::find_cli().ok_or("filmcraft-cli was not found next to the app")?;
    // Claude Code reads project skills from `.claude/skills` where it works
    crate::skills::install_fusemovie(&cwd.join(".claude").join("skills"));
    let (in_tx, in_rx) = channel::<Input>();
    let (ui_tx, ui_rx) = channel::<CodexRequest>();
    let (ev_tx, ev_rx) = channel::<CodexEvent>();
    let _ = ev_tx.send(CodexEvent::Account(signed_in(home().as_deref()).then(|| ACCOUNT.into())));
    let _ = ev_tx.send(CodexEvent::Models { models: models(), current: Some(DEFAULT_MODEL.into()) });
    if agent == CHAT_AGENT {
        let _ = ev_tx.send(CodexEvent::Motion(crate::motion::Tools::find().notice()));
    }
    let forward = in_tx.clone();
    std::thread::spawn(move || {
        while let Ok(request) = ui_rx.recv() {
            if forward.send(Input::Ui(request)).is_err() {
                return;
            }
        }
        let _ = forward.send(Input::Closed);
    });
    let mut driver = Driver {
        agent: agent.to_owned(),
        claude: claude.to_path_buf(),
        cli,
        port,
        token: token.to_owned(),
        cwd: cwd.to_path_buf(),
        // The chat makes motion graphics (in the app's folder until the panel names a saved project).
        project: (agent == CHAT_AGENT).then_some(None),
        motion_tools: None,
        child: None,
        spawned: 0,
        session: None,
        model: DEFAULT_MODEL.into(),
        respawn: false,
        busy: false,
        spends: 0,
        told_sign_in: false,
        inputs: in_tx,
        events: ev_tx,
        ctx,
    };
    std::thread::spawn(move || {
        for input in in_rx {
            match input {
                Input::Ui(request) => driver.ui(request),
                Input::Line(n, v) if driver.child.as_ref().is_some_and(|c| c.0 == n) => driver.line(&v),
                Input::Exited(n, why) if driver.child.as_ref().is_some_and(|c| c.0 == n) => {
                    driver.stop_process();
                    if driver.busy {
                        driver.emit(CodexEvent::Error(why.unwrap_or_else(|| STOPPED.into())));
                        driver.finish();
                    }
                }
                // A process already stopped.
                Input::Line(..) | Input::Exited(..) => {}
                Input::Closed => break,
            }
        }
        driver.stop_process();
    });
    Ok(CodexLink { tx: ui_tx, rx: ev_rx })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(fixture: &str) -> Vec<Line> {
        fixture.lines().filter(|l| !l.trim().is_empty()).map(|l| read_line(&serde_json::from_str(l).unwrap())).collect()
    }

    #[test]
    fn claude_runs_with_the_apps_folder_and_none_of_the_users_keys() {
        let mut cmd = Command::new("claude");
        own_env(&mut cmd);
        let envs: Vec<_> = cmd.get_envs().map(|(k, v)| (k.to_string_lossy().into_owned(), v.map(|v| v.to_owned()))).collect();
        for var in ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_BASE_URL"] {
            assert!(envs.iter().any(|(k, v)| k == var && v.is_none()), "{var} is removed");
        }
        if let Some(home) = home() {
            assert!(envs.iter().any(|(k, v)| k == "CLAUDE_CONFIG_DIR" && v.as_deref() == Some(home.as_os_str())));
            assert!(home.ends_with("claude-home"));
        }
    }

    #[test]
    fn signed_in_means_claude_codes_file_exists() {
        let dir = std::env::temp_dir().join(format!("fusemovie-claude-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        if cfg!(windows) {
            assert!(!signed_in(Some(&dir)));
            assert!(!signed_in(None));
        }
        std::fs::write(dir.join(".credentials.json"), "{}").unwrap();
        assert!(signed_in(Some(&dir)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_paid_higgsfield_call_is_refused() {
        let call = |name: &str| json!({"type": "assistant", "message": {"id": "m", "content": [{"type": "tool_use", "name": name}]}});
        let mut spent = 0;
        for read in ["mcp__higgsfield__get_balance", "mcp__higgsfield__list_models", "mcp__fusemovie__timeline_get"] {
            assert!(!over_one_spend(&mut spent, &read_line(&call(read)).tools), "{read} is free");
        }
        assert!(!over_one_spend(&mut spent, &read_line(&call("mcp__higgsfield__generate_video")).tools), "the confirmed shot");
        assert!(!over_one_spend(&mut spent, &read_line(&call("mcp__higgsfield__job_status")).tools), "polling it");
        assert!(over_one_spend(&mut spent, &read_line(&call("mcp__higgsfield__create_image")).tools), "a second paid call");
    }

    #[test]
    fn claude_args_run_the_bridge_strict_without_the_token() {
        let cli = r#"C:\Program Files\Fuse "Movie"\filmcraft-cli.exe"#;
        let args = args(Path::new(cli), 4567, &Options::chat(Some("haiku"), Some("abc")));
        assert_eq!(&args[..6], ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"]);
        let at = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
        let config: Value = serde_json::from_str(&at("--mcp-config")).unwrap();
        let server = &config["mcpServers"]["fusemovie"];
        assert_eq!(server["command"], cli);
        assert_eq!(server["args"], json!(["mcp", "--bridge", "127.0.0.1:4567", "--agent", "chat"]));
        assert_eq!(server["env"], json!({"FILMCRAFT_CONTROL_TOKEN": "${FILMCRAFT_CONTROL_TOKEN}"}), "Claude Code expands it from the environment");
        assert_eq!(config["mcpServers"].as_object().map(|o| o.len()), Some(1));
        assert!(args.iter().any(|a| a == "--strict-mcp-config"));
        assert_eq!(at("--allowedTools"), "mcp__fusemovie,Skill");
        assert_eq!(at("--tools"), "Read,Skill", "no shell, no edits");
        assert_eq!(at("--permission-mode"), "dontAsk");
        assert_eq!(at("--model"), "haiku");
        assert_eq!(at("--resume"), "abc");
        let prompt = at("--append-system-prompt");
        assert!(prompt.contains(APP_NAME) && prompt.contains("`fusemovie` MCP tools") && !prompt.contains("{app}"), "{prompt}");
        assert!(prompt.contains("`fusemovie` skill") && prompt.contains("team.start"), "{prompt}");
        // The credential only ever travels in the environment.
        let token = crate::codex::generate_token().unwrap();
        assert!(!args.iter().any(|a| a.contains(&token)));
        let defaults = super::args(Path::new("cli"), 1, &Options::chat(None, None));
        assert!(!defaults.iter().any(|a| a == "--model" || a == "--resume"));
    }

    #[test]
    fn claude_with_motion_graphics_gets_the_shell_and_files_only_for_hyperframes() {
        let motion = crate::motion::Setup {
            dir: PathBuf::from(r"C:\Films\Motion"),
            launcher: PathBuf::from(r"C:\App\claude\.claude\skills\hyperframes\scripts\plugin-cli.mjs"),
            saved: true,
            tools: crate::motion::Tools { node: Some("C:/app/node/node.exe".into()), ..Default::default() },
        };
        let o = Options { motion: Some(&motion), ..Options::chat(None, None) };
        let args = args(Path::new("cli"), 1, &o);
        let at = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
        let tools = at("--tools");
        for tool in ["Read", "Bash", "Edit", "Write", "Skill"] {
            assert!(tools.split(',').any(|t| t == tool), "{tool} in {tools}");
        }
        let allowed = at("--allowedTools");
        assert!(allowed.starts_with("mcp__fusemovie,"), "{allowed}");
        assert!(allowed.contains(r#"Bash(node "C:/App/claude/.claude/skills/hyperframes/scripts/plugin-cli.mjs" *)"#), "{allowed}");
        assert!(allowed.contains("Bash(npx hyperframes *)") && allowed.contains("Edit(//c/Films/Motion/**)"), "{allowed}");
        assert!(!allowed.split(',').any(|r| r == "Bash" || r == "Edit" || r == "Write"), "never the bare tools: {allowed}");
        assert_eq!(at("--add-dir"), r"C:\Films\Motion");
        assert_eq!(at("--permission-mode"), "dontAsk");
        let prompt = at("--append-system-prompt");
        assert!(prompt.contains("`fusemovie` MCP tools") && prompt.contains("`hyperframes` skill") && prompt.contains("Install FFmpeg"), "{prompt}");
    }

    #[test]
    fn claude_team_agents_add_servers_and_tools_and_may_drop_strict() {
        let higgsfield = [("higgsfield", json!({"type": "http", "url": "https://example.com/mcp"}))];
        let o = Options { agent: "tomadas", model: None, servers: &higgsfield, tools: &["mcp__higgsfield"], strict: false, resume: None, motion: None };
        let args = args(Path::new("cli"), 9, &o);
        assert!(!args.iter().any(|a| a == "--strict-mcp-config"));
        assert!(args.windows(2).any(|w| w == ["--allowedTools", "mcp__fusemovie,Skill,mcp__higgsfield"]));
        let config = args.iter().find(|a| a.starts_with("{\"mcpServers\"")).unwrap();
        let config: Value = serde_json::from_str(config).unwrap();
        assert_eq!(config["mcpServers"]["higgsfield"]["type"], "http");
        assert_eq!(config["mcpServers"]["fusemovie"]["args"][4], "tomadas");
        assert_eq!(SHOTS_AGENT, filmcraft_ui_egui::team::Role::Shots.id(), "the driver knows the Tomadas agent by its id");
    }

    #[test]
    fn claude_stream_of_a_turn_reads_as_chat_events() {
        let lines = read(include_str!("claude/fixtures/turn.jsonl"));
        let events: Vec<CodexEvent> = lines.iter().flat_map(|l| l.events.clone()).collect();
        assert_eq!(
            events,
            [
                CodexEvent::AssistantDone { item: "msg_01-0".into(), text: "Let me look at the sequence.".into() },
                CodexEvent::Activity("fusemovie › sequence_inspect".into()),
                CodexEvent::Activity("fusemovie › command_run".into()),
                CodexEvent::Error("no clip under the playhead".into()),
                CodexEvent::AssistantDone { item: "msg_03-0".into(), text: "The sequence is empty: add clips first.".into() },
            ]
        );
        assert_eq!(lines.iter().filter(|l| l.done).count(), 1);
        assert!(lines.last().is_some_and(|l| l.done && l.session.as_deref() == Some("00000000-0000-4000-8000-000000000001")));
    }

    #[test]
    fn claude_signed_out_says_how_to_sign_in() {
        let lines = read(include_str!("claude/fixtures/signed-out.jsonl"));
        let events: Vec<CodexEvent> = lines.iter().flat_map(|l| l.events.clone()).collect();
        // The tools that failed to connect, then the sign-in hint (the driver shows it once a turn).
        assert_eq!(events, [CodexEvent::Error(NO_TOOLS.into()), CodexEvent::Error(SIGN_IN.into()), CodexEvent::Error(SIGN_IN.into())]);
        assert!(lines.last().is_some_and(|l| l.done));
        // Other failures keep Claude Code's words.
        let billing = read_line(&json!({"type": "result", "is_error": true, "result": "Credit balance is too low"}));
        assert_eq!(billing.events, [CodexEvent::Error("Credit balance is too low".into())]);
        assert!(read_line(&json!({"type": "result", "is_error": false, "result": "ok"})).events.is_empty());
        assert_eq!(read_line(&json!({})), Line::default());
    }

    #[test]
    fn claude_files_go_as_reference_paths() {
        let m = user_message("like this", &["C:/a/look.png".into()]);
        assert_eq!(m["type"], "user");
        assert_eq!(m["message"]["content"][0]["text"], "like this\n\nReference file: C:/a/look.png");
    }
}
