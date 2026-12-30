# dojo_video91

The dojo_video91 libraries in one dependency. An app pins one revision of this crate and turns on features; everything is imported as `dojo_video91::<crate>`.

```toml
[workspace.dependencies]
dojo_video91 = { git = "https://github.com/dojo/dojo-libs", rev = "…" }

# crates/ui-egui/Cargo.toml
dojo_video91 = { workspace = true, features = ["ui", "color-ui", "draw", "imaging", "keymap", "platform-appearance"] }
```

## Always on

`dojo_video91::theme`, `dojo_video91::i18n`, `dojo_video91::host`.

## Features

- One feature per crate, named after the crate without `dojo_video91-`: `color-ui` turns on `dojo-color-ui` and re-exports it as `dojo_video91::color_ui`.
- `gpu-yuv` enables the GPU YUV provider through `dojo_video91::gpu_yuv`.
- `ui` turns on `dojo-ui` (`dojo_video91::ui`), re-exports `egui` (`dojo_video91::egui`, the egui the library is built with) and forwards `ui` to every enabled crate.
- `screen-testing` implies `ui` and forwards to every enabled crate.
- `js` enables browser time and locale in `dojo-host`, `dojo-i18n` and, if selected, `dojo-platform`. Browser applications can enable it directly or through `platform-browser`. Without it, the base facade and `platform` can run on `wasm32-unknown-unknown` with no JavaScript. Elapsed time is zero and the defaults are English and UTC. Additional features such as `ui` may enable JavaScript themselves.
- Each crate feature is forwarded as `<crate>-<feature>` (`platform-appearance`, `text-find`, `ui-window-frame`).
- A crate whose `ui` needs another family's `ui` turns that family's feature on (`draw` turns on `color-ui`).

The `[features]` table in `Cargo.toml` is written by `tests/features.rs` from the member crates' manifests. After changing a member's features or adding a crate, run `UPDATE_FACADE=1 cargo test -p dojo_video91 -- integration::features` and commit the result. A comment on a feature line marks a crate that does not build for `wasm32-unknown-unknown`.

Reached through other crates, not named in the facade: the six library crates (`dojo-ui-contract` to `dojo-ui-shell`), `dojo-ui-macros` and `dojo-behavior` through `dojo-ui`, and `dojo-win32` through `dojo-window`.

Not in the facade, because they are tools or test harnesses: `dojo-ui-gallery`, `story-render`, `feature-root` (the features local builds resolve with), `dojo-ui-bench`, `dojo-ui-test-kit`, `dojo-fonts-build` (a build-script helper), `dojo-design-lint`, `dojo-plate-test`, `dojo-media-testkit`, `dojo-render-parity`.

## Family dependencies

`tests/families.rs` fails when one family crate's `ui` depends on another family crate's `ui`. `dojo-color-ui` is the base family that any family may use.

## egui fork

`dojo_video91::egui_fork::{GIT, REV}` name the egui fork the library is built with, and `check_lockfile(lock)` checks that an app's `Cargo.lock` takes every egui package from it. `WINIT_GIT` and `WINIT_REV` name the winit fork that this egui revision needs (its egui-winit calls `with_tool_window`, and on X11 `with_skip_taskbar`), and `check_lockfile` also checks that winit comes from it. An app's xtask calls it in its `ci` and `check` commands. The app's workspace must also patch egui and winit to these forks, since `[patch]` applies only at the workspace root. An app that moves its egui pin without moving its winit pin fails to compile on Windows and X11. For the same reason it patches skrifa to `vendor/skrifa` with `skrifa = { git = "https://github.com/dojo/dojo-libs", rev = "<rev>" }` at its dojo-libs `rev`: epaint draws hinted text with skrifa 0.44, and without the entry the first draw of a tall narrow letter in a face without hinting instructions can fail to return.
