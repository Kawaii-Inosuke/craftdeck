//! The AI apps on this computer (Claude, Claude Code, Codex, Cursor, ...) and adding CraftDeck's
//! one connection to them.
//!
//! Ported from SketchDeck's `crates/ui-egui/src/ai_apps.rs`. Connecting adds a `CraftDeck` entry
//! (`craftdeck.exe agent`) to the AI app's own settings file and takes out the old SketchDeck
//! entry `design-canvas`, which CraftDeck's connection replaces. Every other entry stays as it is,
//! a `.bak` copy of the old file is kept, the new file replaces the old in one step, and a file
//! that can't be read is left alone. Claude Code rewrites its file while it runs, so its own
//! command (`claude mcp add --scope user`) makes the change there.
//!
//! All folders come from [`crate::paths`], so the testing sandbox covers this too; there Claude
//! Code's command is written to a log instead of run.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::paths;

/// The connection's name in the AI apps' settings.
pub const NAME: &str = "CraftDeck";
/// SketchDeck's own entry, retired: CraftDeck's connection reaches SketchDeck too.
pub const OLD_NAME: &str = "design-canvas";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

/// What an AI app runs to reach the apps: `craftdeck.exe agent`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub command: PathBuf,
    pub args: Vec<String>,
}

impl Server {
    /// CraftDeck's connection, run from `exe`.
    pub fn craftdeck(exe: &Path) -> Self {
        Server { command: exe.to_path_buf(), args: vec!["agent".into()] }
    }
}

/// The program `names` in the program folders ([`paths::program_folders`]) plus `extra`.
fn program(names: &[&str], extra: Vec<PathBuf>) -> Option<PathBuf> {
    paths::program_folders(extra).iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

impl AiApp {
    pub const ALL: [AiApp; 7] =
        [AiApp::ClaudeDesktop, AiApp::ClaudeCode, AiApp::Codex, AiApp::Cursor, AiApp::VsCode, AiApp::Windsurf, AiApp::Antigravity];

    /// Connected by CraftDeck without asking, on its first run and when the switch is turned on.
    pub const DEFAULTS: [AiApp; 2] = [AiApp::ClaudeDesktop, AiApp::ClaudeCode];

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

    /// The settings files that list its connections; empty when the app isn't on this computer.
    fn files(self) -> Vec<PathBuf> {
        let (Some(home), Some(data)) = (paths::home(), paths::app_data()) else { return Vec::new() };
        let when = |sign: PathBuf, file: PathBuf| if sign.is_dir() { vec![file] } else { Vec::new() };
        match self {
            AiApp::ClaudeDesktop => {
                let mut dirs = vec![data.join("Claude")];
                // The Store edition reads its own copy of the folder first, when it has one.
                #[cfg(windows)]
                if let Some(packages) = paths::local_app_data().map(|l| l.join("Packages")) {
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

    pub fn installed(self) -> bool {
        !self.files().is_empty()
    }

    /// What its settings call the list of connections.
    fn key(self) -> &'static str {
        if self == AiApp::VsCode { "servers" } else { "mcpServers" }
    }

    /// The entry called `name` in `file`.
    fn entry(self, file: &Path, name: &str) -> Option<Server> {
        let text = std::fs::read_to_string(file).ok()?;
        if self == AiApp::Codex {
            return codex_entry(&text, name);
        }
        let v = parse(&text)?;
        let e = &v[self.key()][name];
        let args = e["args"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        Some(Server { command: e["command"].as_str()?.into(), args })
    }

    /// Connected when every settings file has a CraftDeck entry whose program is there (an entry
    /// left by a copy of CraftDeck that is gone doesn't count).
    pub fn status(self) -> Status {
        let files = self.files();
        if files.is_empty() {
            return Status::NotInstalled;
        }
        let works = |s: Server| s.command.is_file();
        if files.iter().all(|f| self.entry(f, NAME).is_some_and(works)) { Status::Connected } else { Status::NotConnected }
    }

    /// Whether an entry runs another copy of CraftDeck than `server` (CraftDeck moved or was
    /// updated to another folder): connecting again points it here.
    pub fn stale(self, server: &Server) -> bool {
        self.files().iter().any(|f| self.entry(f, NAME).is_some_and(|e| e != *server))
    }

    /// Adds (or updates) CraftDeck in the app's settings and takes out the old SketchDeck entry.
    pub fn connect(self, server: &Server) -> Result<(), String> {
        if self == AiApp::ClaudeCode {
            return connect_claude_code(Some(server));
        }
        let files = self.files();
        if files.is_empty() {
            return Err(format!("{} wasn't found on this computer", self.label()));
        }
        files.iter().try_for_each(|f| self.edit_file(f, Some(server), &[OLD_NAME]))
    }

    /// Takes CraftDeck out of the app's settings. Everything else stays.
    pub fn disconnect(self) -> Result<(), String> {
        if self == AiApp::ClaudeCode {
            return if self.files().iter().any(|f| self.entry(f, NAME).is_some()) { connect_claude_code(None) } else { Ok(()) };
        }
        self.files().iter().filter(|f| self.entry(f, NAME).is_some()).try_for_each(|f| self.edit_file(f, None, &[]))
    }

    /// `file` with CraftDeck added (`Some`) or taken out (`None`), and the `remove` entries gone.
    fn edit_file(self, file: &Path, server: Option<&Server>, remove: &[&str]) -> Result<(), String> {
        let old = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{} can't be read: {e}", file.display())),
        };
        let mut gone: Vec<&str> = remove.to_vec();
        if server.is_none() {
            gone.push(NAME);
        }
        let add = server.map(|s| (NAME, s));
        let new = if self == AiApp::Codex { codex_edit(&old, &gone, add) } else { self.json_edit(&old, &gone, add) }
            .map_err(|e| format!("{e}: {}", file.display()))?;
        if new == old {
            return Ok(());
        }
        if !old.is_empty() {
            let mut bak = file.as_os_str().to_owned();
            bak.push(".bak");
            std::fs::copy(file, PathBuf::from(bak)).map_err(|e| format!("{} can't be backed up: {e}", file.display()))?;
        }
        crate::agents::write_atomic(file, new.as_bytes()).map_err(|e| format!("{} can't be written: {e}", file.display()))
    }

    /// `old` with `add` in it and `remove` taken out. Settings that don't parse (comments, a
    /// typo) are refused, so nothing in them is lost.
    fn json_edit(self, old: &str, remove: &[&str], add: Option<(&str, &Server)>) -> Result<String, String> {
        const UNREADABLE: &str = "these settings can't be read, so they were left as they are";
        let mut v = if old.trim().is_empty() { json!({}) } else { parse(old).ok_or(UNREADABLE)? };
        let root = v.as_object_mut().ok_or(UNREADABLE)?;
        if add.is_none() && !root.contains_key(self.key()) {
            return Ok(old.to_string());
        }
        let list = root.entry(self.key()).or_insert_with(|| json!({}));
        let list = list.as_object_mut().ok_or("the list of connections can't be read, so it was left as it is")?;
        for name in remove {
            list.shift_remove(*name);
        }
        if let Some((name, server)) = add {
            list.insert(name.into(), self.json_entry(server));
        }
        serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
    }

    fn json_entry(self, server: &Server) -> Value {
        let mut e = json!({"command": server.command.to_string_lossy(), "args": server.args});
        if self == AiApp::VsCode {
            e["type"] = json!("stdio");
        }
        e
    }
}

fn parse(text: &str) -> Option<Value> {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

// ---- Codex (config.toml) -------------------------------------------------------------------

/// Whether a line opens the table of `name`, or one inside it (`[mcp_servers.CraftDeck.env]`).
fn codex_is(line: &str, name: &str) -> bool {
    let table = line.trim().trim_start_matches('[').replace(['"', '\'', ' '], "");
    let want = format!("mcp_servers.{name}");
    line.trim_start().starts_with('[') && table.strip_prefix(&want).is_some_and(|rest| rest.starts_with([']', '.']))
}

/// Each line, with the entry name whose table it is in (`None` outside those). A table ends at
/// the next table or at a comment, which belongs to what follows.
fn codex_lines<'a>(text: &'a str, names: &'a [&'a str]) -> impl Iterator<Item = (Option<&'a str>, &'a str)> {
    let mut ours: Option<&str> = None;
    text.lines().map(move |line| {
        if line.trim_start().starts_with('[') {
            ours = names.iter().copied().find(|n| codex_is(line, n));
        } else if line.trim_start().starts_with('#') {
            ours = None;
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

/// The quoted texts in a TOML array value (`["agent", "x"]`).
fn quoted_all(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = value;
    while let Some(q) = quoted(rest) {
        let start = rest.find(['"', '\'']).unwrap_or(0);
        let raw_len = if rest[start..].starts_with('"') { q.replace('\\', "\\\\").len() } else { q.len() };
        out.push(q);
        rest = rest.get(start + raw_len + 2..).unwrap_or("");
    }
    out
}

fn codex_entry(text: &str, name: &str) -> Option<Server> {
    let names = [name];
    let find = |key: &str| {
        codex_lines(text, &names)
            .filter(|(ours, _)| ours.is_some())
            .find_map(|(_, l)| l.split_once('=').filter(|(k, _)| k.trim() == key).map(|(_, v)| v.to_string()))
    };
    let command = quoted(&find("command")?)?;
    Some(Server { command: command.into(), args: find("args").map(|a| quoted_all(&a)).unwrap_or_default() })
}

/// `old` without the tables of `remove` and of `add`'s name, then `add` at the end.
fn codex_edit(old: &str, remove: &[&str], add: Option<(&str, &Server)>) -> Result<String, String> {
    if old.lines().any(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == "mcp_servers")) {
        return Err("the list of connections can't be read, so it was left as it is".into());
    }
    let mut names: Vec<&str> = remove.to_vec();
    if let Some((n, _)) = add {
        names.push(n);
    }
    if !codex_lines(old, &names).any(|(ours, _)| ours.is_some()) && add.is_none() {
        return Ok(old.to_string());
    }
    let text = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let mut out: String = codex_lines(old, &names).filter(|(ours, _)| ours.is_none()).flat_map(|(_, l)| [l, "\n"]).collect();
    let kept = out.trim_end().len();
    out.truncate(kept);
    if let Some((name, server)) = add {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        let args: Vec<String> = server.args.iter().map(|a| text(a)).collect();
        // Exporting a video or drawing a whole carousel takes longer than Codex's usual minute.
        out.push_str(&format!(
            "[mcp_servers.{name}]\ncommand = {}\nargs = [{}]\nstartup_timeout_sec = 60\ntool_timeout_sec = 600\n",
            text(&server.command.to_string_lossy()),
            args.join(", ")
        ));
    } else if !out.is_empty() {
        out.push('\n');
    }
    Ok(out)
}

// ---- Claude Code ---------------------------------------------------------------------------

fn claude_code() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    let mut folders: Vec<PathBuf> = paths::home().map(|h| vec![h.join(".local").join("bin"), h.join(".claude").join("local")]).unwrap_or_default();
    if cfg!(windows) {
        folders.extend(paths::app_data().map(|d| d.join("npm")));
    } else if paths::sandbox().is_none() {
        folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    program(names, folders)
}

/// The `claude mcp` commands that add (`Some`) or remove (`None`) CraftDeck, and take out the old
/// SketchDeck entry when adding.
fn claude_code_commands(server: Option<&Server>) -> Vec<Vec<std::ffi::OsString>> {
    let s = |t: &str| std::ffi::OsString::from(t);
    let remove = |name: &str| vec![s("remove"), s("--scope"), s("user"), s(name)];
    match server {
        None => vec![remove(NAME)],
        Some(server) => {
            // An older entry goes first: `add` refuses a name it has.
            let mut add = vec![s("add"), s("--scope"), s("user"), s(NAME), s("--"), server.command.clone().into_os_string()];
            add.extend(server.args.iter().map(|a| s(a)));
            vec![remove(OLD_NAME), remove(NAME), add]
        }
    }
}

fn connect_claude_code(server: Option<&Server>) -> Result<(), String> {
    let exe = claude_code().ok_or("Claude Code wasn't found on this computer")?;
    let commands = claude_code_commands(server);
    if let Some(root) = paths::sandbox() {
        return sandbox_claude_code(&root, &exe, &commands, server);
    }
    let last = commands.len() - 1;
    for (i, args) in commands.iter().enumerate() {
        let mut c = std::process::Command::new(&exe);
        c.arg("mcp").args(args).stdin(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // No console window.
            c.creation_flags(0x0800_0000);
        }
        let out = c.output().map_err(|e| format!("Claude Code didn't start: {e}"))?;
        // Removing what isn't there fails, and that's fine; the last command must work.
        if i == last && !out.status.success() {
            return Err(format!("Claude Code said: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
    }
    Ok(())
}

/// In the testing sandbox: writes what would run to `claude-code-commands.log` and makes the same
/// change in the sandbox's `.claude.json`, so the screen shows it.
fn sandbox_claude_code(root: &Path, exe: &Path, commands: &[Vec<std::ffi::OsString>], server: Option<&Server>) -> Result<(), String> {
    use std::io::Write;
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(root.join("claude-code-commands.log")).map_err(|e| e.to_string())?;
    for args in commands {
        let line: Vec<String> = args.iter().map(|a| format!("{:?}", a.to_string_lossy())).collect();
        writeln!(log, "{:?} mcp {}", exe.to_string_lossy(), line.join(" ")).map_err(|e| e.to_string())?;
    }
    let file = paths::home().ok_or("no home folder")?.join(".claude.json");
    AiApp::ClaudeCode.edit_file(&file, server, if server.is_some() { &[OLD_NAME] } else { &[] })
}

// ---- All of them ---------------------------------------------------------------------------

/// The AI apps on this computer, with their status.
pub fn scan() -> Vec<(AiApp, Status)> {
    AiApp::ALL.iter().map(|a| (*a, a.status())).filter(|(_, s)| *s != Status::NotInstalled).collect()
}

/// Connects Claude and Claude Code when they are installed. The ones that failed, with why.
pub fn connect_defaults(server: &Server) -> Vec<(AiApp, String)> {
    AiApp::DEFAULTS.iter().filter(|a| a.installed()).filter_map(|a| a.connect(server).err().map(|e| (*a, e))).collect()
}

/// Points entries that run another copy of CraftDeck at this one.
pub fn refresh(server: &Server) -> Vec<(AiApp, String)> {
    AiApp::ALL.iter().filter(|a| a.stale(server)).filter_map(|a| a.connect(server).err().map(|e| (*a, e))).collect()
}

/// Takes CraftDeck out of every AI app. The ones that failed, with why.
pub fn disconnect_all() -> Vec<(AiApp, String)> {
    AiApp::ALL.iter().filter_map(|a| a.disconnect().err().map(|e| (*a, e))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::tests::Sandbox;

    fn server() -> Server {
        Server::craftdeck(Path::new(r"D:\My Apps\CraftDeck\craftdeck.exe"))
    }

    fn old_entry() -> Value {
        json!({"command": r"D:\SketchDeck\ai\runtime-1\node.exe", "args": [r"D:\SketchDeck\ai\canvas-mcp\src\server.js"]})
    }

    #[test]
    fn json_settings_keep_everything_else_and_lose_the_old_sketchdeck_entry() {
        let old = json!({"theme": "dark", "mcpServers": {"other": {"command": "x"}, OLD_NAME: old_entry()}}).to_string();
        let old = format!("\u{feff}{old}");
        let new = AiApp::ClaudeDesktop.json_edit(&old, &[OLD_NAME], Some((NAME, &server()))).unwrap();
        let v = parse(&new).unwrap();
        assert_eq!((v["theme"].as_str(), v["mcpServers"]["other"]["command"].as_str()), (Some("dark"), Some("x")));
        assert_eq!(v["mcpServers"][NAME]["command"].as_str(), Some(r"D:\My Apps\CraftDeck\craftdeck.exe"));
        assert_eq!(v["mcpServers"][NAME]["args"], json!(["agent"]));
        assert!(v["mcpServers"].get(OLD_NAME).is_none());
        let at = |k: &str| new.find(k).unwrap();
        assert!(at("\"theme\"") < at("\"mcpServers\"") && at("\"other\"") < at("\"CraftDeck\""), "the person's order is kept: {new}");
        // Disconnecting takes out only CraftDeck.
        let off = parse(&AiApp::ClaudeDesktop.json_edit(&new, &[NAME], None).unwrap()).unwrap();
        assert_eq!(off["mcpServers"], json!({"other": {"command": "x"}}));
        assert_eq!(off["theme"], "dark");
        let v = parse(&AiApp::VsCode.json_edit("", &[], Some((NAME, &server()))).unwrap()).unwrap();
        assert_eq!(v["servers"][NAME]["type"].as_str(), Some("stdio"));
        assert_eq!(AiApp::Cursor.json_edit("{\"a\":1}", &[NAME], None).unwrap(), "{\"a\":1}", "nothing to take out");
    }

    #[test]
    fn settings_that_cant_be_read_are_left_alone() {
        for old in ["{ // a comment\n }", "[]", "{\"mcpServers\": 3}", "{"] {
            assert!(AiApp::Cursor.json_edit(old, &[], Some((NAME, &server()))).is_err(), "{old}");
        }
        assert!(codex_edit("mcp_servers = { a = 1 }", &[], Some((NAME, &server()))).is_err());
    }

    #[test]
    fn codex_settings_get_one_entry_keep_the_rest_and_lose_the_old_one() {
        let old = "model = \"m\"\n\n[mcp_servers.other]\ncommand = \"x\"\n\n[mcp_servers.\"design-canvas\"]\ncommand = 'old'\nargs = ['gone']\n[mcp_servers.design-canvas.env]\nA = \"1\"\n\n# mine\n[projects.'d:\\a']\ntrust = true\n";
        let once = codex_edit(old, &[OLD_NAME], Some((NAME, &server()))).unwrap();
        assert_eq!(codex_entry(&once, NAME), Some(server()));
        assert_eq!(once.matches("CraftDeck").count(), 2, "the table name and the exe: {once}");
        assert!(!once.contains("design-canvas"), "{once}");
        for kept in ["model = \"m\"", "[mcp_servers.other]\ncommand = \"x\"", "# mine\n[projects.'d:\\a']\ntrust = true"] {
            assert!(once.contains(kept), "{kept}: {once}");
        }
        assert_eq!(codex_edit(&once, &[OLD_NAME], Some((NAME, &server()))).unwrap(), once, "connecting again changes nothing");
        let off = codex_edit(&once, &[NAME], None).unwrap();
        assert!(!off.contains("CraftDeck") && off.contains("[mcp_servers.other]") && off.contains("trust = true"), "{off}");
        assert_eq!(codex_entry("[mcp_servers.CraftDeck-2]\ncommand = \"x\"\nargs = [\"y\"]", NAME), None);
        assert_eq!(codex_edit("model = 1\n", &[NAME], None).unwrap(), "model = 1\n");
    }

    #[test]
    fn claude_code_commands_add_after_taking_out_the_old_entries() {
        let to_s = |c: Vec<Vec<std::ffi::OsString>>| -> Vec<String> {
            c.iter().map(|a| a.iter().map(|x| x.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ")).collect()
        };
        assert_eq!(
            to_s(claude_code_commands(Some(&server()))),
            [
                "remove --scope user design-canvas".to_string(),
                "remove --scope user CraftDeck".into(),
                r"add --scope user CraftDeck -- D:\My Apps\CraftDeck\craftdeck.exe agent".into()
            ]
        );
        assert_eq!(to_s(claude_code_commands(None)), ["remove --scope user CraftDeck".to_string()]);
    }

    /// Every AI app, end to end in the sandbox: found, connected, others kept, disconnected.
    #[test]
    fn each_ai_app_connects_and_disconnects_in_the_sandbox() {
        let sb = Sandbox::new("assistants");
        let home = paths::home().unwrap();
        let data = paths::app_data().unwrap();
        assert!(scan().is_empty(), "nothing is installed in an empty sandbox");
        for d in [data.join("Claude"), home.join(".codex"), data.join("Cursor"), data.join("Code").join("User"), data.join("Windsurf"), data.join("Antigravity")] {
            std::fs::create_dir_all(d).unwrap();
        }
        let claude = home.join(".local").join("bin").join(if cfg!(windows) { "claude.exe" } else { "claude" });
        std::fs::create_dir_all(claude.parent().unwrap()).unwrap();
        std::fs::write(&claude, b"").unwrap();
        let exe = sb.root.join("CraftDeck").join("craftdeck.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"").unwrap();
        let server = Server::craftdeck(&exe);

        // Settings with someone else's entry and the old SketchDeck one.
        let desktop = data.join("Claude").join("claude_desktop_config.json");
        std::fs::write(&desktop, json!({"mcpServers": {"other": {"command": "x"}, OLD_NAME: old_entry()}}).to_string()).unwrap();
        let codex = home.join(".codex").join("config.toml");
        std::fs::write(&codex, "[mcp_servers.other]\ncommand = \"x\"\n").unwrap();

        let found = scan();
        assert_eq!(found.len(), 7, "{found:?}");
        assert!(found.iter().all(|(_, s)| *s == Status::NotConnected));

        assert!(connect_defaults(&server).is_empty());
        assert_eq!(AiApp::ClaudeDesktop.status(), Status::Connected);
        assert_eq!(AiApp::ClaudeCode.status(), Status::Connected);
        assert_eq!(AiApp::Cursor.status(), Status::NotConnected, "only Claude is connected without asking");
        let v = parse(&std::fs::read_to_string(&desktop).unwrap()).unwrap();
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert!(v["mcpServers"].get(OLD_NAME).is_none());
        assert!(desktop.with_extension("json.bak").is_file(), "the old file is kept as .bak");
        let log = std::fs::read_to_string(sb.root.join("claude-code-commands.log")).unwrap();
        assert!(log.contains("\"add\" \"--scope\" \"user\" \"CraftDeck\""), "{log}");

        for app in AiApp::ALL {
            app.connect(&server).unwrap();
            assert_eq!(app.status(), Status::Connected, "{app:?}");
            assert!(!app.stale(&server));
        }
        assert!(std::fs::read_to_string(&codex).unwrap().contains("[mcp_servers.other]"));
        let moved = Server::craftdeck(&sb.root.join("elsewhere.exe"));
        assert!(AiApp::Cursor.stale(&moved));

        assert!(disconnect_all().is_empty());
        for app in AiApp::ALL {
            assert_eq!(app.status(), Status::NotConnected, "{app:?}");
        }
        let v = parse(&std::fs::read_to_string(&desktop).unwrap()).unwrap();
        assert_eq!(v["mcpServers"], json!({"other": {"command": "x"}}));
        assert!(std::fs::read_to_string(&codex).unwrap().contains("[mcp_servers.other]\ncommand = \"x\""));
        // Nothing outside the sandbox was looked for or written.
        assert!(AiApp::ALL.iter().flat_map(|a| a.files()).all(|f| f.starts_with(&sb.root)));
    }
}
