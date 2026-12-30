//! The "Let AI agents work in your apps" switch, as the apps and CraftDeck's own connection read it.
//!
//! While it is on:
//! - `%LOCALAPPDATA%\CraftDeck\mcp\apps.json` names each installed app and the command that starts
//!   its agent helper (the format of the apps' `ai-agents` crate):
//!   FrameDeck `videokit-cli mcp`, MotionDeck `motionkit-cli mcp`, SketchDeck its bundled Node
//!   running `ai\canvas-mcp\src\server.js`. CraftDeck's connection (`craftdeck agent`, [`crate::hub`])
//!   reads the same list.
//! - `AI-MCP = true` in `%LOCALAPPDATA%\CraftDeck\flags.toml`, which the apps follow. Other flags
//!   and comments in the file are kept.
//!
//! Turning it off removes the list and sets `AI-MCP = false`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::apps::{APPS, AppInfo};
use crate::paths;

pub const APPS_FILE: &str = "apps.json";
/// The flag the apps check before taking agents.
pub const MCP_FLAG: &str = "AI-MCP";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub command: PathBuf,
    pub args: Vec<String>,
}

/// How an app's agent helper is started, from where its exe was found; `None` when the helper
/// isn't there (an app installed without it, or a developer build).
pub fn entry_for(app: &AppInfo, exe: &Path) -> Option<Entry> {
    let dir = exe.parent()?;
    let (command, args) = match app.agent_cli {
        Some(cli) => (dir.join(cli), vec!["mcp".to_string()]),
        None => {
            let (node, server) = sketch_addon(dir)?;
            (node, vec![server.to_string_lossy().into_owned()])
        }
    };
    command.is_file().then(|| Entry { id: app.id.into(), name: app.name.into(), command, args })
}

/// SketchDeck's Node add-on beside its exe: `ai\canvas-mcp\src\server.js` and the newest
/// `ai\runtime-*\node.exe` (an update keeps the runtime it replaces until nothing uses it).
pub fn sketch_addon(app_dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let script = Path::new("canvas-mcp").join("src").join("server.js");
    // Windows and Linux: beside the program. Mac: Contents/Resources, next to Contents/MacOS.
    let mut ais = vec![app_dir.join("ai")];
    if let Some(p) = app_dir.parent() {
        ais.push(p.join("Resources").join("ai"));
    }
    let ai = ais.into_iter().find(|a| a.join(&script).is_file())?;
    let node = if cfg!(windows) { "node.exe" } else { "node" };
    let mut runtimes: Vec<PathBuf> = std::fs::read_dir(&ai)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("runtime-"))
        .map(|e| e.path().join(node))
        .filter(|p| p.is_file())
        .collect();
    runtimes.sort_by_key(|p| p.parent().and_then(|d| d.metadata().ok()).and_then(|m| m.modified().ok()));
    Some((runtimes.pop()?, ai.join(script)))
}

/// The list's rows: each installed app whose helper is there.
pub fn entries(found: &[Option<PathBuf>; 3]) -> Vec<Entry> {
    APPS.iter().zip(found).filter_map(|(app, exe)| entry_for(app, exe.as_deref()?)).collect()
}

pub fn to_json(entries: &[Entry]) -> String {
    serde_json::to_string_pretty(&serde_json::json!({ "version": 1, "apps": entries })).unwrap_or_default()
}

/// The list in `dir`; `None` when there is none (the switch is off) or it can't be read.
pub fn load_in(dir: &Path) -> Option<Vec<Entry>> {
    #[derive(Deserialize)]
    struct File {
        version: u32,
        #[serde(default)]
        apps: Vec<Entry>,
    }
    let f: File = serde_json::from_slice(&std::fs::read(dir.join(APPS_FILE)).ok()?).ok()?;
    (f.version == 1).then_some(f.apps)
}

/// Replaces `path` with `bytes` in one step (a temporary file beside it, then a rename).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().ok_or_else(|| std::io::Error::other("no folder"))?;
    std::fs::create_dir_all(dir)?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Writes the list (on) or removes it (off).
pub fn apply_list_in(dir: &Path, on: bool, entries: &[Entry]) -> std::io::Result<()> {
    let path = dir.join(APPS_FILE);
    if on {
        return write_atomic(&path, to_json(entries).as_bytes());
    }
    match std::fs::remove_file(&path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

// ---- flags.toml ----------------------------------------------------------------------------

/// The key of a `key = value` line, without quotes.
fn line_key(line: &str) -> Option<String> {
    let t = line.trim_start();
    if t.starts_with('#') || t.starts_with('[') {
        return None;
    }
    let (k, _) = t.split_once('=')?;
    Some(k.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
}

/// Whether `line` opens a table, and whether it is `[flags]`.
fn table_header(line: &str) -> Option<bool> {
    let t = line.trim();
    if !t.starts_with('[') {
        return None;
    }
    let name = t.trim_start_matches('[').split(']').next().unwrap_or("").trim().trim_matches(|c| c == '"' || c == '\'');
    Some(!t.starts_with("[[") && name == "flags")
}

/// `old` flags file text with `flag = on`, everything else kept. Text that can't be read safely
/// (it doesn't parse, or names `flags` some other way) is refused, so nothing in it is lost.
pub fn with_flag(old: &str, flag: &str, on: bool) -> Result<String, String> {
    let old = old.trim_start_matches('\u{feff}');
    if !old.trim().is_empty() {
        let doc = toml::from_str::<toml::Table>(old).map_err(|_| "the flags file can't be read, so it was left as it is".to_string())?;
        if doc.get("flags").is_some_and(|f| !f.is_table()) {
            return Err("the flags file can't be read, so it was left as it is".into());
        }
    }
    let value = format!("{flag} = {on}");
    let mut out: Vec<String> = Vec::new();
    let (mut in_flags, mut seen_header, mut done) = (false, false, false);
    for line in old.lines() {
        if let Some(is_flags) = table_header(line) {
            if in_flags && !done {
                // The flag goes at the end of [flags], before blank lines that end it.
                let at = out.iter().rposition(|l| !l.trim().is_empty()).map_or(out.len(), |i| i + 1);
                out.insert(at, value.clone());
                done = true;
            }
            in_flags = is_flags;
            seen_header |= is_flags;
            out.push(line.to_string());
            continue;
        }
        if in_flags && line_key(line).as_deref() == Some(flag) {
            if !done {
                out.push(value.clone());
                done = true;
            }
            continue;
        }
        out.push(line.to_string());
    }
    if !done {
        if in_flags {
            let at = out.iter().rposition(|l| !l.trim().is_empty()).map_or(out.len(), |i| i + 1);
            out.insert(at, value);
        } else if seen_header {
            return Err("the flags file can't be read, so it was left as it is".into());
        } else {
            while out.last().is_some_and(|l| l.trim().is_empty()) {
                out.pop();
            }
            if !out.is_empty() {
                out.push(String::new());
            }
            out.push("[flags]".into());
            out.push(value);
        }
    }
    let text = out.join("\n") + "\n";
    // Check the result says what was meant before it is written.
    let doc = toml::from_str::<toml::Table>(&text).map_err(|_| "the flags file can't be read, so it was left as it is".to_string())?;
    if doc.get("flags").and_then(|f| f.get(flag)).and_then(toml::Value::as_bool) != Some(on) {
        return Err("the flags file can't be read, so it was left as it is".into());
    }
    Ok(text)
}

/// Sets `flag` in the flags file at `path` (made if missing).
pub fn set_flag_in(path: &Path, flag: &str, on: bool) -> Result<(), String> {
    let old = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let new = with_flag(&old, flag, on)?;
    if new == old {
        return Ok(());
    }
    write_atomic(path, new.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

/// Turns the switch on or off for the apps: the list and the flag.
pub fn apply(on: bool, found: &[Option<PathBuf>; 3]) -> Result<(), String> {
    let dir = paths::mcp_dir().ok_or("no settings folder")?;
    let flags = paths::flags_file().ok_or("no settings folder")?;
    apply_list_in(&dir, on, &entries(found)).map_err(|e| e.to_string())?;
    set_flag_in(&flags, MCP_FLAG, on)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("craftdeck-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn touch(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"").unwrap();
    }

    #[test]
    fn the_list_names_each_installed_app_with_its_helper_and_off_removes_it() {
        let base = temp("agents-list");
        let sketch = base.join("SketchDeck");
        let motion = base.join("MotionDeck");
        let node = if cfg!(windows) { "node.exe" } else { "node" };
        touch(&sketch.join(APPS[0].exe));
        touch(&sketch.join("ai").join("runtime-7").join(node));
        touch(&sketch.join("ai").join("canvas-mcp").join("src").join("server.js"));
        touch(&motion.join(APPS[2].exe));
        touch(&motion.join(APPS[2].agent_cli.unwrap()));
        let found = [Some(sketch.join(APPS[0].exe)), None, Some(motion.join(APPS[2].exe))];
        let e = entries(&found);
        assert_eq!(e.len(), 2, "FrameDeck isn't installed");
        assert_eq!(e[0].id, "sketchdeck");
        assert_eq!(e[0].command, sketch.join("ai").join("runtime-7").join(node));
        assert_eq!(e[0].args, [sketch.join("ai").join("canvas-mcp").join("src").join("server.js").to_string_lossy().into_owned()]);
        assert_eq!((e[1].id.as_str(), e[1].args.as_slice()), ("motionkit", ["mcp".to_string()].as_slice()));
        assert!(e.iter().all(|e| e.command.is_absolute()));

        // A helper that isn't there leaves its app out.
        std::fs::remove_file(motion.join(APPS[2].agent_cli.unwrap())).unwrap();
        assert_eq!(entries(&found).len(), 1);

        let dir = base.join("mcp");
        apply_list_in(&dir, true, &e).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join(APPS_FILE)).unwrap()).unwrap();
        assert_eq!(v["version"], 1);
        assert_eq!(v["apps"][1]["id"], "motionkit");
        assert_eq!(load_in(&dir), Some(e.clone()));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temporary file is left");
        apply_list_in(&dir, false, &e).unwrap();
        assert!(!dir.join(APPS_FILE).exists());
        assert_eq!(load_in(&dir), None);
        apply_list_in(&dir, false, &e).unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_flag_is_set_and_everything_else_kept() {
        assert_eq!(with_flag("", MCP_FLAG, true).unwrap(), "[flags]\nAI-MCP = true\n");
        let old = "# my flags\n[flags]\nAI-MODELS = true # models\n\"AI-MCP\" = false\n\n[other]\nx = 1\n";
        let new = with_flag(old, MCP_FLAG, true).unwrap();
        assert_eq!(new, "# my flags\n[flags]\nAI-MODELS = true # models\nAI-MCP = true\n\n[other]\nx = 1\n");
        assert_eq!(with_flag(&new, MCP_FLAG, true).unwrap(), new, "setting it again changes nothing");
        let off = with_flag(&new, MCP_FLAG, false).unwrap();
        assert!(off.contains("AI-MCP = false") && off.contains("AI-MODELS = true # models") && off.contains("[other]\nx = 1"));
        // [flags] without the flag yet, followed by another table.
        assert_eq!(with_flag("[flags]\nAI-MODELS = true\n\n[x]\ny = 2\n", MCP_FLAG, true).unwrap(), "[flags]\nAI-MODELS = true\nAI-MCP = true\n\n[x]\ny = 2\n");
        // No [flags] table yet.
        assert_eq!(with_flag("[x]\ny = 2\n", MCP_FLAG, false).unwrap(), "[x]\ny = 2\n\n[flags]\nAI-MCP = false\n");
    }

    #[test]
    fn a_flags_file_that_cant_be_read_is_left_alone() {
        for old in ["[flags", "flags = { AI-MCP = false }", "flags = 3", "flags.AI-MCP = false"] {
            assert!(with_flag(old, MCP_FLAG, true).is_err(), "{old}");
        }
        let dir = temp("agents-flags");
        let f = dir.join("flags.toml");
        set_flag_in(&f, MCP_FLAG, true).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "[flags]\nAI-MCP = true\n");
        std::fs::write(&f, "flags = 3").unwrap();
        assert!(set_flag_in(&f, MCP_FLAG, false).is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "flags = 3");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
