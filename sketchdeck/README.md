# SketchDeck

SketchDeck was called Lumen up to version 1.5. Its program file (`lumen.exe`), settings folder and download names keep the old name, so existing copies keep working. New files are saved as `.sketchdeck`; files saved as `.lumen` still open, and keep their `.lumen` name when saved.

A desktop design app for a team. It runs on Windows, Mac (Apple Silicon) and Linux.

## What it does

- **Design files sorted by brand.** Each file belongs to a brand. Brand names ignore capital letters, so "aptiva" and "APTIVA" are the same brand. The brand list checks for new brands every 5 minutes.
- **Shared team storage.** Files are kept in a private GitHub repo, `Kawaii-Inosuke/lumen-files`, as `Brand/Name.sketchdeck` on `main` (files made before the rename stay `Brand/Name.lumen` and keep working). Each saved version is a commit. A file's images go to a private Backblaze B2 bucket, `lumen-files`, once each and named by their content. So files of any size save, and an image is never uploaded twice. GitHub keeps the rest of the file. A file whose design part alone is over 40 MB goes to the bucket too.
- **No saving by hand.** An open file is uploaded about every 10 seconds to a temporary branch, `lumen-live/…`. A version goes to `main` every 10 minutes and when the file is closed. When SketchDeck closes, it waits for the last upload to finish.
- **Working together.** When someone opens a file another person already has open, they join that person's session and both see each other's changes live. The session runs through a free Cloudflare quick tunnel, which SketchDeck opens and closes by itself. If the first person closes the file, the next person takes over the session.
- **Team password.** Each download includes the team code locked with a team password, so the download alone opens nothing. The first time SketchDeck runs, it asks for the person's name and the team password. After that it remembers both.
- **Installing.** Windows: `Lumen-Setup.exe` installs into any folder on any drive, adds Start menu and desktop icons, and lists SketchDeck in Settings → Apps for uninstalling. Mac: `Lumen.dmg`, drag SketchDeck into Applications. Linux: `Lumen-x86_64.AppImage`, make it executable and run it; it adds itself to the app menu.
- **Updates.** SketchDeck checks this repo's latest Release when it starts and every 6 hours. When a newer version is out, it asks **Update now** or **Later**. Update now downloads the new version, waits for uploads to finish, installs it quietly into the same folder and reopens it. Later asks again at the next start. On Windows the update gives the installer the usual form of the folder (1.1 to 1.3 gave `\\?\D:\…`, which the installer refused; the installer now accepts it, so those versions can update), shows a small "Updating SketchDeck to …" window until SketchDeck opens again, first waits until nothing else runs from SketchDeck's folder (about 15 seconds in all), tries the installer up to three times and keeps its log (`.lumen-update.log` beside `lumen.exe`); if it still can't replace SketchDeck's files, the next start says so instead of offering the same update again.
- **Save problems show.** When a cloud file can't be saved, a red strip on the canvas says why until a save gets through. A long upload shows a "Saving to the cloud…" strip.
- **AI apps can design in it, with or without a client.** When the designer names a client that has a guide (Aptiva, FCC), the AI follows it. Otherwise it designs from the designer's own instructions and uses no client's look. On Home (right side) or in a file's Agent tab, **Connect** links an AI app once: Claude, Claude Code, Codex, Cursor, VS Code, Windsurf or Antigravity. That app then makes and edits designs in the open window, and each turn is one undo step. Everything it needs comes with the installer.
- **Local copies.** Every cloud file that is open is also copied to this computer each time it saves, in `local-copies\<brand>\<name>.sketchdeck` (or `.lumen` for an older file) in SketchDeck's settings folder.
- **Building a website from a design (1.2).** The designer marks pages **Ready for development**, by right-clicking them on the canvas or right-clicking files in Home → Cloud files (Ctrl/Shift+click picks several). **Build website…** asks once per file for a folder, and from then on SketchDeck keeps that folder up to date: a copy of the design file, `assets/<page>/`, `design/<page>/` (pictures at desktop, tablet and phone sizes, plus the design's measurements), `prototype.json` (how pages link) and `BUILD.md` (instructions for the AI). SketchDeck copies a short prompt and opens the AI app the designer picks from those installed: Claude, Codex, Cursor, VS Code, Windsurf or Antigravity. A window says which steps to take in that app. The AI writes the website into `site/`, which SketchDeck never touches. On a built page, **Website → Open website** opens it, and **Check phone, tablet and desktop** shows it at each size. SketchDeck doesn't publish websites.
- **Copy and paste between SketchDeck windows.** Copy puts SketchDeck's own layers on the clipboard, so another SketchDeck window, or SketchDeck after a restart, pastes them exactly: text stays editable, and auto layout, components and styles come along. Other apps get an SVG where text stays text.
- **Your name and About.** The round badge with your initials, at the top right on Home and in every file, holds your name (others see it when you work together; type to change it), **About SketchDeck** with the version, and Preferences.
- **Version number.** **About** shows the app's version, which comes from the release tag.

---

## Maintaining it

### Making a new version

Builds run on GitHub Actions (`.github/workflows/build-lumen.yml`):

```
git tag v1.1
git push origin v1.1
```

That command does three things:
- Builds Windows, Mac and Linux.
- Publishes a Release with `Lumen-Setup.exe`, `Lumen.dmg` and `Lumen-x86_64.AppImage`. It also includes `Lumen-windows.zip`, `Lumen-mac.zip` and `Lumen-linux.tar.gz`. SketchDeck 1.0 updates from these, and Mac and plain Linux copies always do.
- Builds the tag in as the app's version.

SketchDeck apps that are already running offer the update within 6 hours, or the next time they start.

If the Mac build fails or is cancelled, Windows is still released. **Re-run failed jobs** on the Actions page then adds the Mac files to the same Release.

For a test build without a Release, use **Actions → Build SketchDeck → Run workflow**. Those downloads are kept for 7 days. Builds never run on an ordinary push.

### The team code and password

- The build needs one secret, `TEAM_LOCK`. Its value is the locked team code, which starts with `LUMEN2-`.
  - To make it, go to **Preferences → Cloud files → Lock the team code with a team password**.
  - The build refuses any value that isn't a locked code, so an unlocked code can never go into a public download.
- The team code holds the GitHub repo and token, and the Backblaze endpoint, bucket and key.
- To change the password, the GitHub token or the Backblaze key, make a new locked code, replace `TEAM_LOCK`, and tag a new version. Everyone is asked for the password again after they update.
- The Backblaze key can read, list and write in `lumen-files` but can't delete. The bucket keeps every version of a name. Make a new key with the Backblaze command-line tool:
  ```
  b2 key create --bucket lumen-files lumen-app listBuckets,readBuckets,listFiles,readFiles,writeFiles,readBucketEncryption
  ```
  You need to be signed in with the master key first (`b2 account authorize`, then `b2 account clear` afterwards).
- The team password itself is never stored on GitHub. Share it with the team directly.
- The files repo has some temporary branches named `lumen-live/…`. **Never merge them**, even if GitHub offers "Compare & pull request".

### Building on your own computer

Put this repo and `craft-libs` (public, `storytold/craft-libs`) side by side in one folder, then run:

```
cargo build --release -p lumen
```

The app is `target/release/lumen.exe`, or `lumen` on Mac and Linux. To connect it to the team's files, put a `team.key` file next to it that holds the team code.

The GitHub build checks out `craft-libs` at a fixed commit. If you update your local copy, change the `ref:` in the build file to match.

### Never commit

- `team.key`, the GitHub token or the Backblaze key.
- Anything this check finds. It must print nothing before each commit:

```
git grep --cached -l -E "github_pa[t]_|gh[p]_[A-Za-z0-9]{20}|LUMEN[12]-[A-Za-z0-9_-]{40}|AI[z]a[0-9A-Za-z_-]{30}|sk-an[t]-"
```

### What's in the repo

| Folder | What it is |
|---|---|
| `apps/lumen` | The desktop app |
| `crates/` | The app's parts. Cloud files and live work are in `crates/ui-egui/src/cloud*` |
| `canvas-mcp/` | Lets AI apps design in the app |
| `packaging/` | The Windows installer, and `ai-bridge.mjs`, which packs `canvas-mcp/` and `design-copilot/` into the app |
| `brand-agents/` | Turns a brand's material into a `DESIGN.md` the designs follow |
| `design-copilot/` | Scripts that check designs against the brand |
| `.github/workflows/` | The build |
