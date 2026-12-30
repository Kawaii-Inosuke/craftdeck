//! Where the design-canvas MCP server (`canvas-mcp/src/server.js`) and the open window find each
//! other. Connecting AI apps to SketchDeck is CraftDeck's job now (its AI agents settings); the
//! window only reads the port and token the server keeps, so the server reaches the window that
//! is open instead of opening a second one (`apps/lumen/src/attach.rs`).

use std::path::PathBuf;

use serde_json::Value;

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn home() -> Option<PathBuf> {
    var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

fn parse(text: &str) -> Option<Value> {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// Where the server and the app keep the port and token they talk over (canvas-mcp/src/app.js
/// writes the same file).
pub fn control_file() -> Option<PathBuf> {
    Some(home()?.join(".design-canvas").join("control.json"))
}

/// The port and token in [`control_file`], once the server has written them.
pub fn control_settings() -> Option<(u16, String)> {
    let v = parse(&std::fs::read_to_string(control_file()?).ok()?)?;
    let token = v["token"].as_str().filter(|t| t.len() >= 32)?;
    Some((u16::try_from(v["port"].as_u64()?).ok()?, token.to_string()))
}
