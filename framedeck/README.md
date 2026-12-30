# FrameDeck

FrameDeck is the video editor of **CraftDeck**, the agency's internal suite of design tools
(with SketchDeck for design and MotionDeck for motion graphics). It is a non-linear video editor
written in Rust: familiar panels, workspaces, tools and shortcuts for editing, colour, effects,
titles, captions, audio mixing and export. Every action in the app is a command, so an AI agent
connected through CraftDeck can drive it as precisely as a designer can.

FrameDeck is installed, launched and updated by CraftDeck. Designers don't need to set anything up.

## Build and run (developers)

```sh
cargo run --release -p videokit                           # the desktop app (--demo for the demo project)
cargo run --release -p videokit -- --control 9886         # plus the JSON-lines control server
cargo run --release -p videokit-cli -- commands           # list every engine command
cargo run --release -p videokit-cli -- mcp --headless     # MCP server without a window
```

The executable is still called `videokit` (`videokit.exe` on Windows); the window, menus and
About dialog say FrameDeck. The interface is English only.

## Architecture

A layered Cargo workspace:

| Layer | Crates |
|---|---|
| Codecs and containers | `h264`, `hevc`, `vp9`, `prores`, `aac`, `opus`, `isobmff`, `matroska`, `avi`, `bitstream` |
| Foundations | `time`, `geom`, `color`, `frame`, `media`, `text`, `project`, `audio-dsp` |
| Editing and interchange | `edit`, `codecs`, `captions`, `format` (project files), `interchange` |
| Rendering and output | `render`, `gpu`, `export` |
| Engine | `engine`: command registry, session, undo, jobs |
| Front ends | `ui-egui`, `automation` (MCP), `apps/videokit`, `apps/videokit-cli` |
| Test support | `testkit` (ffmpeg oracles, fixtures), `golden` (golden-image tests) |

Nothing below the front ends depends on a UI toolkit or OS API.

## Licence and credits

Based on open-source code under MIT OR Apache-2.0.
