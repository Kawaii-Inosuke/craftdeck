//! CraftDeck's switch for agents, as SketchDeck reads it. CraftDeck (the hub that connects AI apps
//! to the design apps) keeps its choices in one hidden folder, `CraftDeck`, in the per-user local
//! configuration folder:
//!
//! | Platform | Folder |
//! |---|---|
//! | Windows | `%LOCALAPPDATA%\CraftDeck` |
//! | macOS | `~/Library/Application Support/CraftDeck` |
//! | Linux | `$XDG_CONFIG_HOME/CraftDeck` (default `~/.config/CraftDeck`) |
//!
//! - `flags.toml`: the suite's feature flags; with `AI-MCP` on, CraftDeck's switch decides
//!   whether agents may use SketchDeck. `CRAFTDECK_FLAGS_FILE` names another file and
//!   `CRAFTDECK_FLAGS` overrides it for one run (`CRAFTDECK_FLAGS=AI-MCP`).
//! - `mcp/apps.json`: the apps CraftDeck lets agents use (SketchDeck's id is `sketchdeck`);
//!   `CRAFTDECK_MCP_DIR` names another folder.
//!
//! The older `CRAFT_FLAGS_FILE`, `CRAFT_FLAGS` and `CRAFT_MCP_DIR` are read when the new names are
//! unset. The craft-libs readers (`craft_control::agents::mcp_flag`, `AgentSwitch::watch`) look in
//! the ArtCraft folder instead, so SketchDeck asks through this module.

use std::path::{Path, PathBuf};
use std::time::Duration;

use craft_control::agents::AgentSwitch;

/// The hidden folder's name.
pub const DIR: &str = "CraftDeck";
/// Names another flags file.
pub const FLAGS_FILE_ENV: &str = "CRAFTDECK_FLAGS_FILE";
/// Overrides the flags file for one run.
pub const FLAGS_ENV: &str = "CRAFTDECK_FLAGS";
/// Names another folder for CraftDeck's app list.
pub const MCP_DIR_ENV: &str = "CRAFTDECK_MCP_DIR";
/// The older names, read when the new ones are unset.
const LEGACY: [(&str, &str); 3] = [(FLAGS_FILE_ENV, "CRAFT_FLAGS_FILE"), (FLAGS_ENV, "CRAFT_FLAGS"), (MCP_DIR_ENV, "CRAFT_MCP_DIR")];
/// The flags file's name in [`DIR`].
const FLAGS_FILE: &str = "flags.toml";
/// Largest flags file read.
const MAX_FLAGS_BYTES: u64 = 64 * 1024;
/// How often the switch reads CraftDeck's app list.
pub const POLL: Duration = Duration::from_secs(2);

/// A non-empty environment variable `name`, or its older name.
fn env(name: &str) -> Option<std::ffi::OsString> {
    let legacy = LEGACY.iter().find(|(new, _)| *new == name).map(|(_, old)| *old);
    std::iter::once(name).chain(legacy).filter_map(std::env::var_os).find(|v| !v.is_empty())
}

/// CraftDeck's folder in the per-user local configuration folder.
pub fn dir() -> Option<PathBuf> {
    dirs::config_local_dir().map(|d| d.join(DIR))
}

/// The flags file: [`FLAGS_FILE_ENV`], otherwise `CraftDeck/flags.toml`.
pub fn flags_path() -> Option<PathBuf> {
    env(FLAGS_FILE_ENV).map(PathBuf::from).or_else(|| dir().map(|d| d.join(FLAGS_FILE)))
}

/// The folder of CraftDeck's app list: [`MCP_DIR_ENV`], otherwise `CraftDeck/mcp`.
pub fn mcp_dir() -> Option<PathBuf> {
    env(MCP_DIR_ENV).map(PathBuf::from).or_else(|| dir().map(|d| d.join("mcp")))
}

fn read_small(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut text = String::new();
    let file = std::fs::File::open(path).ok()?;
    file.take(MAX_FLAGS_BYTES + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= MAX_FLAGS_BYTES).then_some(text)
}

/// The suite's `AI-MCP` flag: [`FLAGS_ENV`] first, then the flags file, then off. Reads a small
/// file; ask from a timer or a command, not every frame.
pub fn mcp_flag() -> bool {
    let file = flags_path().and_then(|p| read_small(&p));
    let env = env(FLAGS_ENV).and_then(|v| v.into_string().ok());
    let flags = craft_flags::Flags::from_parts(file.as_deref(), env.as_deref());
    for problem in &flags.problems {
        log::warn!("CraftDeck flags: {problem}");
    }
    flags.enabled(&craft_flags::AI_MCP)
}

/// Whether CraftDeck's app list names `app_id` now. A list that is missing or can't be read counts
/// as no.
pub fn listed(app_id: &str) -> bool {
    mcp_dir().is_some_and(|d| craft_ai_agents::allowed_in(&d, app_id))
}

/// CraftDeck's switch lets agents use `app_id`: the `AI-MCP` flag is on and its app list names it.
pub fn launcher_allows(app_id: &str) -> bool {
    mcp_flag() && listed(app_id)
}

/// CraftDeck's switch for `app_id`, watched on a thread ([`AgentSwitch`]): the flag is read now,
/// the app list every [`POLL`], and `wake` is called when it changes. Without the flag nothing is
/// watched.
pub fn switch(app_id: &'static str, wake: impl Fn() + Send + 'static) -> AgentSwitch {
    if !mcp_flag() {
        return AgentSwitch::fixed(false, false);
    }
    let tick = || {
        std::thread::sleep(POLL);
        true
    };
    AgentSwitch::watch_with(true, move || listed(app_id), tick, wake)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_craftdecks() {
        if let Some(d) = dir() {
            assert!(d.ends_with(DIR));
        }
        let (Some(flags), Some(mcp)) = (dir().map(|d| d.join(FLAGS_FILE)), dir().map(|d| d.join("mcp"))) else { return };
        if std::env::var_os(FLAGS_FILE_ENV).is_none() && std::env::var_os("CRAFT_FLAGS_FILE").is_none() {
            assert_eq!(flags_path(), Some(flags));
        }
        if std::env::var_os(MCP_DIR_ENV).is_none() && std::env::var_os("CRAFT_MCP_DIR").is_none() {
            assert_eq!(mcp_dir(), Some(mcp));
        }
    }

    #[test]
    fn the_app_list_decides_which_apps_are_let_in() {
        let tmp = std::env::temp_dir().join(format!("lumen-craftdeck-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        assert!(!craft_ai_agents::allowed_in(&tmp, "sketchdeck"), "no list: no");
        let cli = if cfg!(windows) { r"C:\Apps\lumen-cli.exe" } else { "/opt/lumen/lumen-cli" };
        let list = serde_json::json!({"version": 1, "apps": [{"id": "sketchdeck", "name": "SketchDeck", "command": cli, "args": ["mcp"]}]});
        std::fs::write(tmp.join("apps.json"), list.to_string()).unwrap();
        assert!(craft_ai_agents::allowed_in(&tmp, "sketchdeck"));
        assert!(!craft_ai_agents::allowed_in(&tmp, "videokit"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
