//! Folder limits for agents (as in MotionDeck): an agent may only read files in its read folders
//! (and write folders) and only write in its write folders. The folders are the agent folders
//! Settings ▸ AI Integrations gives (by default `Documents/CraftDeck/Agents/FrameDeck`), the
//! `--automation-read-root` / `--automation-write-root` of `videokit-cli mcp`, and the folder of
//! the project open in FrameDeck ([`Confinement::with_folder`], added by the server).
//!
//! Every engine command an agent runs (`command_run`, each step of `command_batch`,
//! `media_import`, a long export) is checked before it runs ([`Confinement::check_command`]):
//!
//! - a file parameter (`path`, `paths`, `dir`, `destination`…) must be a full path; relative paths
//!   and `..` are refused, and symbolic links, junctions and network (UNC) paths are resolved to
//!   where they really lead before the folder is compared;
//! - any other full path, `~` path or `file:` URL in the parameters is checked too;
//! - a command that writes where it isn't told (an export without `path`, extracted audio without
//!   `dir`, the export queue's outputs) must be given its destination, or has it looked up;
//! - a FrameDeck project an agent opens or imports may only name media inside the folders, and a
//!   folder or image sequence it imports may hold no link to a file outside them;
//! - timelines from other editors (AAF, OMF, XML, EDL, OTIO…), which name media FrameDeck can't
//!   check first, and commands that hand files to other programs or record the microphone are
//!   refused.
//!
//! The window's own tools that act like a person (`ui_click`, `ui_drag`, `ui_key`, `ui_type` and
//! most `ui_control` methods) are refused while the limits apply, because what they start (a menu,
//! a dialog) isn't one of these checked commands.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use crate::AutomationError;

type Result<T> = std::result::Result<T, AutomationError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
}

/// The folders an agent may read and write (each resolved to its real path).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Confinement {
    read: Vec<PathBuf>,
    write: Vec<PathBuf>,
}

/// What must be looked up in the session before a command may run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    /// The outputs of the export queue (`export.queue.list`), which starting the queue writes.
    QueueOutputs,
}

/// Commands refused while the limits apply: they hand files to other programs, record the
/// microphone, delete the person's backups, or take timelines whose media can't be checked first.
const REFUSED: &[&str] = &[
    "file.reveal",
    "audio.voiceover.start",
    "project.cleanUpBackups",
    "file.importAaf",
    "file.importFromMediaBrowser",
];

/// Commands that write somewhere of their own choosing unless given this parameter.
const NEEDS_DESTINATION: &[(&str, &str)] = &[
    ("export.quick", "path"),
    ("export.queue.add", "path"),
    ("export.queue.addBin", "path"),
    ("file.exportFrame", "path"),
    ("clip.extractAudio", "dir"),
    ("tts.create", "dir"),
    ("tts.edit", "dir"),
    ("tts.render", "dir"),
    ("audio.voiceover.stop", "dir"),
    ("media.createProxies", "destination"),
    // The media browser works on its own current folder and selection unless given paths.
    ("mediaBrowser.list", "path"),
    ("mediaBrowser.navigate", "path"),
    ("mediaBrowser.openInSource", "path"),
    ("mediaBrowser.favorite", "path"),
    ("mediaBrowser.import", "paths"),
];

/// Commands that write the queued exports' outputs.
const STARTS_THE_QUEUE: &[&str] = &["export.queue.start", "export.queue.retry"];

/// Parameters that always hold a file or folder path.
const FILE_KEYS: &[&str] = &["path", "paths", "dir", "directory", "destination", "dest", "file", "files", "outputPath"];

/// Parameters that hold a path only in some commands (elsewhere a bin folder, a bus, a time…).
const SOMETIMES_FILE_KEYS: &[(&str, &[&str])] = &[
    ("media.search", &["folder"]),
    ("media.autoRelink", &["folder", "from", "to"]),
    ("media.relink", &["folder"]),
    ("file.newProjectFromTemplate", &["template"]),
];

/// Parameters that hold words, not paths: a `..` in them is not a way out of a folder.
const TEXT_KEYS: &[&str] = &["text", "name", "comment", "title", "description", "notes", "label", "author", "url", "speaker", "query", "search"];

/// Commands that read a project or timeline file, or import files or folders.
const LOADERS: &[&str] = &[
    "file.open",
    "file.import",
    "file.importImageSequence",
    "mediaBrowser.import",
    "edit.pasteMedia",
    "file.newProjectFromTemplate",
];

/// Timelines from other editors: they name media FrameDeck can't check before opening them.
const INTERCHANGE: &[&str] = &["edl", "xml", "fcpxml", "otio", "aaf", "omf", "omfi", "prproj"];

/// Largest project file checked; FrameDeck refuses bigger ones anyway.
const MAX_PROJECT_BYTES: u64 = 512 * 1024 * 1024;

/// Most folder entries looked at for links in one import.
const MAX_ENTRIES: usize = 50_000;

impl Confinement {
    /// Folders an agent may read (`read`) and read and write (`write`). A folder that doesn't
    /// exist grants nothing; no folder at all grants nothing (never everything).
    pub fn new(read: &[PathBuf], write: &[PathBuf]) -> Self {
        let real = |p: &PathBuf| p.canonicalize().ok();
        Self { read: read.iter().filter_map(real).collect(), write: write.iter().filter_map(real).collect() }
    }

    /// These limits and `folder` (the open project's folder), which may be read and written.
    pub fn with_folder(&self, folder: &Path) -> Self {
        let mut c = self.clone();
        if let Ok(real) = folder.canonicalize()
            && !c.write.contains(&real)
        {
            c.write.push(real);
        }
        c
    }

    /// The folders that may be read (the write folders may be read too).
    pub fn read_roots(&self) -> &[PathBuf] {
        &self.read
    }

    /// The folders that may be written.
    pub fn write_roots(&self) -> &[PathBuf] {
        &self.write
    }

    fn roots(&self, access: Access) -> impl Iterator<Item = &PathBuf> {
        let read: &[PathBuf] = if access == Access::Read { &self.read } else { &[] };
        read.iter().chain(&self.write)
    }

    /// `path` resolved (links and junctions followed), if it is inside the folders for `access`.
    pub fn check(&self, path: &str, access: Access) -> Result<PathBuf> {
        let verb = if access == Access::Read { "open" } else { "save to" };
        let denied = |why: &str| {
            let roots: Vec<String> = self.roots(access).map(|r| plain(r).display().to_string()).collect();
            let roots = if roots.is_empty() { "no folder is set".to_string() } else { roots.join(", ") };
            AutomationError::BadRequest(format!(
                "FrameDeck can't {verb} `{path}` for an agent: {why}. Agents may only use files in these folders: {roots} (see agent_folders)"
            ))
        };
        let p = Path::new(path);
        if !p.is_absolute() {
            return Err(denied("give the full path of a file in an agent folder"));
        }
        if p.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(denied("`..` isn't allowed in a path"));
        }
        let real = resolve(p).ok_or_else(|| denied("it can't be found"))?;
        if self.roots(access).any(|r| real.starts_with(r)) { Ok(real) } else { Err(denied("it is outside the folders agents may use")) }
    }

    /// Check engine command `id` with `params` before it runs. Returns what must still be looked
    /// up and passed to [`Self::check_lookup`].
    pub fn check_command(&self, id: &str, params: &Value) -> Result<Vec<Lookup>> {
        if REFUSED.contains(&id) {
            return Err(AutomationError::BadRequest(format!(
                "`{id}` isn't available to agents while FrameDeck keeps them to their folders"
            )));
        }
        let access = access_of(id);
        for (cmd, key) in NEEDS_DESTINATION {
            if *cmd == id && !params.get(*key).is_some_and(|v| v.is_string() || v.as_array().is_some_and(|a| !a.is_empty())) {
                return Err(AutomationError::BadRequest(format!(
                    "`{id}`: give `{key}` (a folder agents may use, see agent_folders); without it FrameDeck picks a place of its own"
                )));
            }
        }
        let keys: Vec<&str> =
            FILE_KEYS.iter().copied().chain(SOMETIMES_FILE_KEYS.iter().filter(|(c, _)| *c == id).flat_map(|(_, k)| k.iter().copied())).collect();
        let mut given = vec![];
        if let Some(obj) = params.as_object() {
            for key in &keys {
                match obj.get(*key) {
                    Some(Value::String(s)) => given.push(s.as_str()),
                    Some(Value::Array(a)) => given.extend(a.iter().filter_map(Value::as_str)),
                    _ => {}
                }
            }
        }
        // A template given by name, not by path, is one of FrameDeck's own.
        given.retain(|s| !(id == "file.newProjectFromTemplate" && !looks_like_path(s)));
        for s in &given {
            self.check(s, access)?;
        }
        // Any other full path, and any way up out of a folder, the parameters hold.
        let mut other = vec![];
        loose_paths(params, &keys, &mut other);
        for s in other {
            self.check(&s, access)?;
        }
        if LOADERS.contains(&id) {
            for s in &given {
                self.check_loaded(s, id, params)?;
            }
        }
        Ok(if STARTS_THE_QUEUE.contains(&id) { vec![Lookup::QueueOutputs] } else { vec![] })
    }

    /// Check what `lookup` found (the answer of the query it names).
    pub fn check_lookup(&self, lookup: &Lookup, found: &Value) -> Result<()> {
        match lookup {
            Lookup::QueueOutputs => {
                let items = found.get("items").and_then(Value::as_array).or_else(|| found.as_array());
                // Every item: starting the queue or retrying one may write any of them again.
                for item in items.into_iter().flatten() {
                    let path = item.get("path").and_then(Value::as_str).or_else(|| item.pointer("/settings/path").and_then(Value::as_str));
                    match path {
                        Some(p) => {
                            self.check(p, Access::Write)?;
                        }
                        None => {
                            return Err(AutomationError::BadRequest(
                                "the export queue holds an item without an output file, so it can't be started for an agent".into(),
                            ));
                        }
                    }
                }
                Ok(())
            }
        }
    }

    /// A file a loader reads: a FrameDeck project may only name media inside the folders, other
    /// editors' timelines are refused, and an imported folder or image sequence may hold no link
    /// to a file outside them.
    fn check_loaded(&self, path: &str, id: &str, params: &Value) -> Result<()> {
        let p = Path::new(path);
        let ext = p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
        if INTERCHANGE.contains(&ext.as_str()) {
            return Err(AutomationError::BadRequest(format!(
                "`{id}`: FrameDeck can't open timelines from other editors (`.{ext}`) for an agent, because it can't check the media they name first; open it in FrameDeck yourself"
            )));
        }
        if videokit_engine::is_project_ext(&ext) {
            return self.check_project_file(p);
        }
        if p.is_dir() {
            return self.check_no_outward_links(p, true);
        }
        let sequence = id == "file.importImageSequence" || params.get("imageSequence").and_then(Value::as_bool) == Some(true);
        if sequence && let Some(dir) = p.parent() {
            return self.check_no_outward_links(dir, false);
        }
        Ok(())
    }

    /// Every path the FrameDeck project at `file` names (media, proxies, LUTs, pictures…), resolved
    /// as FrameDeck resolves it, must be inside the read folders.
    pub fn check_project_file(&self, file: &Path) -> Result<()> {
        let refuse = |why: String| AutomationError::BadRequest(format!("FrameDeck can't open `{}` for an agent: {why}", file.display()));
        let len = std::fs::metadata(file).map_err(|e| refuse(e.to_string()))?.len();
        if len > MAX_PROJECT_BYTES {
            return Err(refuse("the project is too large to check".into()));
        }
        let bytes = std::fs::read(file).map_err(|e| refuse(e.to_string()))?;
        let doc: Value = serde_json::from_slice(&bytes).map_err(|_| refuse("its media can't be checked (not a FrameDeck project file)".into()))?;
        let mut strings = vec![];
        all_strings(&doc, &mut strings, 0);
        for s in strings {
            if s.len() < 3 || !(looks_absolute(s) || has_dot_dot(s) || looks_like_path(s)) {
                continue;
            }
            // Resolved as opening resolves it: a path FrameDeck wouldn't follow is no read.
            let Ok(resolved) = videokit_engine::doc_path::resolve(s, Some(file)) else { continue };
            let lexical = without_dot_dot(Path::new(&resolved));
            self.check(&lexical.to_string_lossy(), Access::Read)
                .map_err(|_| refuse(format!("it names `{s}`, which is outside the folders agents may use")))?;
            if let Some(physical) = physical(Path::new(&resolved)) {
                self.check(&physical.to_string_lossy(), Access::Read)
                    .map_err(|_| refuse(format!("it names `{s}`, which leads outside the folders agents may use")))?;
            }
        }
        Ok(())
    }

    /// `dir` (and, `deep`, the folders in it) holds no link that leads outside the read folders.
    pub fn check_no_outward_links(&self, dir: &Path, deep: bool) -> Result<()> {
        let refuse = |why: String| AutomationError::BadRequest(format!("FrameDeck can't import from `{}` for an agent: {why}", dir.display()));
        let mut todo = vec![dir.to_path_buf()];
        let mut seen = 0usize;
        while let Some(at) = todo.pop() {
            let entries = std::fs::read_dir(&at).map_err(|e| refuse(e.to_string()))?;
            for e in entries {
                let e = e.map_err(|e| refuse(e.to_string()))?;
                seen += 1;
                if seen > MAX_ENTRIES {
                    return Err(refuse(format!("it holds more than {MAX_ENTRIES} files to check")));
                }
                let kind = e.file_type().map_err(|e| refuse(e.to_string()))?;
                let path = e.path();
                if kind.is_symlink() {
                    let inside = path.canonicalize().is_ok_and(|real| self.roots(Access::Read).any(|r| real.starts_with(r)));
                    if !inside {
                        return Err(refuse(format!("`{}` is a link to a place outside the folders agents may use", path.display())));
                    }
                } else if deep && kind.is_dir() {
                    todo.push(path);
                }
            }
        }
        Ok(())
    }
}

/// Whether `id` writes the files it is given (stricter when unsure: a write folder may be read).
fn access_of(id: &str) -> Access {
    let lower = id.to_ascii_lowercase();
    if lower.contains("import") || lower.contains("probe") || lower.contains("relink") {
        return Access::Read;
    }
    const WRITES: &[&str] = &[
        "export", "save", "newproject", "projectmanager", "createproxies", "proxypresets", "extract", "tts.", "voiceover", "queue", "render", "prefs.set",
        "consolidate", "capture", "record",
    ];
    if WRITES.iter().any(|w| lower.contains(w)) { Access::Write } else { Access::Read }
}

/// A file path rather than a name: it has a separator or an extension.
fn looks_like_path(s: &str) -> bool {
    s.contains(['/', '\\']) || Path::new(s).extension().is_some()
}

/// Looks like a full path, a `~` path or a `file:` URL (on any system).
fn looks_absolute(s: &str) -> bool {
    let t = s.trim();
    let drive = t.len() > 2 && t.as_bytes().get(1) == Some(&b':') && t.as_bytes().first().is_some_and(u8::is_ascii_alphabetic);
    t.starts_with('/') || t.starts_with('\\') || t.starts_with('~') || drive || t.to_ascii_lowercase().starts_with("file:")
}

/// Has a `..` part (either separator).
fn has_dot_dot(s: &str) -> bool {
    s.split(['/', '\\']).any(|part| part.trim() == "..")
}

/// Strings in `v` that are full paths, `~` paths, `file:` URLs or climb out with `..`, except under
/// the top-level `skip` keys (checked as file parameters) and under text keys.
fn loose_paths(v: &Value, skip: &[&str], out: &mut Vec<String>) {
    fn walk(v: &Value, out: &mut Vec<String>, depth: usize) {
        if depth > 64 {
            return;
        }
        match v {
            Value::String(s) => {
                if looks_absolute(s) || has_dot_dot(s) {
                    out.push(s.trim().to_string());
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out, depth + 1)),
            Value::Object(o) => o.iter().filter(|(k, _)| !TEXT_KEYS.contains(&k.as_str())).for_each(|(_, x)| walk(x, out, depth + 1)),
            _ => {}
        }
    }
    match v {
        Value::Object(o) => o.iter().filter(|(k, _)| !skip.contains(&k.as_str()) && !TEXT_KEYS.contains(&k.as_str())).for_each(|(_, x)| walk(x, out, 0)),
        v => walk(v, out, 0),
    }
}

/// Every string in `v`.
fn all_strings<'a>(v: &'a Value, out: &mut Vec<&'a str>, depth: usize) {
    if depth > 256 {
        return;
    }
    match v {
        Value::String(s) => out.push(s),
        Value::Array(a) => a.iter().for_each(|x| all_strings(x, out, depth + 1)),
        Value::Object(o) => o.iter().for_each(|(k, x)| {
            out.push(k);
            all_strings(x, out, depth + 1)
        }),
        _ => {}
    }
}

/// `p` with symbolic links resolved: its longest existing ancestor's real path plus the rest
/// (which doesn't exist yet, so can't be a link).
fn resolve(p: &Path) -> Option<PathBuf> {
    let mut rest = vec![];
    let mut at = p;
    loop {
        if let Ok(real) = at.canonicalize() {
            return Some(rest.iter().rev().fold(real, |acc: PathBuf, c| acc.join(c)));
        }
        rest.push(at.file_name()?.to_os_string());
        at = at.parent()?;
    }
}

/// `p` with each `..` taking off the part before it, as Windows reads a path.
fn without_dot_dot(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// `p` with each `..` taking off the folder a link before it really leads to, as Unix reads a path;
/// `None` when `p` has no `..`.
fn physical(p: &Path) -> Option<PathBuf> {
    if !p.components().any(|c| matches!(c, Component::ParentDir)) {
        return None;
    }
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => {
                out.push(c);
                // Only a whole path is looked up: a bare `C:` is the drive's working folder.
                if out.has_root()
                    && let Ok(real) = out.canonicalize()
                {
                    out = real;
                }
            }
        }
    }
    Some(out)
}

/// A real path as people write it: Windows' `\\?\C:\…` as `C:\…`, `\\?\UNC\host\share` as `\\host\share`.
pub(crate) fn plain(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match s.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => p.to_path_buf(),
    }
}

#[cfg(test)]
mod tests;
