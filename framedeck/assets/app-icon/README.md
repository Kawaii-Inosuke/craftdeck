# FrameDeck app icon

A black clapperboard with a blue play button, on a cream rounded square: CraftDeck's app icon for FrameDeck, by 91Ninjas. Every file here is
made by `tools/make-assets.ps1` at the top of the CraftDeck repo, from the HD logos in
`CraftDeck logo/final/hd/` (2048 px PNG, Mac 1024 px PNG, .ico, .icns). Don't edit them by hand: change the artwork
and run that script again. (`packaging/icons.sh` here is the old way and is not used.)


| File | What |
|---|---|
| `videokit.ico` | Windows icon, 16-256 px, embedded in `videokit.exe` by `apps/videokit/build.rs` |
| `videokit.icns` | Mac bundle icon (Apple's grid, margin and shadow); CraftDeck's `packaging/mac/make-app.sh` copies it into `FrameDeck.app` |
| `videokit-macos-512.png` | the Dock icon while the app runs on a Mac |
| `videokit-1024.png` | the icon at 1024 px |
| `videokit.svg`, `videokit-small.svg` | SVGs that hold the 512 / 256 px PNG |
| `hicolor/<size>/apps/com.ninetyoneninjas.framedeck.png`, `hicolor/scalable/…svg` | the window icon and the Linux icon theme |
| `videokit-nightly*` | the same picture for the Nightly channel (not built for CraftDeck) |

The web app's `apps/videokit-web/web/favicon.png` is made by the same script.
