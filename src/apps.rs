//! The three apps CraftDeck opens, and where to find them.
//!
//! Windows install layout (`packaging\windows\craftdeck.iss`): one folder the person picks
//! (default `%LOCALAPPDATA%\Programs\CraftDeck`) holding `CraftDeck\craftdeck.exe`,
//! `SketchDeck\lumen.exe`, `FrameDeck\videokit.exe` and `MotionDeck\motionkit.exe`.
//! Mac layout (`packaging/mac/build-pkg.sh`): `/Applications/<App>.app/Contents/MacOS/<exe>`.
//! Search order: a path in `craftdeck-dev.toml` next to CraftDeck's exe (testing only, never
//! shipped), then the app beside CraftDeck's own folder (or beside `CraftDeck.app` on a Mac),
//! then the usual install folders.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `name.exe` on Windows, `name` elsewhere.
macro_rules! exe_name {
    ($n:literal) => {
        if cfg!(windows) { concat!($n, ".exe") } else { $n }
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppInfo {
    /// The id the apps' AI agents list uses (`videokit`); also the key in `craftdeck-dev.toml`.
    pub id: &'static str,
    /// What the person sees, and the install folder's name.
    pub name: &'static str,
    pub description: &'static str,
    /// The app's exe file name on Windows.
    pub exe: &'static str,
    /// The app's command-line companion (beside its exe) that AI agents start; `None` for
    /// SketchDeck, whose agents go through its bundled Node add-on ([`crate::agents::sketch_addon`]).
    pub agent_cli: Option<&'static str>,
    /// What its tools are called in CraftDeck's one AI connection: `frame_` + the app's own name.
    pub prefix: &'static str,
}

pub const APPS: [AppInfo; 3] = [
    AppInfo {
        id: "sketchdeck",
        name: "SketchDeck",
        description: "Design screens, layouts and graphics.",
        exe: exe_name!("lumen"),
        agent_cli: None,
        prefix: "sketch",
    },
    AppInfo {
        id: "videokit",
        name: "FrameDeck",
        description: "Edit videos with a simple timeline.",
        exe: exe_name!("videokit"),
        agent_cli: Some(exe_name!("videokit-cli")),
        prefix: "frame",
    },
    AppInfo {
        id: "motionkit",
        name: "MotionDeck",
        description: "Animate titles, shapes and graphics.",
        exe: exe_name!("motionkit"),
        agent_cli: Some(exe_name!("motionkit-cli")),
        prefix: "motion",
    },
];

/// The file of explicit exe paths for testing on a developer's machine.
pub const DEV_FILE: &str = "craftdeck-dev.toml";

/// Explicit exe paths from `craftdeck-dev.toml`: `[apps]` with `<id> = "<path to exe>"`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DevPaths(pub BTreeMap<String, PathBuf>);

impl DevPaths {
    pub fn parse(text: &str) -> Self {
        #[derive(serde::Deserialize, Default)]
        struct File {
            #[serde(default)]
            apps: BTreeMap<String, PathBuf>,
        }
        Self(toml::from_str::<File>(text.trim_start_matches('\u{feff}')).unwrap_or_default().apps)
    }

    /// The dev file beside CraftDeck's exe; empty when there is none.
    pub fn load(exe_dir: &Path) -> Self {
        std::fs::read_to_string(exe_dir.join(DEV_FILE)).map(|t| Self::parse(&t)).unwrap_or_default()
    }
}

/// The places to look for `app`, in order.
pub fn candidates(app: &AppInfo, exe_dir: Option<&Path>, roots: &[PathBuf], dev: &DevPaths) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(p) = dev.0.get(app.id) {
        out.push(p.clone());
    }
    if let Some(parent) = exe_dir.and_then(suite_root) {
        out.push(in_root(app, parent));
    }
    for root in roots {
        out.push(in_root(app, root));
    }
    out
}

/// Where `app`'s exe is inside an install folder: `<root>\<App>\<exe>`, or on a Mac
/// `<root>/<App>.app/Contents/MacOS/<exe>`.
pub fn in_root(app: &AppInfo, root: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        root.join(format!("{}.app", app.name)).join("Contents").join("MacOS").join(app.exe)
    } else {
        root.join(app.name).join(app.exe)
    }
}

/// The folder that holds CraftDeck and the apps, from the folder of CraftDeck's exe: its parent
/// (`...\CraftDeck\CraftDeck\` → `...\CraftDeck\`), or on a Mac the folder holding `CraftDeck.app`.
pub fn suite_root(exe_dir: &Path) -> Option<&Path> {
    if cfg!(target_os = "macos") && exe_dir.ends_with("Contents/MacOS") {
        exe_dir.parent()?.parent()?.parent()
    } else {
        exe_dir.parent()
    }
}

/// The app bundle (`/Applications/FrameDeck.app`) whose executable `exe` is; `None` when `exe` is
/// not inside one.
pub fn bundle_of(exe: &Path) -> Option<&Path> {
    let macos = exe.parent()?;
    let bundle = macos.parent()?.parent()?;
    (macos.ends_with("Contents/MacOS") && bundle.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))).then_some(bundle)
}

/// The first candidate that is a file.
pub fn find(app: &AppInfo, exe_dir: Option<&Path>, roots: &[PathBuf], dev: &DevPaths) -> Option<PathBuf> {
    candidates(app, exe_dir, roots, dev).into_iter().find(|p| p.is_file())
}

/// The two install folders that hold every app: per person, then for everyone.
pub fn install_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(windows)]
    {
        if let Some(l) = crate::paths::local_app_data() {
            roots.push(l.join("Programs").join("CraftDeck"));
        }
        if let Some(p) = std::env::var_os("ProgramFiles").filter(|v| !v.is_empty()) {
            roots.push(PathBuf::from(p).join("CraftDeck"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        // CraftDeck.pkg installs every app into /Applications; a person may have moved one to
        // their own Applications folder.
        roots.push(PathBuf::from("/Applications"));
        if let Some(h) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            roots.push(PathBuf::from(h).join("Applications"));
        }
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        if let Some(h) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            roots.push(PathBuf::from(h).join(".local").join("share").join("CraftDeck"));
        }
        roots.push(PathBuf::from("/opt/CraftDeck"));
    }
    roots
}

/// The folder of CraftDeck's own exe.
pub fn own_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
}

/// Finds every app the normal way. `None` for an app that isn't installed.
pub fn find_all() -> [Option<PathBuf>; 3] {
    let dir = own_dir();
    let dev = dir.as_deref().map(DevPaths::load).unwrap_or_default();
    let roots = install_roots();
    APPS.map(|a| find(&a, dir.as_deref(), &roots, &dev))
}

/// Opens the app as its own process; CraftDeck doesn't wait for it or stop it. On a Mac an app
/// in a bundle is opened the usual way (`open -a`), which also brings an open one to the front.
pub fn launch(exe: &Path) -> std::io::Result<()> {
    if cfg!(target_os = "macos")
        && let Some(bundle) = bundle_of(exe)
    {
        let mut child = std::process::Command::new("/usr/bin/open")
            .arg("-a")
            .arg(bundle)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()?;
        // `open` ends at once; wait for it on the side so it isn't left a zombie.
        let _ = std::thread::Builder::new().name("open-app".into()).spawn(move || child.wait());
        return Ok(());
    }
    let mut cmd = std::process::Command::new(exe);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS};
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    cmd.spawn().map(drop)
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
    fn search_order_is_dev_file_then_beside_craftdeck_then_install_folders() {
        let app = &APPS[1];
        let exe_dir = PathBuf::from("X:/Suite/CraftDeck");
        let roots = [PathBuf::from("X:/User/CraftDeck"), PathBuf::from("X:/All/CraftDeck")];
        let dev = DevPaths::parse("[apps]\nvideokit = 'X:/dev/videokit.exe'\n");
        let c = candidates(app, Some(&exe_dir), &roots, &dev);
        assert_eq!(
            c,
            [
                PathBuf::from("X:/dev/videokit.exe"),
                in_root(app, Path::new("X:/Suite")),
                in_root(app, &roots[0]),
                in_root(app, &roots[1]),
            ]
        );
        assert_eq!(candidates(app, Some(&exe_dir), &roots, &DevPaths::default()).len(), 3);
    }

    #[test]
    fn find_takes_the_first_that_exists() {
        let base = temp("find");
        let exe_dir = base.join("Suite").join("CraftDeck");
        let roots = [base.join("User"), base.join("All")];
        let app = &APPS[2];
        assert_eq!(find(app, Some(&exe_dir), &roots, &DevPaths::default()), None, "nothing installed");
        let all = in_root(app, &roots[1]);
        touch(&all);
        assert_eq!(find(app, Some(&exe_dir), &roots, &DevPaths::default()), Some(all.clone()));
        let beside = in_root(app, &base.join("Suite"));
        touch(&beside);
        assert_eq!(find(app, Some(&exe_dir), &roots, &DevPaths::default()), Some(beside.clone()));
        let dev = DevPaths(BTreeMap::from([("motionkit".to_string(), base.join("missing.exe"))]));
        assert_eq!(find(app, Some(&exe_dir), &roots, &dev), Some(beside), "a dev path that isn't there is skipped");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_app_layout_on_each_system() {
        let app = &APPS[1];
        let root = Path::new("/Users/ana/Applications");
        if cfg!(target_os = "macos") {
            assert_eq!(in_root(app, root), root.join("FrameDeck.app/Contents/MacOS/videokit"));
            assert_eq!(suite_root(Path::new("/Applications/CraftDeck.app/Contents/MacOS")), Some(Path::new("/Applications")));
        } else {
            assert_eq!(in_root(app, root), root.join("FrameDeck").join(app.exe));
        }
        assert_eq!(suite_root(Path::new("/x/CraftDeck/CraftDeck")), Some(Path::new("/x/CraftDeck")));
        let exe = Path::new("/Applications/FrameDeck.app/Contents/MacOS/videokit");
        assert_eq!(bundle_of(exe), Some(Path::new("/Applications/FrameDeck.app")));
        assert_eq!(bundle_of(Path::new("/opt/FrameDeck/videokit")), None);
        assert_eq!(bundle_of(Path::new("/x/FrameDeck/Contents/MacOS/videokit")), None, "not a .app folder");
    }

    #[test]
    fn a_broken_dev_file_is_ignored() {
        assert_eq!(DevPaths::parse("this is = = not toml"), DevPaths::default());
        assert_eq!(DevPaths::parse(""), DevPaths::default());
    }
}
