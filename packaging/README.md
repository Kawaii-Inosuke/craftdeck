# CraftDeck installers

One installer puts all four apps on the computer: CraftDeck, SketchDeck, FrameDeck and MotionDeck.

| | File | Made by |
|---|---|---|
| Windows | `CraftDeck-Setup.exe` | `windows/craftdeck.iss` (Inno Setup 6.7.4) |
| Mac | `CraftDeck.pkg` | `mac/make-app.sh` (one per app), then `mac/build-pkg.sh` |

The apps' own installers (`sketchdeck/packaging/windows/lumen.iss`, the FrameDeck and MotionDeck
WiX/DMG scripts) are not used for CraftDeck releases.

## Windows

```
ISCC.exe /DAppVersion=1.2 /DSourceDir=<folder> /O<out folder> packaging\windows\craftdeck.iss
```

`<folder>` holds one subfolder per app, exactly as installed:

```
CraftDeck\craftdeck.exe
SketchDeck\lumen.exe  team.key (optional)  tools\cloudflared.exe (optional)  ai\ (ai-bridge.mjs output)
FrameDeck\videokit.exe  videokit-cli.exe  NOTICE, OFL-*.txt (when there are any)
MotionDeck\motionkit.exe  motionkit-cli.exe  NOTICE (when there is one)
```

What it does:

- Installs for the person only (no admin password) into a folder they choose, on any drive.
  Default: `%LOCALAPPDATA%\Programs\CraftDeck`. Folders they can't write to are refused, because
  CraftDeck updates the apps by running the installer again.
- Start menu: CraftDeck, SketchDeck, FrameDeck, MotionDeck. Desktop: CraftDeck (ticked by default).
- File types (ticked by default, this person only): `.sketchdeck` → SketchDeck, `.framedeck` →
  FrameDeck, `.motiondeck` → MotionDeck. Files saved by older versions keep opening in the same
  apps: `.lumen` → SketchDeck, `.fcproj` → FrameDeck, `.ecproj` / `.ecprojx` → MotionDeck.
- One "CraftDeck" entry in Settings › Apps. Uninstalling removes the programs only; documents and
  settings stay.
- Updates: CraftDeck downloads `CraftDeck-Setup.exe` from the public `Kawaii-Inosuke/craftdeck-releases`,
  checks it against `SHA256SUMS.txt`, closes itself and runs
  `CraftDeck-Setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /RESTARTCRAFTDECK /DIR="<installed folder>"`.
  `/RESTARTCRAFTDECK` opens CraftDeck again at the end. It waits for the apps to
  close, closes the `-cli` helpers and the tunnel tool, never touches SketchDeck's running AI
  runtime (`ai\runtime-<n>`), and keeps the person's choices (tasks).
- An old SketchDeck 1.x (its own installer) is uninstalled silently after a successful install.
  Its settings in `%APPDATA%\Lumen` stay, and the new SketchDeck uses them.

Switches for testing on a developer's machine only:

| Switch | Effect |
|---|---|
| `/DNoAI` | no SketchDeck `ai\` folder needed (SketchDeck's AI agents won't work) |
| `/DAllowMissingHelpers` | `videokit-cli.exe` / `motionkit-cli.exe` may be missing |
| `/DNoOldSketchDeckRemoval` | leave an old SketchDeck 1.x installed |
| `/DStartMenu="{autoprograms}\CraftDeck test"` | Start menu shortcuts in a test folder, so the real SketchDeck shortcut is never replaced |

The real build uses none of them; without the AI folder or a `-cli` helper it stops with an error.
A `portable.txt` / `Motion.portable` / `portable` marker in the source folder also stops it (the
apps would keep their settings beside the program).

## Mac

```
packaging/mac/make-app.sh craftdeck  1.2 out/apps
SKETCH_AI_DIR=ai-bridge SKETCH_TOOLS_DIR=cf TEAM_KEY_FILE=team.key \
packaging/mac/make-app.sh sketchdeck 1.2 out/apps
packaging/mac/make-app.sh framedeck  1.2 out/apps
packaging/mac/make-app.sh motiondeck 1.2 out/apps
packaging/mac/build-pkg.sh 1.2 out/apps out/CraftDeck.pkg
```

- Binaries are read from `<app>/target/aarch64-apple-darwin/release` (set `TARGET` or `BIN_DIR`
  otherwise).
- Bundles: `CraftDeck.app` (`craftdeck`), `SketchDeck.app` (`lumen`), `FrameDeck.app` (`videokit` +
  `videokit-cli`), `MotionDeck.app` (`motionkit` + `motionkit-cli`), all in `/Applications`, bundle ids
  `com.ninetyoneninjas.<app>`, signed ad hoc. SketchDeck's AI connection is in
  `Contents/Resources/ai`, its `tools/` and `team.key` in `Contents/MacOS`.
- `CraftDeck.pkg` is unsigned. Installing into `/Applications` asks for the Mac's password, as any
  installer does. Bundles are not relocatable, so an update replaces them in place.
