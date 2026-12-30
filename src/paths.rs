//! Every per-person folder CraftDeck reads or writes, in one place.
//!
//! `CRAFTDECK_HOME_OVERRIDE` (testing only) moves all of them into one sandbox folder, so a test
//! run never touches the real settings of CraftDeck or of any AI app:
//!
//! ```text
//! <override>\home                  instead of %USERPROFILE% / $HOME
//! <override>\AppData\Roaming       instead of %APPDATA%
//! <override>\AppData\Local         instead of %LOCALAPPDATA%
//! ```
//!
//! While it is set, programs are looked for only inside the sandbox (never on the real PATH),
//! Claude Code's own command is not run (what would run is written to
//! `<override>\claude-code-commands.log`), and nothing is written to the Windows registry.

use std::path::PathBuf;

/// The sandbox root for testing; see the module notes.
pub const HOME_OVERRIDE_ENV: &str = "CRAFTDECK_HOME_OVERRIDE";
/// Another folder for the shared agent list `apps.json` (and the tool lists kept beside it).
pub const MCP_DIR_ENV: &str = "CRAFTDECK_MCP_DIR";
/// Another flags file instead of `CraftDeck\flags.toml`.
pub const FLAGS_FILE_ENV: &str = "CRAFTDECK_FLAGS_FILE";

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The sandbox root while testing; `None` normally.
pub fn sandbox() -> Option<PathBuf> {
    var(HOME_OVERRIDE_ENV)
}

/// The person's home folder.
pub fn home() -> Option<PathBuf> {
    if let Some(s) = sandbox() {
        return Some(s.join("home"));
    }
    var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

/// Where desktop apps keep their settings: `%APPDATA%`, `~/Library/Application Support`,
/// `~/.config` (or `$XDG_CONFIG_HOME`).
pub fn app_data() -> Option<PathBuf> {
    if let Some(s) = sandbox() {
        return Some(s.join("AppData").join("Roaming"));
    }
    if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        Some(home()?.join("Library").join("Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(home()?.join(".config")))
    }
}

/// The per-person local folder: `%LOCALAPPDATA%`; on Mac and Linux the same as [`app_data`].
pub fn local_app_data() -> Option<PathBuf> {
    if let Some(s) = sandbox() {
        return Some(s.join("AppData").join("Local"));
    }
    if cfg!(windows) { var("LOCALAPPDATA") } else { app_data() }
}

/// `%APPDATA%\CraftDeck`: CraftDeck's own settings.
pub fn settings_dir() -> Option<PathBuf> {
    app_data().map(|d| d.join("CraftDeck"))
}

/// `%LOCALAPPDATA%\CraftDeck`: what CraftDeck shares with the apps (agent list, flags).
pub fn shared_dir() -> Option<PathBuf> {
    local_app_data().map(|d| d.join("CraftDeck"))
}

/// `%LOCALAPPDATA%\CraftDeck\mcp` (or `CRAFTDECK_MCP_DIR`): the agent list `apps.json`.
pub fn mcp_dir() -> Option<PathBuf> {
    if sandbox().is_none()
        && let Some(d) = var(MCP_DIR_ENV)
    {
        return Some(d);
    }
    shared_dir().map(|d| d.join("mcp"))
}

/// `%LOCALAPPDATA%\CraftDeck\flags.toml` (or `CRAFTDECK_FLAGS_FILE`).
pub fn flags_file() -> Option<PathBuf> {
    if sandbox().is_none()
        && let Some(f) = var(FLAGS_FILE_ENV)
    {
        return Some(f);
    }
    shared_dir().map(|d| d.join("flags.toml"))
}

/// The folders searched for a program: the PATH, then `extra`. In the sandbox only `extra`
/// (which callers build from [`home`] and the other folders here).
pub fn program_folders(extra: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> =
        if sandbox().is_some() { Vec::new() } else { std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default() };
    out.extend(extra);
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};

    /// Tests that set environment variables take this first, so they don't see each other's.
    pub static ENV_LOCK: Mutex<()> = Mutex::new(());

    pub fn env_lock() -> MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A fresh, empty sandbox folder, set as the override until the returned guard drops.
    pub struct Sandbox {
        pub root: PathBuf,
        _lock: MutexGuard<'static, ()>,
    }

    impl Sandbox {
        pub fn new(name: &str) -> Self {
            let lock = env_lock();
            let root = std::env::temp_dir().join(format!("craftdeck-sandbox-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            // SAFETY: tests that read or write the environment hold ENV_LOCK.
            unsafe { std::env::set_var(HOME_OVERRIDE_ENV, &root) };
            Sandbox { root, _lock: lock }
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            // SAFETY: as above; the lock is still held while this runs.
            unsafe { std::env::remove_var(HOME_OVERRIDE_ENV) };
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn every_folder_moves_into_the_sandbox() {
        let s = Sandbox::new("paths");
        let r = &s.root;
        assert_eq!(home(), Some(r.join("home")));
        assert_eq!(app_data(), Some(r.join("AppData").join("Roaming")));
        assert_eq!(local_app_data(), Some(r.join("AppData").join("Local")));
        assert_eq!(settings_dir(), Some(r.join("AppData").join("Roaming").join("CraftDeck")));
        assert_eq!(mcp_dir(), Some(r.join("AppData").join("Local").join("CraftDeck").join("mcp")));
        assert_eq!(flags_file(), Some(r.join("AppData").join("Local").join("CraftDeck").join("flags.toml")));
        assert!(program_folders(vec![]).is_empty(), "the real PATH is never searched in the sandbox");
        for p in [home(), app_data(), local_app_data(), mcp_dir(), flags_file()] {
            assert!(p.unwrap().starts_with(r));
        }
    }
}
