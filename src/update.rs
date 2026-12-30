//! CraftDeck's updates, for all four apps at once: one release holds one installer with CraftDeck,
//! SketchDeck, FrameDeck and MotionDeck, all with the same version.
//!
//! - **Where from:** only the GitHub releases of the public repo [`REPO`] (no token, no sign-in).
//!   A download's address must start with [`DOWNLOAD_PREFIX`].
//! - **Which version this is:** `CRAFTDECK_RELEASE`, set by the build workflow on tag builds
//!   ("2.0"). Without it this is a development build: it never checks on its own and never installs.
//!   In the testing sandbox ([`crate::paths::sandbox`]) [`TEST_VERSION_ENV`] pretends a version so a
//!   check can be tried; it still never installs.
//! - **When:** once a few seconds after start (at most once a day, the time is kept in the
//!   settings), and when the person clicks "Check for updates". No timer runs while idle.
//! - **Never lose work:** before updating, SketchDeck, FrameDeck and MotionDeck must be closed
//!   (the installer would close them after a minute).
//! - **Windows:** `CraftDeck-Setup.exe` is downloaded to `%TEMP%\CraftDeck-update\`, checked against
//!   `SHA256SUMS.txt` of the same release, and started silently into the folder CraftDeck is installed
//!   in; CraftDeck closes, and the installer opens it again when it's done (`/RESTARTCRAFTDECK`).
//! - **Mac:** `CraftDeck.pkg` is downloaded to `~/Downloads`, checked the same way, and opened; the
//!   Mac's installer takes the person through it.
//!
//! Details of what went wrong go to `logs\updates.log` in CraftDeck's shared folder, never on screen.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::apps::{self, APPS};

/// The public repo whose releases hold the installers (the two addresses below are in it).
#[cfg_attr(not(test), allow(dead_code))]
pub const REPO: &str = "Kawaii-Inosuke/craftdeck-releases";
/// The newest release (GitHub leaves out drafts and pre-releases here).
pub const LATEST_URL: &str = "https://api.github.com/repos/Kawaii-Inosuke/craftdeck-releases/releases/latest";
/// Every download must start with this.
pub const DOWNLOAD_PREFIX: &str = "https://github.com/Kawaii-Inosuke/craftdeck-releases/releases/download/";
/// The release file with each installer's SHA-256: `<hex>  <file name>` per line.
pub const SUMS: &str = "SHA256SUMS.txt";
/// Testing only, in the sandbox: the version to pretend this build is.
pub const TEST_VERSION_ENV: &str = "CRAFTDECK_TEST_VERSION";
/// The check at start happens at most this often.
pub const CHECK_EVERY_SECS: u64 = 24 * 60 * 60;
/// How long after start the check waits, so the window opens first.
const START_DELAY: Duration = Duration::from_secs(5);

/// The installer in a release for this system.
pub fn installer_name() -> &'static str {
    if cfg!(windows) { "CraftDeck-Setup.exe" } else { "CraftDeck.pkg" }
}

/// `"v2.0 "` → `"2.0"`; `None` when empty.
fn clean(v: &str) -> Option<&str> {
    Some(v.trim().trim_start_matches(['v', 'V'])).filter(|v| !v.is_empty())
}

/// This build's version from its tag; `None` for a development build.
pub fn built_version() -> Option<&'static str> {
    option_env!("CRAFTDECK_RELEASE").and_then(clean)
}

/// The version shown in the window: "2.0", or "development build".
pub fn display_version() -> &'static str {
    built_version().unwrap_or("development build")
}

/// The version a check compares with: the build's own, or in the testing sandbox a pretend one.
pub fn check_version() -> Option<String> {
    if let Some(v) = built_version() {
        return Some(v.to_string());
    }
    crate::paths::sandbox()?;
    std::env::var(TEST_VERSION_ENV).ok().as_deref().and_then(clean).map(str::to_string)
}

fn parts(v: &str) -> Option<Vec<u64>> {
    clean(v)?.split('.').map(|p| p.trim().parse().ok()).collect()
}

/// Whether `new` is a later version than `old`: "2.0" < "2.1" < "10.0"; "2" is "2.0". Anything that
/// isn't numbers is never newer.
pub fn is_newer(new: &str, old: &str) -> bool {
    match (parts(new), parts(old)) {
        (Some(mut a), Some(mut b)) => {
            let n = a.len().max(b.len());
            a.resize(n, 0);
            b.resize(n, 0);
            a > b
        }
        _ => false,
    }
}

/// Whether `url` is a download from [`REPO`]'s releases and nowhere else.
pub fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix(DOWNLOAD_PREFIX) else { return false };
    let bad = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '?' | '#' | '\\' | '@' | '%');
    !rest.is_empty() && rest.contains('/') && !rest.split('/').any(|s| s.is_empty() || s == "." || s == "..") && !rest.chars().any(bad)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub url: String,
    pub size: u64,
}

/// A release that has this system's installer and the checksums.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub installer: Asset,
    pub sums: Asset,
}

/// What GitHub says about the latest release. `Ok(None)` for a draft or pre-release (never
/// offered); an error when it isn't a usable release.
pub fn parse_release(json: &str, installer: &str) -> Result<Option<Release>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("the release answer isn't JSON: {e}"))?;
    if !v.is_object() {
        return Err("the release answer isn't a release".into());
    }
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return Ok(None);
    }
    let tag = v["tag_name"].as_str().unwrap_or_default();
    let version = clean(tag).unwrap_or_default().to_string();
    if parts(&version).is_none() {
        return Err(format!("the release's tag {tag:?} isn't a version"));
    }
    let find = |name: &str| -> Result<Asset, String> {
        let a = v["assets"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["name"].as_str() == Some(name)))
            .ok_or_else(|| format!("release {tag} has no {name}"))?;
        let url = a["browser_download_url"].as_str().unwrap_or_default();
        if !allowed_url(url) {
            return Err(format!("release {tag}: {name} would come from somewhere else ({url})"));
        }
        Ok(Asset { url: url.to_string(), size: a["size"].as_u64().unwrap_or(0) })
    };
    Ok(Some(Release { version, installer: find(installer)?, sums: find(SUMS)? }))
}

/// The SHA-256 (lower-case hex) that `SHA256SUMS.txt` gives for `name`; `None` when it isn't there.
/// Lines are `<64 hex>  <name>` (`sha256sum` format; a `*` before the name is allowed).
pub fn expected_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hex, file) = line.trim().split_once(char::is_whitespace)?;
        let file = file.trim().trim_start_matches('*');
        (file == name && hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| hex.to_ascii_lowercase())
    })
}

/// The SHA-256 of a file, as lower-case hex.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `\\?\D:\x` → `D:\x`, `\\?\UNC\s\x` → `\\s\x`: the installer refuses a folder with `?` in it.
pub fn plain_path(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

/// Windows: the folder CraftDeck is installed in (the one holding `CraftDeck\`, `SketchDeck\`, …),
/// from CraftDeck's own exe. Only an installed copy has one: its exe is in a `CraftDeck` folder
/// whose parent holds the installer's `unins000.exe`.
pub fn install_root(exe: &Path) -> Option<PathBuf> {
    let exe = plain_path(exe);
    let dir = exe.parent()?;
    if !dir.file_name()?.to_string_lossy().eq_ignore_ascii_case("CraftDeck") {
        return None;
    }
    let root = dir.parent()?;
    root.join("unins000.exe").is_file().then(|| root.to_path_buf())
}

/// Whether this copy may update itself: on Windows when installed ([`install_root`]), on a Mac when
/// it runs from its `CraftDeck.app`.
fn installed(exe: &Path) -> bool {
    if cfg!(target_os = "macos") { apps::bundle_of(exe).is_some() } else { install_root(exe).is_some() }
}

/// For comparing program paths: Windows ignores case and the long-path prefix.
fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        let norm = |p: &Path| plain_path(p).to_string_lossy().replace('/', "\\").to_lowercase();
        norm(a) == norm(b)
    } else {
        a == b
    }
}

/// The apps (by name) that are open: one of `watched[i]` is among the `running` programs.
pub fn open_apps(watched: &[Vec<PathBuf>; 3], running: &[PathBuf]) -> Vec<&'static str> {
    (0..APPS.len()).filter(|&i| watched[i].iter().any(|w| running.iter().any(|r| same_path(w, r)))).map(|i| APPS[i].name).collect()
}

/// The programs that count as "this install's" apps: the ones CraftDeck found and, when installed,
/// the ones in its install folder.
pub fn watched_programs(found: &[Option<PathBuf>; 3], root: Option<&Path>) -> [Vec<PathBuf>; 3] {
    std::array::from_fn(|i| {
        let mut w: Vec<PathBuf> = found[i].iter().cloned().collect();
        if let Some(root) = root {
            w.push(apps::in_root(&APPS[i], root));
        }
        w
    })
}

/// "SketchDeck", "SketchDeck and FrameDeck", "SketchDeck, FrameDeck and MotionDeck".
pub fn names_text(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What "Update now" may do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gate {
    /// A development build: never updates.
    DevBuild,
    /// Not an installed copy: it can't update itself.
    NotInstalled,
    /// These apps must be saved and closed first.
    AppsOpen(Vec<&'static str>),
    Go,
}

/// Whether an update may start now.
pub fn gate(built: Option<&str>, installed: bool, open: Vec<&'static str>) -> Gate {
    if built.is_none() {
        Gate::DevBuild
    } else if !installed {
        Gate::NotInstalled
    } else if !open.is_empty() {
        Gate::AppsOpen(open)
    } else {
        Gate::Go
    }
}

/// Whether the check at start is due, `last` being the time of the last one (seconds since 1970).
pub fn check_due(last: u64, now: u64) -> bool {
    last > now || now - last >= CHECK_EVERY_SECS
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---- What the window shows ----

/// Where updating is at; the window shows one line (and a button) for each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// A development build: no checks.
    Dev,
    /// Nothing checked yet.
    Idle,
    Checking,
    UpToDate(String),
    Available(Release),
    CheckFailed,
    /// Waiting for the person to close these apps.
    AppsOpen(Release, Vec<&'static str>),
    /// Not an installed copy (or a development build).
    CantUpdate,
    Downloading(Release),
    DownloadFailed(Release),
    /// Windows: the installer runs; CraftDeck closes.
    Installing,
    /// Mac: the installer is open.
    InstallerOpened,
}

impl Phase {
    fn busy(&self) -> bool {
        matches!(self, Phase::Checking | Phase::Downloading(_) | Phase::Installing)
    }
}

struct State {
    phase: Phase,
    /// A check finished at this time (to save in the settings).
    checked_at: Option<u64>,
    /// Something changed since the window last looked.
    changed: bool,
}

/// The update work; cheap to clone (it is shared with the background threads).
#[derive(Clone)]
pub struct Updater {
    state: Arc<Mutex<State>>,
    done: Arc<AtomicU64>,
    total: Arc<AtomicU64>,
}

impl Updater {
    /// Starts the check at start when one is due (`last_check` from the settings).
    pub fn start(ctx: &eframe::egui::Context, last_check: u64) -> Self {
        let phase = if check_version().is_some() { Phase::Idle } else { Phase::Dev };
        let me = Updater {
            state: Arc::new(Mutex::new(State { phase, checked_at: None, changed: false })),
            done: Arc::new(AtomicU64::new(0)),
            total: Arc::new(AtomicU64::new(0)),
        };
        // An earlier update's installer is finished by now (it started this CraftDeck): its file goes.
        if cfg!(windows) {
            let _ = std::fs::remove_dir_all(update_dir());
        }
        if check_version().is_some() && check_due(last_check, now_secs()) {
            me.check(ctx, Some(START_DELAY));
        }
        me
    }

    /// What to show: the phase, and download progress (bytes so far, of how many).
    pub fn snapshot(&self) -> (Phase, u64, u64) {
        let phase = self.state.lock().map(|s| s.phase.clone()).unwrap_or(Phase::CheckFailed);
        (phase, self.done.load(Ordering::Relaxed), self.total.load(Ordering::Relaxed))
    }

    /// Whether something changed since the last call, and the time of a check that just finished.
    pub fn take_news(&self) -> (bool, Option<u64>) {
        match self.state.lock() {
            Ok(mut s) => (std::mem::take(&mut s.changed), s.checked_at.take()),
            Err(_) => (false, None),
        }
    }

    fn set(&self, ctx: &eframe::egui::Context, phase: Phase) {
        if let Ok(mut s) = self.state.lock() {
            s.phase = phase;
            s.changed = true;
        }
        ctx.request_repaint();
    }

    /// Marks the work as started; `false` when other work is still running.
    fn begin(&self, ctx: &eframe::egui::Context, phase: Phase) -> bool {
        let Ok(mut s) = self.state.lock() else { return false };
        if s.phase.busy() || s.phase == Phase::Dev {
            return false;
        }
        s.phase = phase;
        s.changed = true;
        drop(s);
        ctx.request_repaint();
        true
    }

    /// Looks for a newer release on a background thread, after `delay`.
    pub fn check(&self, ctx: &eframe::egui::Context, delay: Option<Duration>) {
        let Some(current) = check_version() else { return };
        if delay.is_none() && !self.begin(ctx, Phase::Checking) {
            return;
        }
        let (me, ctx) = (self.clone(), ctx.clone());
        let _ = std::thread::Builder::new().name("update-check".into()).spawn(move || {
            if let Some(d) = delay {
                std::thread::sleep(d);
                if !me.begin(&ctx, Phase::Checking) {
                    return;
                }
            }
            let phase = match fetch_latest() {
                Ok(Some(r)) if is_newer(&r.version, &current) => {
                    log(&format!("check: {} is available (this is {current})", r.version));
                    Phase::Available(r)
                }
                Ok(_) => Phase::UpToDate(current),
                Err(e) => {
                    log(&format!("check failed: {e}"));
                    Phase::CheckFailed
                }
            };
            if let Ok(mut s) = me.state.lock() {
                if phase != Phase::CheckFailed {
                    s.checked_at = Some(now_secs());
                }
                s.phase = phase;
                s.changed = true;
            }
            ctx.request_repaint();
        });
    }

    /// "Update now": checks that the apps are closed, downloads and checks the installer, then
    /// starts it (Windows; CraftDeck then closes) or opens it (Mac).
    pub fn update_now(&self, ctx: &eframe::egui::Context, found: &[Option<PathBuf>; 3]) {
        let release = match self.snapshot().0 {
            Phase::Available(r) | Phase::AppsOpen(r, _) | Phase::DownloadFailed(r) => r,
            _ => return,
        };
        let Ok(exe) = std::env::current_exe() else {
            self.set(ctx, Phase::CantUpdate);
            return;
        };
        let watched = watched_programs(found, install_root(&exe).as_deref());
        let open = |w: &[Vec<PathBuf>; 3]| open_apps(w, &crate::platform::running_programs(&APPS.map(|a| a.exe)));
        match gate(built_version(), installed(&exe), open(&watched)) {
            Gate::DevBuild | Gate::NotInstalled => {
                log("update refused: a development build, or not an installed copy");
                self.set(ctx, Phase::CantUpdate);
                return;
            }
            Gate::AppsOpen(names) => {
                self.set(ctx, Phase::AppsOpen(release, names));
                return;
            }
            Gate::Go => {}
        }
        if !self.begin(ctx, Phase::Downloading(release.clone())) {
            return;
        }
        self.done.store(0, Ordering::Relaxed);
        self.total.store(release.installer.size, Ordering::Relaxed);
        let (me, ctx) = (self.clone(), ctx.clone());
        let _ = std::thread::Builder::new().name("update".into()).spawn(move || {
            let file = match download_checked(&release, &me.done, &ctx) {
                Ok(f) => f,
                Err(e) => {
                    log(&format!("download of {} failed: {e}", release.version));
                    me.set(&ctx, Phase::DownloadFailed(release));
                    return;
                }
            };
            // An app may have been opened during the download.
            let names = open(&watched);
            if !names.is_empty() {
                me.set(&ctx, Phase::AppsOpen(release, names));
                return;
            }
            match start_installer(&file, &exe) {
                Ok(()) => {
                    log(&format!("installer for {} started: {}", release.version, file.display()));
                    me.set(&ctx, if cfg!(target_os = "macos") { Phase::InstallerOpened } else { Phase::Installing });
                }
                Err(e) => {
                    log(&format!("installer for {} didn't start: {e}", release.version));
                    me.set(&ctx, Phase::DownloadFailed(release));
                }
            }
        });
    }
}

// ---- Network ----

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .timeout_connect(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .new_agent()
}

/// `CraftDeck/2.0`: no personal details.
fn user_agent() -> String {
    format!("CraftDeck/{}", check_version().unwrap_or_else(|| "dev".into()))
}

/// The newest release with this system's installer.
fn fetch_latest() -> Result<Option<Release>, String> {
    let mut resp = agent(Duration::from_secs(20))
        .get(LATEST_URL)
        .header("User-Agent", &user_agent())
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub couldn't be reached: {e}"))?;
    let status = resp.status().as_u16();
    if status != 200 {
        return Err(format!("GitHub answered {status} for {LATEST_URL}"));
    }
    let body = resp.body_mut().with_config().limit(2 * 1024 * 1024).read_to_string().map_err(|e| format!("the answer couldn't be read: {e}"))?;
    parse_release(&body, installer_name())
}

/// Where the installer goes: `%TEMP%\CraftDeck-update` on Windows, `~/Downloads` on a Mac.
fn update_dir() -> PathBuf {
    if cfg!(target_os = "macos") {
        crate::paths::home().map(|h| h.join("Downloads")).unwrap_or_else(std::env::temp_dir)
    } else {
        std::env::temp_dir().join("CraftDeck-update")
    }
}

/// Downloads `url` into `dest`, counting bytes in `done`; returns the file's SHA-256.
fn download(url: &str, dest: &Path, done: &AtomicU64, ctx: &eframe::egui::Context) -> Result<String, String> {
    if !allowed_url(url) {
        return Err(format!("refused to download from {url}"));
    }
    let resp = agent(Duration::from_secs(60 * 60)).get(url).header("User-Agent", &user_agent()).call().map_err(|e| format!("the download didn't start: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("the download answered {}", resp.status()));
    }
    let mut reader = resp.into_body().into_reader();
    let mut file = std::fs::File::create(dest).map_err(|e| format!("{} couldn't be written: {e}", dest.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut last_shown = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("the download stopped: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("{} couldn't be written: {e}", dest.display()))?;
        h.update(&buf[..n]);
        let got = done.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
        // The bar moves in steps of about 1 MB, so the window isn't redrawn for every few bytes.
        if got - last_shown >= 1024 * 1024 {
            last_shown = got;
            ctx.request_repaint();
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    Ok(hex(&h.finalize()))
}

/// The installer of `r`, downloaded and checked against the release's `SHA256SUMS.txt`. A file
/// already there with the right checksum is used as it is.
fn download_checked(r: &Release, done: &AtomicU64, ctx: &eframe::egui::Context) -> Result<PathBuf, String> {
    let dir = update_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{} couldn't be made: {e}", dir.display()))?;
    let name = installer_name();
    if !allowed_url(&r.sums.url) {
        return Err(format!("refused to download from {}", r.sums.url));
    }
    let mut resp = agent(Duration::from_secs(60)).get(&r.sums.url).header("User-Agent", &user_agent()).call().map_err(|e| format!("{SUMS} didn't download: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("{SUMS} answered {}", resp.status()));
    }
    let sums = resp.body_mut().with_config().limit(64 * 1024).read_to_string().map_err(|e| format!("{SUMS} couldn't be read: {e}"))?;
    let want = expected_hash(&sums, name).ok_or_else(|| format!("{SUMS} has no line for {name}"))?;

    let file = dir.join(name);
    if sha256_file(&file).is_ok_and(|h| h == want) {
        done.store(r.installer.size, Ordering::Relaxed);
        return Ok(file);
    }
    let part = dir.join(format!("{name}.part"));
    let got = download(&r.installer.url, &part, done, ctx);
    let got = match got {
        Ok(h) => h,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    if got != want {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{name} doesn't match {SUMS} (got {got}, expected {want}); deleted"));
    }
    std::fs::rename(&part, &file).map_err(|e| format!("{} couldn't be put in place: {e}", file.display()))?;
    Ok(file)
}

/// The installer's switches for an update: silent, into `root`, and CraftDeck opens again after.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn installer_args(root: &Path) -> Vec<String> {
    let mut dir = root.to_string_lossy().trim_end_matches('\\').to_string();
    if dir.ends_with(':') {
        dir.push('\\');
    }
    // A Windows path can't hold `"`, so these quotes are the only ones.
    ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/RESTARTCRAFTDECK"].into_iter().map(String::from).chain([format!("/DIR=\"{dir}\"")]).collect()
}

/// Windows: runs the installer silently into CraftDeck's install folder; it opens CraftDeck again
/// when done ([`installer_args`]).
#[cfg(windows)]
fn start_installer(file: &Path, exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let root = install_root(exe).ok_or("CraftDeck isn't in an installed folder")?;
    let mut cmd = std::process::Command::new(file);
    for a in installer_args(&root) {
        cmd.raw_arg(a);
    }
    cmd.current_dir(file.parent().unwrap_or(Path::new(".")))
        .creation_flags(windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(drop)
        .map_err(|e| format!("{} didn't start: {e}", file.display()))
}

/// Mac: opens the package; the Mac's installer takes the person through it.
#[cfg(not(windows))]
fn start_installer(file: &Path, _exe: &Path) -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/open").arg(file).status().map_err(|e| format!("open didn't run: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("open {} ended with {status}", file.display())) }
}

// ---- Log ----

/// `logs\updates.log` in CraftDeck's shared folder (`%LOCALAPPDATA%\CraftDeck`, on a Mac
/// `~/Library/Application Support/CraftDeck`); the one before is kept as `updates.old.log`.
pub fn log_file() -> Option<PathBuf> {
    crate::paths::shared_dir().map(|d| d.join("logs").join("updates.log"))
}

fn log(line: &str) {
    let Some(file) = log_file() else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
        if std::fs::metadata(&file).is_ok_and(|m| m.len() > 256 * 1024) {
            let _ = std::fs::rename(&file, dir.join("updates.old.log"));
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
        let _ = writeln!(f, "{} {line}", utc_text(now_secs()));
    }
}

/// `2026-12-31 13:05:09 UTC`.
fn utc_text(secs: u64) -> String {
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    // Days since 1970-01-01 to a date (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC", rest / 3600, rest / 60 % 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("craftdeck-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(is_newer("2.1", "2.0"));
        assert!(is_newer("10.0", "2.1"));
        assert!(is_newer("2.0.1", "2"));
        assert!(is_newer("v2.1", "2.0"));
        assert!(!is_newer("2.0", "2.0.0"));
        assert!(!is_newer("2.0", "2.1"));
        assert!(!is_newer("9.9", "10.0"));
        assert!(!is_newer("dev", "1.0"));
        assert!(!is_newer("2.1-beta", "2.0"), "anything that isn't numbers is never newer");
        assert!(!is_newer("", "2.0"));
    }

    const RELEASE: &str = r#"{
        "tag_name": "v2.1", "name": "CraftDeck 2.1", "draft": false, "prerelease": false,
        "assets": [
            {"name": "CraftDeck-Setup.exe", "size": 123456789,
             "browser_download_url": "https://github.com/Kawaii-Inosuke/craftdeck-releases/releases/download/v2.1/CraftDeck-Setup.exe"},
            {"name": "CraftDeck.pkg", "size": 223456789,
             "browser_download_url": "https://github.com/Kawaii-Inosuke/craftdeck-releases/releases/download/v2.1/CraftDeck.pkg"},
            {"name": "SHA256SUMS.txt", "size": 200,
             "browser_download_url": "https://github.com/Kawaii-Inosuke/craftdeck-releases/releases/download/v2.1/SHA256SUMS.txt"}
        ]
    }"#;

    #[test]
    fn a_release_is_read_with_this_systems_installer_and_the_sums() {
        let r = parse_release(RELEASE, "CraftDeck-Setup.exe").unwrap().unwrap();
        assert_eq!(r.version, "2.1");
        assert_eq!(r.installer, Asset { url: format!("{DOWNLOAD_PREFIX}v2.1/CraftDeck-Setup.exe"), size: 123456789 });
        assert_eq!(r.sums.url, format!("{DOWNLOAD_PREFIX}v2.1/SHA256SUMS.txt"));
        let mac = parse_release(RELEASE, "CraftDeck.pkg").unwrap().unwrap();
        assert_eq!(mac.installer.size, 223456789);
        assert!(["CraftDeck-Setup.exe", "CraftDeck.pkg"].contains(&installer_name()));
    }

    #[test]
    fn drafts_prereleases_and_broken_releases_are_never_offered() {
        let draft = RELEASE.replace(r#""draft": false"#, r#""draft": true"#);
        assert_eq!(parse_release(&draft, "CraftDeck-Setup.exe"), Ok(None));
        let pre = RELEASE.replace(r#""prerelease": false"#, r#""prerelease": true"#);
        assert_eq!(parse_release(&pre, "CraftDeck-Setup.exe"), Ok(None));
        assert!(parse_release("not json", "CraftDeck-Setup.exe").is_err());
        assert!(parse_release("[]", "CraftDeck-Setup.exe").is_err());
        assert!(parse_release(&RELEASE.replace("v2.1\"", "nightly\""), "CraftDeck-Setup.exe").is_err(), "a tag that isn't a version");
        assert!(parse_release(RELEASE, "Other.exe").is_err(), "no installer for this system");
        let no_sums = RELEASE.replace(r#""name": "SHA256SUMS.txt""#, r#""name": "notes.txt""#);
        assert!(parse_release(&no_sums, "CraftDeck-Setup.exe").is_err(), "no checksums: no update");
        let elsewhere = RELEASE.replace("https://github.com/Kawaii-Inosuke/craftdeck-releases/releases/download/v2.1/CraftDeck-Setup.exe", "https://example.com/CraftDeck-Setup.exe");
        assert!(parse_release(&elsewhere, "CraftDeck-Setup.exe").is_err(), "a download from anywhere else is refused");
    }

    #[test]
    fn only_downloads_from_the_releases_repo_are_allowed() {
        assert!(LATEST_URL.contains(&format!("/repos/{REPO}/")) && DOWNLOAD_PREFIX.contains(&format!("/{REPO}/")));
        assert!(allowed_url(&format!("{DOWNLOAD_PREFIX}v2.1/CraftDeck-Setup.exe")));
        for bad in [
            "https://github.com/Kawaii-Inosuke/craftdeck/releases/download/v2.1/CraftDeck-Setup.exe",
            "https://github.com/Kawaii-Inosuke/craftdeck-releases-evil/releases/download/v2.1/x.exe",
            "http://github.com/Kawaii-Inosuke/craftdeck-releases/releases/download/v2.1/CraftDeck-Setup.exe",
            "https://github.com.evil.com/Kawaii-Inosuke/craftdeck-releases/releases/download/v2.1/x.exe",
            "https://github.com/Kawaii-Inosuke/craftdeck-releases/releases/download/",
            "https://github.com/Kawaii-Inosuke/craftdeck-releases/releases/download/CraftDeck-Setup.exe",
            "https://github.com/Kawaii-Inosuke/craftdeck-releases/releases/download/v2.1/../../x.exe",
            "https://github.com/Kawaii-Inosuke/craftdeck-releases/releases/download/v2.1/x.exe?u=https://evil",
            "https://github.com/Kawaii-Inosuke/craftdeck-releases/releases/download/v2.1/%2e%2e/x.exe",
            "",
        ] {
            assert!(!allowed_url(bad), "{bad}");
        }
    }

    #[test]
    fn checksums_are_read_and_a_file_is_checked() {
        let sums = "\
            0123456789abcdef0123456789abcdef0123456789abcdef0123456789ABCDEF  CraftDeck.pkg\n\
            ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad *CraftDeck-Setup.exe\r\n\
            short  Other.exe\n";
        assert_eq!(expected_hash(sums, "CraftDeck.pkg").as_deref(), Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"));
        assert_eq!(expected_hash(sums, "CraftDeck-Setup.exe").as_deref(), Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
        assert_eq!(expected_hash(sums, "Other.exe"), None, "not a SHA-256");
        assert_eq!(expected_hash(sums, "Missing.exe"), None);
        assert_eq!(expected_hash("", "CraftDeck.pkg"), None);
        let d = temp("sha");
        let f = d.join("abc.bin");
        std::fs::write(&f, b"abc").unwrap();
        assert_eq!(sha256_file(&f).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(expected_hash(sums, "CraftDeck-Setup.exe"), Some(sha256_file(&f).unwrap()), "a matching file passes");
        std::fs::write(&f, b"abd").unwrap();
        assert_ne!(expected_hash(sums, "CraftDeck-Setup.exe"), Some(sha256_file(&f).unwrap()), "a changed file doesn't");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_an_installed_copy_has_an_install_folder() {
        let d = temp("root");
        let exe = d.join("Suite").join("CraftDeck").join("craftdeck.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"").unwrap();
        assert_eq!(install_root(&exe), None, "no unins000.exe: not installed");
        std::fs::write(d.join("Suite").join("unins000.exe"), b"").unwrap();
        assert_eq!(install_root(&exe), Some(d.join("Suite")));
        let other = d.join("Suite").join("target").join("craftdeck.exe");
        assert_eq!(install_root(&other), None, "not in a CraftDeck folder");
        let long = PathBuf::from(format!(r"\\?\{}", exe.display()));
        if cfg!(windows) {
            assert_eq!(install_root(&long), Some(d.join("Suite")), "the long form of a path works too");
        }
        assert_eq!(plain_path(Path::new(r"\\?\D:\Apps\CraftDeck")), PathBuf::from(r"D:\Apps\CraftDeck"));
        assert_eq!(plain_path(Path::new(r"\\?\UNC\server\share\x")), PathBuf::from(r"\\server\share\x"));
        assert_eq!(
            installer_args(Path::new(r"D:\My Apps\CraftDeck\")),
            ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/RESTARTCRAFTDECK", r#"/DIR="D:\My Apps\CraftDeck""#]
        );
        assert_eq!(installer_args(Path::new(r"E:\"))[4], r#"/DIR="E:\""#);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn open_apps_hold_the_update_back() {
        let root = PathBuf::from(if cfg!(windows) { r"D:\Suite" } else { "/Applications" });
        let found: [Option<PathBuf>; 3] = [Some(apps::in_root(&APPS[0], &root)), None, Some(PathBuf::from("/dev/motionkit"))];
        let watched = watched_programs(&found, Some(&root));
        assert_eq!(open_apps(&watched, &[]), Vec::<&str>::new());
        let elsewhere = PathBuf::from(if cfg!(windows) { r"C:\Old\SketchDeck\lumen.exe" } else { "/Users/a/Old/lumen" });
        assert_eq!(open_apps(&watched, &[elsewhere]), Vec::<&str>::new(), "another copy of an app doesn't count");
        let running = [apps::in_root(&APPS[1], &root), PathBuf::from("/dev/motionkit"), apps::in_root(&APPS[0], &root)];
        assert_eq!(open_apps(&watched, &running), ["SketchDeck", "FrameDeck", "MotionDeck"]);
        if cfg!(windows) {
            let shouting = PathBuf::from(r"d:\SUITE\sketchdeck\LUMEN.EXE");
            assert_eq!(open_apps(&watched, &[shouting]), ["SketchDeck"], "Windows paths ignore case");
        }
        assert_eq!(names_text(&["SketchDeck"]), "SketchDeck");
        assert_eq!(names_text(&["SketchDeck", "MotionDeck"]), "SketchDeck and MotionDeck");
        assert_eq!(names_text(&["SketchDeck", "FrameDeck", "MotionDeck"]), "SketchDeck, FrameDeck and MotionDeck");

        assert_eq!(gate(Some("2.0"), true, vec!["FrameDeck"]), Gate::AppsOpen(vec!["FrameDeck"]));
        assert_eq!(gate(Some("2.0"), true, vec![]), Gate::Go);
        assert_eq!(gate(Some("2.0"), false, vec![]), Gate::NotInstalled);
    }

    #[test]
    fn a_development_build_never_updates() {
        assert_eq!(gate(None, true, vec![]), Gate::DevBuild);
        assert_eq!(gate(None, false, vec!["SketchDeck"]), Gate::DevBuild);
        // Tests are built without CRAFTDECK_RELEASE.
        if option_env!("CRAFTDECK_RELEASE").is_none() {
            assert_eq!(built_version(), None);
            assert_eq!(display_version(), "development build");
            let _s = crate::paths::tests::env_lock();
            assert_eq!(check_version(), None, "outside the sandbox a pretend version is ignored");
        }
        assert_eq!(clean(" v2.0 "), Some("2.0"));
        assert_eq!(clean(""), None);
    }

    #[test]
    fn a_pretend_version_works_only_in_the_sandbox() {
        let s = crate::paths::tests::Sandbox::new("update-version");
        // SAFETY: the sandbox holds the environment lock.
        unsafe { std::env::set_var(TEST_VERSION_ENV, "0.1") };
        if built_version().is_none() {
            assert_eq!(check_version().as_deref(), Some("0.1"));
        }
        assert!(log_file().unwrap().starts_with(&s.root), "the log stays in the sandbox too");
        unsafe { std::env::remove_var(TEST_VERSION_ENV) };
    }

    #[test]
    fn the_check_at_start_is_once_a_day() {
        let now = 1_800_000_000;
        assert!(check_due(0, now), "never checked");
        assert!(!check_due(now - 60, now));
        assert!(!check_due(now - CHECK_EVERY_SECS + 1, now));
        assert!(check_due(now - CHECK_EVERY_SECS, now));
        assert!(check_due(now + 3600, now), "a clock that went back");
    }

    #[test]
    fn log_lines_have_a_readable_time() {
        assert_eq!(utc_text(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(utc_text(1_798_722_309), "2026-12-31 13:05:09 UTC");
        assert_eq!(utc_text(951_782_400), "2000-02-29 00:00:00 UTC");
    }
}
