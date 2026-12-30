# MotionDeck

MotionDeck is the motion graphics app of **CraftDeck**, the agency's internal suite of design
tools (with SketchDeck for design and FrameDeck for video). It is a clean-room motion graphics and
visual effects compositor written in pure Rust: compositions, layers, keyframes and the graph
editor, masks and shapes, text animators, expressions, 3D cameras and lights, over 300 effects
and a render queue. Every action in the app is a command, so an AI agent connected through
CraftDeck can drive it as precisely as a designer can.

MotionDeck is installed, launched and updated by CraftDeck. Designers don't need to set anything up.

## Build and run (developers)

```sh
cargo run --release -p motionkit                          # the desktop app (--demo for the demo project)
cargo run --release -p motionkit -- --control 9877        # plus the JSON-lines control server
cargo run --release -p motionkit-cli -- commands          # list every engine command
cargo run --release -p motionkit-cli -- mcp --headless    # MCP server without a window
```

The executable is still called `motionkit` (`motionkit.exe` on Windows); the window, menus and
About dialog say MotionDeck. The interface is English only.

## Architecture

A layered Cargo workspace:

| Layer | Crates |
|---|---|
| Foundations | `geom`, `color`, `raster`, `path`, `keyframe`, `text`, `project` |
| Media and interchange | `media`, `psd`, `pdf`, `svg`, `lottie`, `aep`, `interchange`, `model` |
| Effects, tracking and segmentation | `effects`, `track`, `segment`, `sam2`, `expr`, `script`, `plugin` |
| Rendering and output | `render`, `gpu`, `export` |
| Engine | `engine`: command registry, session, undo, jobs |
| Front ends | `ui-egui`, `automation` (MCP), `host`, `apps/motionkit`, `apps/motionkit-cli`, `apps/motionkit-web` |

Nothing below the front ends depends on a UI toolkit or OS API.

## Licence and credits

Based on open-source code under MIT OR Apache-2.0.
