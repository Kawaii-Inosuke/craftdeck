//! CraftDeck's own choices, saved as `%APPDATA%\CraftDeck\settings.json`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

/// Everything the person can change in CraftDeck. A missing or damaged file, or a missing key,
/// means the default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: Theme,
    /// Start CraftDeck when Windows starts (the `CraftDeck` value under the user's Run key).
    pub start_with_windows: bool,
    /// Let AI agents work in the apps. On unless the person turned it off.
    pub ai_agents: bool,
    /// When CraftDeck last looked for updates (seconds since 1970); 0 for never.
    pub last_update_check: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: Theme::default(), start_with_windows: false, ai_agents: true, last_update_check: 0 }
    }
}

/// `%APPDATA%\CraftDeck` (on other systems the matching per-user config folder).
pub fn settings_dir() -> Option<PathBuf> {
    crate::paths::settings_dir()
}

impl Settings {
    pub const FILE: &'static str = "settings.json";

    /// The settings in `dir`; defaults when there are none or they can't be read.
    pub fn load_from(dir: &Path) -> Self {
        std::fs::read(dir.join(Self::FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Saves into `dir` (made if missing), replacing the file in one step.
    pub fn save_to(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{}.tmp", Self::FILE));
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, dir.join(Self::FILE))
    }

    /// Whether CraftDeck has never saved its settings in `dir`: its first run.
    pub fn first_run_in(dir: &Path) -> bool {
        !dir.join(Self::FILE).exists()
    }

    pub fn first_run() -> bool {
        settings_dir().is_some_and(|d| Self::first_run_in(&d))
    }

    pub fn load() -> Self {
        settings_dir().map(|d| Self::load_from(&d)).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        match settings_dir() {
            Some(d) => self.save_to(&d),
            None => Err(std::io::Error::other("no settings folder")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("craftdeck-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn missing_or_broken_file_gives_defaults() {
        let d = temp("settings-missing");
        assert_eq!(Settings::load_from(&d), Settings::default());
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(Settings::FILE), b"not json").unwrap();
        assert_eq!(Settings::load_from(&d), Settings::default());
        let s = Settings::default();
        assert_eq!((s.theme, s.start_with_windows, s.ai_agents), (Theme::Light, false, true), "AI agents are on by default");
        assert!(Settings::first_run_in(&d.join("never-saved")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn saved_settings_read_back_and_missing_keys_default() {
        let d = temp("settings-roundtrip");
        let s = Settings { theme: Theme::Dark, start_with_windows: true, ai_agents: true, last_update_check: 1_800_000_000 };
        assert!(Settings::first_run_in(&d));
        s.save_to(&d).unwrap();
        assert!(!Settings::first_run_in(&d));
        assert_eq!(Settings::load_from(&d), s);
        std::fs::write(d.join(Settings::FILE), br#"{"theme":"dark"}"#).unwrap();
        assert_eq!(Settings::load_from(&d), Settings { theme: Theme::Dark, ..Settings::default() });
        std::fs::write(d.join(Settings::FILE), br#"{"aiAgents":false}"#).unwrap();
        assert!(!Settings::load_from(&d).ai_agents, "turned off stays off");
        assert_eq!(Settings::load_from(&d).last_update_check, 0, "never checked");
        let _ = std::fs::remove_dir_all(&d);
    }
}
