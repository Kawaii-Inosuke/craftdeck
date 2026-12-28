//! The AI apps on this computer (Claude, Codex, Cursor, ...) and connecting them to SketchDeck.
//!
//! An AI app designs in the open window through the design-canvas MCP server
//! (`canvas-mcp/src/server.js`, run with Node). Installed copies carry the server, Node and Python
//! in an `ai` folder (packaging/ai-bridge.mjs makes it); a build from source uses the repo's.
//! Connecting adds the server to the AI app's own settings file. The other servers there stay as
//! they are, a `.bak` copy of the old file is kept, and a file that can't be read is left alone.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// The server's name in the AI apps' settings.
pub const SERVER: &str = "design-canvas";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiApp {
    ClaudeDesktop,
    ClaudeCode,
    Codex,
    Cursor,
    VsCode,
    Windsurf,
    Antigravity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    NotInstalled,
    NotConnected,
    Connected,
}

/// What an AI app runs to reach SketchDeck.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bridge {
    pub node: PathBuf,
    pub server: PathBuf,
}

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn home() -> Option<PathBuf> {
    var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

/// Where desktop apps keep their settings.
fn app_data() -> Option<PathBuf> {
    if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        Some(home()?.join("Library/Application Support"))
    } else {
        Some(home()?.join(".config"))
    }
}

/// The program `names` on the PATH or in one of the usual folders (an app started from the Mac's
/// Dock has a short PATH).
fn program(names: &[&str], folders: &[PathBuf]) -> Option<PathBuf> {
    let path: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    path.iter().chain(folders).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// The server script: `DESIGN_CANVAS_MCP`, else the installed app's `ai` folder, else
/// `canvas-mcp` in a folder above the app (a build from source).
fn server_js() -> Option<PathBuf> {
    if let Some(p) = var("DESIGN_CANVAS_MCP").filter(|p| p.is_file()) {
        return Some(p);
    }
    let exe = std::env::current_exe().ok()?;
    let script = Path::new("canvas-mcp").join("src").join("server.js");
    // Windows: beside the program. Mac: Contents/Resources, next to Contents/MacOS.
    let dir = exe.parent()?;
    let installed = [dir.join("ai"), dir.parent()?.join("Resources").join("ai")];
    installed.iter().map(|d| d.join(&script)).chain(dir.ancestors().map(|d| d.join(&script))).find(|p| p.is_file())
}

/// Node: the one that comes with the server (`ai/runtime-*`), else the computer's own.
fn node_for(server: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let ai = server.ancestors().nth(3)?;
    let mut bundled: Vec<PathBuf> = std::fs::read_dir(ai)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("runtime-"))
        .map(|e| e.path().join(name))
        .filter(|p| p.is_file())
        .collect();
    // An update leaves the runtime it replaces until nothing uses it: the newest one counts.
    bundled.sort_by_key(|p| p.parent().and_then(|d| d.metadata().ok()).and_then(|m| m.modified().ok()));
    bundled.pop().or_else(|| {
        program(&[name], &[r"C:\Program Files\nodejs", "/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from))
    })
}

/// The server and what runs it; `None` in a copy of the app without them.
pub fn bridge() -> Option<Bridge> {
    let server = server_js()?;
    Some(Bridge { node: node_for(&server)?, server })
}

impl AiApp {
    pub const ALL: [AiApp; 7] =
        [AiApp::ClaudeDesktop, AiApp::ClaudeCode, AiApp::Codex, AiApp::Cursor, AiApp::VsCode, AiApp::Windsurf, AiApp::Antigravity];

    pub fn label(self) -> &'static str {
        match self {
            AiApp::ClaudeDesktop => "Claude",
            AiApp::ClaudeCode => "Claude Code",
            AiApp::Codex => "Codex",
            AiApp::Cursor => "Cursor",
            AiApp::VsCode => "VS Code",
            AiApp::Windsurf => "Windsurf",
            AiApp::Antigravity => "Antigravity",
        }
    }

    /// The settings files that list its MCP servers; empty when the app isn't on this computer.
    fn files(self) -> Vec<PathBuf> {
        let (Some(home), Some(data)) = (home(), app_data()) else { return Vec::new() };
        let when = |sign: PathBuf, file: PathBuf| if sign.is_dir() { vec![file] } else { Vec::new() };
        match self {
            AiApp::ClaudeDesktop => {
                let mut dirs = vec![data.join("Claude")];
                // The Store edition reads its own copy of the folder first, when it has one.
                #[cfg(windows)]
                if let Some(packages) = var("LOCALAPPDATA").map(|l| l.join("Packages")) {
                    let own = std::fs::read_dir(packages).into_iter().flatten().flatten();
                    let own = own.filter(|e| e.file_name().to_string_lossy().starts_with("Claude_"));
                    dirs.extend(own.map(|e| e.path().join("LocalCache").join("Roaming").join("Claude")));
                }
                dirs.into_iter().filter(|d| d.is_dir()).map(|d| d.join("claude_desktop_config.json")).collect()
            }
            AiApp::ClaudeCode => claude_code().map(|_| home.join(".claude.json")).into_iter().collect(),
            AiApp::Codex => when(home.join(".codex"), home.join(".codex").join("config.toml")),
            AiApp::Cursor => when(data.join("Cursor"), home.join(".cursor").join("mcp.json")),
            AiApp::VsCode => when(data.join("Code").join("User"), data.join("Code").join("User").join("mcp.json")),
            AiApp::Windsurf => when(data.join("Windsurf"), home.join(".codeium").join("windsurf").join("mcp_config.json")),
            AiApp::Antigravity => {
                // Newer versions read `config`, older ones `antigravity`.
                let root = home.join(".gemini");
                let mut files = when(root.join("antigravity"), root.join("antigravity").join("mcp_config.json"));
                if !files.is_empty() || data.join("Antigravity").is_dir() {
                    files.push(root.join("config").join("mcp_config.json"));
                }
                files
            }
        }
    }

    /// The entry `file` has for the server: its program and script.
    fn entry(self, file: &Path) -> Option<Bridge> {
        let text = std::fs::read_to_string(file).ok()?;
        if self == AiApp::Codex {
            return codex_entry(&text);
        }
        let v = parse(&text)?;
        let e = &v[self.key()][SERVER];
        Some(Bridge { node: e["command"].as_str()?.into(), server: e["args"][0].as_str()?.into() })
    }

    /// What its settings call the list of servers.
    fn key(self) -> &'static str {
        if self == AiApp::VsCode { "servers" } else { "mcpServers" }
    }

    pub fn status(self) -> Status {
        let files = self.files();
        if files.is_empty() {
            return Status::NotInstalled;
        }
        // An entry left by a copy of the app that is gone doesn't count.
        let works = |b: Bridge| b.server.is_file() && (b.node.is_file() || b.node.components().count() == 1);
        if files.iter().all(|f| self.entry(f).is_some_and(works)) { Status::Connected } else { Status::NotConnected }
    }

    /// Add (or update) the server in the app's settings.
    pub fn connect(self, bridge: &Bridge) -> Result<(), String> {
        runs_from_its_place(&bridge.server)?;
        control_token()?;
        clear_quarantine(&bridge.server);
        if self == AiApp::ClaudeCode {
            return connect_claude_code(bridge);
        }
        let files = self.files();
        if files.is_empty() {
            return Err(format!("{} wasn't found on this computer", self.label()));
        }
        files.iter().try_for_each(|f| self.write(f, bridge))
    }

    fn write(self, file: &Path, bridge: &Bridge) -> Result<(), String> {
        let old = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{} can't be read: {e}", file.display())),
        };
        let new = if self == AiApp::Codex { with_codex_entry(&old, bridge) } else { self.with_json_entry(&old, bridge) }
            .map_err(|e| format!("{e}: {}", file.display()))?;
        if !old.is_empty() {
            let mut bak = file.as_os_str().to_owned();
            bak.push(".bak");
            std::fs::copy(file, PathBuf::from(bak)).map_err(|e| format!("{} can't be backed up: {e}", file.display()))?;
        } else if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{} can't be made: {e}", dir.display()))?;
        }
        std::fs::write(file, new).map_err(|e| format!("{} can't be written: {e}", file.display()))
    }

    /// `old` with the server in it. Settings that don't parse (comments, a typo) are refused, so
    /// nothing in them is lost.
    fn with_json_entry(self, old: &str, bridge: &Bridge) -> Result<String, String> {
        let mut v = if old.trim().is_empty() { json!({}) } else { parse(old).ok_or("these settings can't be read, so they were left as they are")? };
        let entry = self.json_entry(bridge);
        let root = v.as_object_mut().ok_or("these settings can't be read, so they were left as they are")?;
        let list = root.entry(self.key()).or_insert_with(|| json!({}));
        list.as_object_mut().ok_or("the list of servers can't be read, so it was left as it is")?.insert(SERVER.into(), entry);
        serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
    }

    fn json_entry(self, bridge: &Bridge) -> Value {
        let mut e = json!({"command": bridge.node.to_string_lossy(), "args": [bridge.server.to_string_lossy()]});
        if self == AiApp::VsCode {
            e["type"] = json!("stdio");
        }
        e
    }
}

/// For any other app: the entry most of them take, to paste in their MCP settings.
pub fn setup_text(bridge: &Bridge) -> String {
    let v = json!({"mcpServers": {SERVER: AiApp::Cursor.json_entry(bridge)}});
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// After an update that brought a newer Node: entries that run this copy's server with another
/// Node get the new one, so the old one can go.
pub fn refresh_entries(bridge: &Bridge) {
    for app in AiApp::ALL {
        let stale = |f: &PathBuf| app.entry(f).is_some_and(|b| b.server == bridge.server && b.node != bridge.node);
        if app.files().iter().any(stale)
            && let Err(e) = app.connect(bridge)
        {
            log::warn!("{}: {e}", app.label());
        }
    }
}

fn parse(text: &str) -> Option<Value> {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

// ---- Codex (config.toml) -------------------------------------------------------------------

/// Whether a line opens our table, or one inside it (`[mcp_servers.design-canvas.env]`).
fn codex_ours(line: &str) -> bool {
    let name = line.trim().trim_start_matches('[').replace(['"', '\'', ' '], "");
    let ours = format!("mcp_servers.{SERVER}");
    line.trim_start().starts_with('[') && name.strip_prefix(&ours).is_some_and(|rest| rest.starts_with([']', '.']))
}

/// The lines of our table (`true`) and the rest (`false`). Our table ends at the next table or at
/// a comment, which belongs to what follows.
fn codex_lines(text: &str) -> impl Iterator<Item = (bool, &str)> {
    let mut ours = false;
    text.lines().map(move |line| {
        if line.trim_start().starts_with('[') {
            ours = codex_ours(line);
        } else if line.trim_start().starts_with('#') {
            ours = false;
        }
        (ours, line)
    })
}

/// The first quoted text in `value`.
fn quoted(value: &str) -> Option<String> {
    let start = value.find(['"', '\''])?;
    let quote = value[start..].chars().next()?;
    let rest = &value[start + 1..];
    let text = &rest[..rest.find(quote)?];
    Some(if quote == '"' { text.replace("\\\\", "\\") } else { text.to_string() })
}

fn codex_entry(text: &str) -> Option<Bridge> {
    let find = |key: &str| {
        codex_lines(text).filter(|(ours, _)| *ours).find_map(|(_, l)| l.split_once('=').filter(|(k, _)| k.trim() == key).and_then(|(_, v)| quoted(v)))
    };
    Some(Bridge { node: find("command")?.into(), server: find("args")?.into() })
}

fn with_codex_entry(old: &str, bridge: &Bridge) -> Result<String, String> {
    if old.lines().any(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == "mcp_servers")) {
        return Err("the list of servers can't be read, so it was left as it is".into());
    }
    let text = |p: &Path| format!("\"{}\"", p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\""));
    let mut out: String = codex_lines(old).filter(|(ours, _)| !ours).flat_map(|(_, l)| [l, "\n"]).collect();
    let kept = out.trim_end().len();
    out.truncate(kept);
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    // Finding photos and drawing a whole carousel take longer than Codex's usual minute.
    out.push_str(&format!(
        "[mcp_servers.{SERVER}]\ncommand = {}\nargs = [{}]\nstartup_timeout_sec = 60\ntool_timeout_sec = 600\n",
        text(&bridge.node),
        text(&bridge.server)
    ));
    Ok(out)
}

// ---- Claude Code ---------------------------------------------------------------------------

fn claude_code() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    let mut folders: Vec<PathBuf> = home().map(|h| vec![h.join(".local").join("bin"), h.join(".claude").join("local")]).unwrap_or_default();
    folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    program(names, &folders)
}

/// Claude Code rewrites its settings file while it runs, so its own command adds the server.
fn connect_claude_code(bridge: &Bridge) -> Result<(), String> {
    let exe = claude_code().ok_or("Claude Code wasn't found on this computer")?;
    let run = |args: &[&std::ffi::OsStr]| {
        let mut c = std::process::Command::new(&exe);
        c.args(["mcp"]).args(args).stdin(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
        c.output().map_err(|e| format!("Claude Code didn't start: {e}"))
    };
    let s = std::ffi::OsStr::new;
    // An older entry goes first: `add` refuses a name it has.
    let _ = run(&[s("remove"), s("--scope"), s("user"), s(SERVER)])?;
    let out = run(&[s("add"), s("--scope"), s("user"), s(SERVER), s("--"), bridge.node.as_os_str(), bridge.server.as_os_str()])?;
    if out.status.success() { Ok(()) } else { Err(format!("Claude Code said: {}", String::from_utf8_lossy(&out.stderr).trim())) }
}

// ---- The open window -----------------------------------------------------------------------

/// Where the server and the app keep the port and token they talk over (canvas-mcp/src/app.js
/// writes the same file).
pub fn control_file() -> Option<PathBuf> {
    Some(home()?.join(".design-canvas").join("control.json"))
}

/// The port and token in [`control_file`], once an AI app has been connected.
pub fn control_settings() -> Option<(u16, String)> {
    let v = parse(&std::fs::read_to_string(control_file()?).ok()?)?;
    let token = v["token"].as_str().filter(|t| t.len() >= 32)?;
    Some((u16::try_from(v["port"].as_u64()?).ok()?, token.to_string()))
}

/// Make [`control_file`] if there is none, so the window that is open now can be reached at once.
fn control_token() -> Result<(), String> {
    if control_settings().is_some() {
        return Ok(());
    }
    let file = control_file().ok_or("your home folder wasn't found")?;
    let token = craft_control::server::new_token().ok_or("a private key couldn't be made")?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{} can't be made: {e}", dir.display()))?;
    }
    let text = serde_json::to_vec_pretty(&json!({"token": token, "port": 7979})).map_err(|e| e.to_string())?;
    lumen_agent::config::write_private(&file, &text).map_err(|e| format!("{} can't be written: {e}", file.display()))
}

/// A Mac app opened from the disk image or straight from Downloads runs from a place that goes away.
fn runs_from_its_place(server: &Path) -> Result<(), String> {
    let path = server.to_string_lossy();
    if cfg!(target_os = "macos") && (path.contains("/AppTranslocation/") || path.starts_with("/Volumes/")) {
        return Err("Move SketchDeck to your Applications folder, open it from there, then connect.".into());
    }
    Ok(())
}

/// macOS marks downloaded files and would stop the server's own programs one by one; the person
/// already allowed SketchDeck, which they are part of.
fn clear_quarantine(server: &Path) {
    if cfg!(target_os = "macos")
        && let Some(ai) = server.ancestors().nth(3).filter(|d| d.ends_with("Contents/Resources/ai"))
    {
        let _ = std::process::Command::new("xattr").args(["-dr", "com.apple.quarantine"]).arg(ai).output();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bridge() -> Bridge {
        Bridge { node: r"D:\My Apps\ai\runtime-1\node.exe".into(), server: r"D:\My Apps\ai\canvas-mcp\src\server.js".into() }
    }

    #[test]
    fn json_settings_keep_everything_else() {
        let old = "\u{feff}{\"theme\":\"dark\",\"mcpServers\":{\"other\":{\"command\":\"x\"}}}";
        let v = parse(&AiApp::ClaudeDesktop.with_json_entry(old, &bridge()).unwrap()).unwrap();
        assert_eq!((v["theme"].as_str(), v["mcpServers"]["other"]["command"].as_str()), (Some("dark"), Some("x")));
        assert_eq!(v["mcpServers"][SERVER]["args"][0].as_str(), Some(r"D:\My Apps\ai\canvas-mcp\src\server.js"));
        let v = parse(&AiApp::VsCode.with_json_entry("", &bridge()).unwrap()).unwrap();
        assert_eq!(v["servers"][SERVER]["type"].as_str(), Some("stdio"));
    }

    #[test]
    fn settings_that_cant_be_read_are_left_alone() {
        for old in ["{ // a comment\n }", "[]", "{\"mcpServers\": 3}", "{"] {
            assert!(AiApp::Cursor.with_json_entry(old, &bridge()).is_err(), "{old}");
        }
        assert!(with_codex_entry("mcp_servers = { a = 1 }", &bridge()).is_err());
    }

    #[test]
    fn codex_settings_get_one_entry_and_keep_the_rest() {
        let old = "model = \"m\"\n\n[mcp_servers.other]\ncommand = \"x\"\n\n[mcp_servers.\"design-canvas\"]\ncommand = 'old'\nargs = ['gone']\n[mcp_servers.design-canvas.env]\nA = \"1\"\n\n# mine\n[projects.'d:\\a']\ntrust = true\n";
        let once = with_codex_entry(old, &bridge()).unwrap();
        assert_eq!(codex_entry(&once), Some(bridge()));
        assert_eq!(once.matches("design-canvas").count(), 1, "{once}");
        for kept in ["model = \"m\"", "[mcp_servers.other]\ncommand = \"x\"", "# mine\n[projects.'d:\\a']\ntrust = true"] {
            assert!(once.contains(kept), "{kept}: {once}");
        }
        assert_eq!(with_codex_entry(&once, &bridge()).unwrap(), once, "connecting again changes nothing");
        assert_eq!(codex_entry("[mcp_servers.design-canvas-2]\ncommand = \"x\"\nargs = [\"y\"]"), None);
    }

    #[test]
    fn looking_never_changes_anything_or_panics() {
        for app in AiApp::ALL {
            let _ = app.status();
        }
    }
}
