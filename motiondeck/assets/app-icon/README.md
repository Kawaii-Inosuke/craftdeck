# MotionDeck app icon

A yellow and a black square with an orbit, on a cream rounded square: CraftDeck's app icon for MotionDeck, by 91Ninjas. Every file here is
made by `tools/make-assets.ps1` at the top of the CraftDeck repo, from the HD logos in
`CraftDeck logo/final/hd/` (2048 px PNG, Mac 1024 px PNG, .ico, .icns). Don't edit them by hand: change the artwork
and run that script again. (`packaging/icons.sh` here is the old way and is not used.)


| File | What |
|---|---|
| `motionkit.ico` | Windows icon, 16-256 px, embedded in `motionkit.exe` by `apps/motionkit/build.rs` |
| `motionkit.icns` | Mac bundle icon (Apple's grid, margin and shadow); CraftDeck's `packaging/mac/make-app.sh` copies it into `MotionDeck.app` |
| `motionkit-macos-512.png` | the Dock icon while the app runs on a Mac |
| `motionkit-1024.png` | the icon at 1024 px |
| `motionkit.svg`, `motionkit-small.svg` | SVGs that hold the 512 / 256 px PNG |
| `hicolor/<size>/apps/com.ninetyoneninjas.motiondeck.png`, `hicolor/scalable/…svg` | the window icon and the Linux icon theme |
| `motionkit-nightly*` | the same picture for the Nightly channel (not built for CraftDeck) |

The web app's `apps/motionkit-web/web/favicon.svg` is made by the same script.
