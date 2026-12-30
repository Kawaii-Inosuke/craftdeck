//! `craftdeck agent`: CraftDeck's one AI connection for all three apps.
//!
//! An AI app (Claude, Cursor, ...) starts `craftdeck.exe agent` and talks to it over stdin and
//! stdout ([`stdio`]). It reads the agent list the switch writes (`apps.json`,
//! [`crate::agents`]) and passes every app's own tools through under the app's prefix:
//! FrameDeck's `open_project` is offered as `frame_open_project`, its description starting with
//! `[FrameDeck]`, with its own parameters. A call goes to that app's own connection (its
//! `<app>-cli mcp`, or SketchDeck's Node add-on, [`child`]) under the tool's own name, and the
//! app's answer comes back as it is. Each app's connection opens the app if it is closed.
//!
//! Listing tools doesn't open any app window: an app's connection answers `tools/list` by itself.
//! It is still a program to start, so each app's list is kept in
//! `CraftDeck\mcp\tools-cache\<app>.json`, and used again while the app's program files are
//! unchanged; an app's connection is then started only at its first tool call.
//!
//! The list is also the person's consent: without it no app is offered, and it is read again
//! before every call, so turning the switch off stops a connection an AI app already runs.

/// Copied code keeps a few helpers CraftDeck doesn't use yet.
#[allow(dead_code)]
pub mod child;
pub mod stdio;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::agents::Entry as AppEntry;
use crate::apps::APPS;
use child::Conn;

/// How long one tool may run (an export or a render can take minutes).
pub const CALL_TIMEOUT: Duration = Duration::from_secs(3600);
/// What the AI is told while the switch is off.
pub const SWITCHED_OFF: &str = "AI agents are turned off in CraftDeck. Ask the person to open CraftDeck and turn on \"Let AI agents work in your apps\", then try again.";
/// Published MCP revisions this answers with: the client's when it is one of these.
const PROTOCOL_VERSIONS: [&str; 4] = ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];
const DEFAULT_PROTOCOL_VERSION: &str = "2025-06-18";
/// The folder beside `apps.json` that keeps each app's tool list.
pub const CACHE_DIR: &str = "tools-cache";

/// The prefix of an app's tools: `frame` for FrameDeck; an app CraftDeck doesn't know by its id.
pub fn prefix_of(id: &str) -> String {
    APPS.iter().find(|a| a.id == id).map_or_else(|| id.replace(|c: char| !c.is_ascii_alphanumeric(), "_"), |a| a.prefix.to_string())
}

/// `frame` + `open_project` = `frame_open_project`.
pub fn prefixed(prefix: &str, tool: &str) -> String {
    format!("{prefix}_{tool}")
}

/// The app's tool as CraftDeck offers it: prefixed name, `[FrameDeck] ` before its description.
pub fn prefix_tool(prefix: &str, app_name: &str, tool: &Value) -> Option<Value> {
    let name = tool.get("name")?.as_str()?;
    let mut t = tool.as_object()?.clone();
    t.insert("name".into(), json!(prefixed(prefix, name)));
    let desc = tool.get("description").and_then(Value::as_str).unwrap_or("");
    t.insert("description".into(), json!(format!("[{app_name}] {desc}").trim_end().to_string()));
    if let Some(title) = tool.get("title").and_then(Value::as_str) {
        t.insert("title".into(), json!(format!("{app_name}: {title}")));
    }
    if !t.contains_key("inputSchema") {
        t.insert("inputSchema".into(), json!({"type": "object"}));
    }
    Some(Value::Object(t))
}

/// The app and the app's own tool name for a prefixed `name`, among `apps` (`(prefix, tools)`).
pub fn unprefix<'a>(name: &'a str, apps: &[(String, Vec<String>)]) -> Option<(usize, &'a str)> {
    apps.iter().enumerate().find_map(|(i, (prefix, tools))| {
        let rest = name.strip_prefix(prefix.as_str())?.strip_prefix('_')?;
        tools.iter().any(|t| t == rest).then_some((i, rest))
    })
}

// ---- The tool lists kept on disk ------------------------------------------------------------

/// One app's tool list as kept on disk, with what it was read from.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct Cached {
    /// The app's command and arguments, and the time and size of each program file among them.
    stamp: Vec<(String, u64, u64)>,
    instructions: Option<String>,
    tools: Vec<Value>,
}

/// What the cached list was read from: the command, its arguments, and for each that is a file
/// its modified time and size, so an update to the app makes the list be read again.
fn stamp(app: &AppEntry) -> Vec<(String, u64, u64)> {
    std::iter::once(app.command.to_string_lossy().into_owned())
        .chain(app.args.iter().cloned())
        .map(|p| {
            let m = std::fs::metadata(&p).ok().filter(std::fs::Metadata::is_file);
            let t = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            (p, t, m.map_or(0, |m| m.len()))
        })
        .collect()
}

fn read_cache(dir: &Path, app: &AppEntry) -> Option<Cached> {
    let c: Cached = serde_json::from_slice(&std::fs::read(dir.join(format!("{}.json", app.id))).ok()?).ok()?;
    (c.stamp == stamp(app)).then_some(c)
}

fn write_cache(dir: &Path, app: &AppEntry, instructions: Option<String>, tools: &[Value]) {
    let c = Cached { stamp: stamp(app), instructions, tools: tools.to_vec() };
    if let Ok(bytes) = serde_json::to_vec(&c) {
        let _ = crate::agents::write_atomic(&dir.join(format!("{}.json", app.id)), &bytes);
    }
}

// ---- The hub --------------------------------------------------------------------------------

/// How an app's connection is started (tests start fakes).
pub type Connector = dyn Fn(&AppEntry) -> Result<Conn, String> + Send + Sync;

/// One app: its connection while it runs, and its tools once known.
#[derive(Default)]
struct Slot {
    conn: Mutex<Option<Conn>>,
    tools: Mutex<Option<(Option<String>, Arc<Vec<Value>>)>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Hub {
    apps: Vec<AppEntry>,
    slots: Vec<Slot>,
    /// Where `apps.json` is: read again before each call.
    list_dir: Option<PathBuf>,
    cache_dir: Option<PathBuf>,
    connect: Box<Connector>,
}

impl Hub {
    /// The apps in `apps.json` in `dir`, started for real.
    pub fn from_dir(dir: &Path) -> Self {
        let apps = crate::agents::load_in(dir).unwrap_or_default();
        Self::new(apps, Some(dir.to_path_buf()), Some(dir.join(CACHE_DIR)), Box::new(child::spawn))
    }

    pub fn new(apps: Vec<AppEntry>, list_dir: Option<PathBuf>, cache_dir: Option<PathBuf>, connect: Box<Connector>) -> Self {
        let slots = apps.iter().map(|_| Slot::default()).collect();
        Hub { apps, slots, list_dir, cache_dir, connect }
    }

    /// `Err` while the person has turned agents off (the list is gone); every app connection this
    /// started is stopped then.
    fn check_switch(&self) -> Result<(), String> {
        let Some(dir) = &self.list_dir else { return Ok(()) };
        if dir.join(crate::agents::APPS_FILE).is_file() {
            return Ok(());
        }
        for slot in &self.slots {
            if let Ok(mut c) = slot.conn.try_lock() {
                *c = None;
            }
        }
        Err(SWITCHED_OFF.into())
    }

    /// Starts app `i`'s connection if it isn't running, and keeps its tool list up to date.
    fn ensure_conn<'a>(&self, i: usize, conn: &'a mut Option<Conn>) -> Result<&'a mut Conn, String> {
        if conn.as_ref().is_some_and(|c| c.closed().is_some()) {
            *conn = None;
        }
        if conn.is_none() {
            let app = &self.apps[i];
            let mut c = (self.connect)(app)?;
            let instructions = c.instructions.clone();
            if let Ok(tools) = c.list_tools() {
                if let Some(dir) = &self.cache_dir {
                    write_cache(dir, app, instructions.clone(), &tools);
                }
                *lock(&self.slots[i].tools) = Some((instructions, Arc::new(tools)));
            }
            *conn = Some(c);
        }
        conn.as_mut().ok_or_else(|| "the app's connection isn't running".to_string())
    }

    /// App `i`'s tools and instructions: known, kept on disk, or read by starting its connection.
    fn tools_of(&self, i: usize) -> Result<(Option<String>, Arc<Vec<Value>>), String> {
        if let Some(t) = lock(&self.slots[i].tools).clone() {
            return Ok(t);
        }
        let app = &self.apps[i];
        if let Some(c) = self.cache_dir.as_deref().and_then(|d| read_cache(d, app)) {
            let t = (c.instructions, Arc::new(c.tools));
            *lock(&self.slots[i].tools) = Some(t.clone());
            return Ok(t);
        }
        let mut conn = lock(&self.slots[i].conn);
        self.ensure_conn(i, &mut conn)?;
        lock(&self.slots[i].tools).clone().ok_or_else(|| format!("{} didn't list its tools", app.name))
    }

    /// Every app's tools, read side by side. An app that can't be reached is left out.
    fn all_tools(&self) -> Vec<Result<(Option<String>, Arc<Vec<Value>>), String>> {
        std::thread::scope(|s| {
            let handles: Vec<_> = (0..self.apps.len()).map(|i| s.spawn(move || self.tools_of(i))).collect();
            handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("stopped".into()))).collect()
        })
    }

    pub fn tools_list(&self) -> Vec<Value> {
        if self.check_switch().is_err() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (i, r) in self.all_tools().into_iter().enumerate() {
            let app = &self.apps[i];
            match r {
                Ok((_, tools)) => out.extend(tools.iter().filter_map(|t| prefix_tool(&prefix_of(&app.id), &app.name, t))),
                Err(e) => eprintln!("craftdeck agent: {}: {e}", app.name),
            }
        }
        out
    }

    /// Each app's own guidance, for `initialize` (only what is already known; nothing is started).
    fn instructions(&self) -> String {
        let mut text = String::from(
            "One connection to the CraftDeck design apps. Tools starting with sketch_ work in SketchDeck (design screens, layouts and graphics), frame_ in FrameDeck (video editing), motion_ in MotionDeck (motion graphics and animated titles). Pick the app from what the person asks for; if it isn't clear which app they mean, ask them. An app that is closed is opened when one of its tools is used.",
        );
        for (i, app) in self.apps.iter().enumerate() {
            let known = lock(&self.slots[i].tools).clone().map(|t| t.0).or_else(|| self.cache_dir.as_deref().and_then(|d| read_cache(d, app)).map(|c| c.instructions));
            if let Some(Some(own)) = known.filter(|t| t.as_ref().is_some_and(|t| !t.trim().is_empty())) {
                let p = prefix_of(&app.id);
                text.push_str(&format!("\n\n## {} ({p}_ tools)\nIn {}'s own notes below, tool names are written without the `{p}_` prefix.\n\n{}", app.name, app.name, own.trim()));
            }
        }
        text
    }

    pub fn call(&self, name: &str, args: Value) -> Result<Value, String> {
        self.check_switch()?;
        let names: Vec<(String, Vec<String>)> = self
            .all_tools()
            .into_iter()
            .enumerate()
            .map(|(i, r)| {
                let tools = r.map(|(_, t)| t.iter().filter_map(|t| t.get("name")?.as_str().map(String::from)).collect()).unwrap_or_default();
                (prefix_of(&self.apps[i].id), tools)
            })
            .collect();
        let (i, tool) = unprefix(name, &names).ok_or_else(|| format!("unknown tool `{name}`"))?;
        let mut conn = lock(&self.slots[i].conn);
        let c = self.ensure_conn(i, &mut conn)?;
        let result = c.call_tool(tool, args.clone(), CALL_TIMEOUT);
        match result {
            // A connection that ended (the app's helper was closed) is started again once.
            Err(_) if c.closed().is_some() => {
                *conn = None;
                self.ensure_conn(i, &mut conn)?.call_tool(tool, args, CALL_TIMEOUT)
            }
            r => r,
        }
    }
}

// ---- MCP's methods ----------------------------------------------------------------------------

/// Answers one JSON-RPC request ([`stdio::serve`] feeds it).
pub struct Handler {
    hub: Hub,
}

impl Handler {
    pub fn new(hub: Hub) -> Self {
        Handler { hub }
    }

    /// The answer to `request`; `None` for a notification.
    pub fn handle(&self, request: &Value) -> Option<Value> {
        let id = request.get("id").cloned();
        let valid_id = |v: &Value| v.is_string() || v.is_number();
        let method = request.get("method").and_then(Value::as_str);
        if request.get("jsonrpc").and_then(Value::as_str) != Some("2.0") || id.as_ref().is_some_and(|v| !valid_id(v)) || method.is_none() {
            return Some(error(id.filter(valid_id).unwrap_or(Value::Null), -32600, "Invalid Request"));
        }
        let id = id?;
        let result = match method.unwrap_or_default() {
            "initialize" => Ok(self.initialize(request)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": self.hub.tools_list() })),
            "tools/call" => {
                let params = request.get("params").filter(|p| p.is_object());
                match params.and_then(|p| p.get("name")).and_then(Value::as_str) {
                    None => Err((-32602, "`params.name` must be a string".to_string())),
                    Some(name) => {
                        let args = params.and_then(|p| p.get("arguments")).cloned().unwrap_or_else(|| Value::Object(Map::new()));
                        // A tool that couldn't run is a tool result the AI reads, not a protocol error.
                        Ok(self.hub.call(name, args).unwrap_or_else(|e| json!({"content": [{"type": "text", "text": e}], "isError": true})))
                    }
                }
            }
            "resources/list" => Ok(json!({"resources": []})),
            "prompts/list" => Ok(json!({"prompts": []})),
            m => Err((-32601, format!("unknown method `{m}`"))),
        };
        Some(match result {
            Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": v}),
            Err((code, e)) => error(id, code, &e),
        })
    }

    fn initialize(&self, request: &Value) -> Value {
        let version = request
            .pointer("/params/protocolVersion")
            .and_then(Value::as_str)
            .filter(|v| PROTOCOL_VERSIONS.contains(v))
            .unwrap_or(DEFAULT_PROTOCOL_VERSION);
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "CraftDeck", "version": crate::VERSION },
            "instructions": self.hub.instructions(),
        })
    }
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// `craftdeck agent`: serves until the AI app closes the connection.
pub fn run() -> std::process::ExitCode {
    let Some(dir) = crate::paths::mcp_dir() else {
        eprintln!("craftdeck agent: no settings folder");
        return std::process::ExitCode::FAILURE;
    };
    let handler = Handler::new(Hub::from_dir(&dir));
    match stdio::serve(&handler, std::io::stdin().lock(), std::io::stdout()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("craftdeck agent: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn empty_handler() -> Handler {
        Handler::new(Hub::new(Vec::new(), None, None, Box::new(|_| Err("none".into()))))
    }

    #[test]
    fn tools_are_prefixed_and_unprefixed_per_app() {
        assert_eq!((prefix_of("sketchdeck"), prefix_of("videokit"), prefix_of("motionkit")), ("sketch".into(), "frame".into(), "motion".into()));
        assert_eq!(prefix_of("new-app"), "new_app");
        let t = json!({"name": "open_project", "description": "Open a project.", "inputSchema": {"type": "object", "properties": {"path": {"type": "string"}}}});
        let p = prefix_tool("frame", "FrameDeck", &t).unwrap();
        assert_eq!(p["name"], "frame_open_project");
        assert_eq!(p["description"], "[FrameDeck] Open a project.");
        assert_eq!(p["inputSchema"], t["inputSchema"], "the app's own parameters");
        assert_eq!(prefix_tool("frame", "FrameDeck", &json!({"name": "x"})).unwrap()["inputSchema"], json!({"type": "object"}));
        assert!(prefix_tool("frame", "FrameDeck", &json!({"description": "no name"})).is_none());

        let apps = vec![("sketch".to_string(), vec!["frame_x".to_string()]), ("frame".to_string(), vec!["x".to_string(), "open_project".to_string()])];
        assert_eq!(unprefix("frame_open_project", &apps), Some((1, "open_project")));
        assert_eq!(unprefix("sketch_frame_x", &apps), Some((0, "frame_x")), "only the first prefix is taken off");
        assert_eq!(unprefix("frame_missing", &apps), None);
        assert_eq!(unprefix("motion_x", &apps), None);
        assert_eq!(unprefix("framex", &apps), None);
    }

    #[test]
    fn the_cache_is_used_while_the_program_is_unchanged() {
        let dir = std::env::temp_dir().join(format!("craftdeck-test-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("app-cli.exe");
        std::fs::write(&exe, b"one").unwrap();
        let app = AppEntry { id: "videokit".into(), name: "FrameDeck".into(), command: exe.clone(), args: vec!["mcp".into()] };
        let tools = vec![json!({"name": "a"})];
        write_cache(&dir, &app, Some("notes".into()), &tools);
        let c = read_cache(&dir, &app).unwrap();
        assert_eq!((c.instructions.as_deref(), c.tools), (Some("notes"), tools));
        std::fs::write(&exe, b"updated").unwrap();
        assert!(read_cache(&dir, &app).is_none(), "an updated app is asked again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn requests_are_checked() {
        let h = empty_handler();
        assert_eq!(h.handle(&json!({"id": 1, "method": "ping"})).unwrap()["error"]["code"], -32600);
        assert!(h.handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
        let init = h.handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25"}})).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
        assert_eq!(init["result"]["serverInfo"]["name"], "CraftDeck");
        let init = h.handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "initialize", "params": {"protocolVersion": "1999-01-01"}})).unwrap();
        assert_eq!(init["result"]["protocolVersion"], DEFAULT_PROTOCOL_VERSION);
        let r = h.handle(&json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "frame_x"}})).unwrap();
        assert_eq!(r["result"]["isError"], true);
        assert_eq!(h.handle(&json!({"jsonrpc": "2.0", "id": 4, "method": "nope"})).unwrap()["error"]["code"], -32601);
    }

    // ---- End to end, with fake apps that are real processes ----------------------------------

    /// When set, this test program acts as a tiny app connection (see `fake_app_connection`).
    const FAKE_ENV: &str = "CRAFTDECK_TEST_FAKE_APP";

    /// Not a test: the fake app's connection, when this program is started with [`FAKE_ENV`] set.
    /// It lists two tools, `x` and `echo`, and answers a call with the tool's name, the arguments
    /// and the app name it was started for. Lines that aren't JSON (the test runner's own) are
    /// skipped by the hub.
    #[test]
    fn fake_app_connection() {
        let Ok(app) = std::env::var(FAKE_ENV) else { return };
        use std::io::{BufRead, Write};
        let mut out = std::io::stdout().lock();
        // The test runner has written `test ... ` without ending the line.
        let _ = writeln!(out);
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            let Ok(req) = serde_json::from_str::<Value>(&line) else { continue };
            let Some(id) = req.get("id").cloned() else { continue };
            let result = match req["method"].as_str() {
                Some("initialize") => json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": app}, "instructions": format!("{app} notes")}),
                Some("tools/list") => json!({"tools": [
                    {"name": "x", "description": "Does x.", "inputSchema": {"type": "object"}},
                    {"name": "echo", "description": "Says it back.", "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}}}
                ]}),
                Some("tools/call") => json!({"content": [{"type": "text", "text": format!("{app}:{}:{}", req["params"]["name"].as_str().unwrap_or(""), req["params"]["arguments"])}]}),
                _ => json!({}),
            };
            let _ = writeln!(out, "{}", json!({"jsonrpc": "2.0", "id": id, "result": result}));
            let _ = out.flush();
        }
        std::process::exit(0);
    }

    /// The fake app: this test program, running only `fake_app_connection`.
    pub fn fake_entry(id: &str, name: &str) -> AppEntry {
        let exe = std::env::current_exe().unwrap();
        AppEntry {
            id: id.into(),
            name: name.into(),
            command: exe,
            args: ["hub::tests::fake_app_connection", "--exact", "--nocapture", "--test-threads=1"].map(String::from).to_vec(),
        }
    }

    /// Starts the fake for `app` (the environment variable names the app to it).
    fn fake_connector() -> Box<Connector> {
        Box::new(|app: &AppEntry| {
            let mut cmd = std::process::Command::new(&app.command);
            cmd.args(&app.args).env(FAKE_ENV, &app.name).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
            child::spawn_command(cmd, app)
        })
    }

    #[test]
    fn end_to_end_over_stdio_tools_are_listed_prefixed_and_calls_forwarded() {
        let dir = std::env::temp_dir().join(format!("craftdeck-test-hub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let apps = vec![fake_entry("videokit", "FrameDeck"), fake_entry("motionkit", "MotionDeck")];
        crate::agents::apply_list_in(&dir, true, &apps).unwrap();
        let started = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let connector = {
            let started = Arc::clone(&started);
            let real = fake_connector();
            Box::new(move |app: &AppEntry| {
                started.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                real(app)
            }) as Box<Connector>
        };
        let handler = Handler::new(Hub::new(apps.clone(), Some(dir.clone()), Some(dir.join(CACHE_DIR)), connector));
        let input = [
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        ]
        .map(|v| v.to_string() + "\n")
        .concat();
        let mut out = Vec::new();
        stdio::serve(&handler, input.as_bytes(), &mut out).unwrap();
        let replies: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        let list = replies.iter().find(|r| r["id"] == 2).unwrap();
        let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["frame_x", "frame_echo", "motion_x", "motion_echo"]);
        assert_eq!(list["result"]["tools"][1]["description"], "[FrameDeck] Says it back.");
        assert_eq!(list["result"]["tools"][1]["inputSchema"]["properties"]["text"]["type"], "string");
        assert_eq!(started.load(std::sync::atomic::Ordering::SeqCst), 2, "each app started once to read its tools");

        // Calls go to the right app under the app's own name.
        let call = |id: i64, name: &str| {
            let input = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": {"text": "hi"}}}).to_string() + "\n";
            let mut out = Vec::new();
            stdio::serve(&handler, input.as_bytes(), &mut out).unwrap();
            serde_json::from_slice::<Value>(&out).unwrap()
        };
        assert_eq!(call(3, "frame_echo")["result"]["content"][0]["text"], r#"FrameDeck:echo:{"text":"hi"}"#);
        assert_eq!(call(4, "motion_x")["result"]["content"][0]["text"], r#"MotionDeck:x:{"text":"hi"}"#);
        assert_eq!(call(5, "sketch_x")["result"]["isError"], true, "SketchDeck isn't in this list");
        assert_eq!(started.load(std::sync::atomic::Ordering::SeqCst), 2, "the running connections are used again");

        // A new session lists from the kept lists without starting anything; the first call starts the app.
        let started2 = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let connector = {
            let started = Arc::clone(&started2);
            let real = fake_connector();
            Box::new(move |app: &AppEntry| {
                started.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                real(app)
            }) as Box<Connector>
        };
        let hub = Hub::new(apps.clone(), Some(dir.clone()), Some(dir.join(CACHE_DIR)), connector);
        assert_eq!(hub.tools_list().len(), 4);
        assert!(Handler::new(Hub::new(apps.clone(), Some(dir.clone()), Some(dir.join(CACHE_DIR)), fake_connector())).initialize(&json!({}))["instructions"].as_str().unwrap().contains("FrameDeck notes"));
        assert_eq!(started2.load(std::sync::atomic::Ordering::SeqCst), 0, "listing used the kept lists");
        assert_eq!(hub.call("frame_x", json!({})).unwrap()["content"][0]["text"], "FrameDeck:x:{}");
        assert_eq!(started2.load(std::sync::atomic::Ordering::SeqCst), 1);

        // Switching agents off stops calls and listing.
        crate::agents::apply_list_in(&dir, false, &apps).unwrap();
        assert_eq!(hub.call("frame_x", json!({})).unwrap_err(), SWITCHED_OFF);
        assert!(hub.tools_list().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
