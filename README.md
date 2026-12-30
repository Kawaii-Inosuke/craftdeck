# CraftDeck

A small window that opens the 91Ninjas design apps: **SketchDeck** (design), **FrameDeck**
(video) and **MotionDeck** (motion). It also holds the AI agents switch, a few settings, and the
installed version of each app.

## Where it looks for the apps

Apps are installed side by side:

```
%LOCALAPPDATA%\Programs\CraftDeck\   (just for you)   or   C:\Program Files\CraftDeck\   (everyone)
    CraftDeck\craftdeck.exe
    SketchDeck\lumen.exe
    FrameDeck\videokit.exe
    MotionDeck\motionkit.exe
```

CraftDeck first looks in the folders beside its own folder, then in the two install folders.
For testing on a developer machine only, a `craftdeck-dev.toml` next to `craftdeck.exe` can give
exact paths (never ship this file):

```toml
[apps]
sketchdeck = 'D:\path\to\lumen.exe'
videokit = 'D:\path\to\videokit.exe'
motionkit = 'D:\path\to\motionkit.exe'
```

## What it saves

- Settings: `%APPDATA%\CraftDeck\settings.json` (theme, start with Windows, AI agents).
- Start with Windows: the `CraftDeck` value under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, only when the switch is flipped.
- AI agents switch (on by default), in `%LOCALAPPDATA%\CraftDeck\`:
  - `mcp\apps.json`: the apps agents may use and how to start each one's agent helper
    (FrameDeck `videokit-cli mcp`, MotionDeck `motionkit-cli mcp`, SketchDeck its bundled Node
    add-on `ai\runtime-*\node.exe ai\canvas-mcp\src\server.js`). Removed when off.
    `CRAFTDECK_MCP_DIR` names another folder.
  - `flags.toml`: `AI-MCP = true` while on, `false` when off; other flags are kept.
    `CRAFTDECK_FLAGS_FILE` names another file.
  - `mcp\tools-cache\<app>.json`: each app's tool list, so AI apps can list tools without
    starting every app.

## The AI connection

`craftdeck.exe agent` is one connection for all three apps that AI apps (Claude, Cursor, ...)
start themselves. It offers every app's own tools under the app's prefix: `sketch_…`
(SketchDeck), `frame_…` (FrameDeck), `motion_…` (MotionDeck), and passes each call to that app's
own helper, which opens the app if it is closed (`src/hub`).

CraftDeck adds it to the AI apps as an entry named `CraftDeck`:
`{"command": "<path>\\craftdeck.exe", "args": ["agent"]}`. Claude and Claude Code are connected
on the first run and whenever the switch is turned on; other AI apps found on the computer
(Codex, Cursor, VS Code, Windsurf, Antigravity) show in the list with a Connect button. Turning
the switch off takes the entry out of every AI app. Connecting also takes out SketchDeck's old
`design-canvas` entry. A `.bak` copy of each AI app's settings file is kept (`src/assistants.rs`).

### Testing without touching real settings

Set `CRAFTDECK_HOME_OVERRIDE` to an empty folder: every per-person folder (home, AppData) moves
inside it, programs are looked for only there, Claude Code's command is written to
`claude-code-commands.log` instead of run, and nothing is written to the registry.

## Build

Rust 1.95 or newer. On a slow machine keep the job count low:

```
cargo build --release -j 2
cargo test --release -j 2
```

The exe is `target\release\craftdeck.exe`. The icons in `assets\` are made from the artwork in
`CraftDeck logo\final` by `tools\make-assets.ps1` (run again only when the artwork changes).

## Code from elsewhere

`src/hub/child.rs` and `src/hub/stdio.rs` come from craft-ai-integrations (MIT OR Apache-2.0),
see `vendor/craft-ai-integrations`.

## Font

Manrope (`assets\fonts`), SIL Open Font License 1.1, see `assets\fonts\OFL-Manrope.txt`.
