#!/usr/bin/env bash
# Builds one Mac app bundle for CraftDeck.pkg from binaries that are already built.
#
#   packaging/mac/make-app.sh <craftdeck|sketchdeck|framedeck|motiondeck> <version> <out folder>
#
# Makes <out folder>/<App>.app (CraftDeck.app, SketchDeck.app, FrameDeck.app, MotionDeck.app):
#   Contents/MacOS/<exe>          craftdeck, lumen, videokit (+ videokit-cli), motionkit (+ motionkit-cli).
#                                 CraftDeck finds each app at /Applications/<App>.app/Contents/MacOS/<exe>
#                                 and its AI helper (-cli) beside it (src/apps.rs, src/agents.rs).
#   Contents/Resources/<App>.icns the icon
#   Contents/Info.plist           name, bundle id com.ninetyoneninjas.<app>, version, file types
# and signs it ad hoc (free; Apple Silicon only starts signed code).
#
# Runs on a Mac (GitHub's macOS runner): it needs sips, iconutil, PlistBuddy, plutil and codesign.
#
# Environment:
#   TARGET            Rust target the binaries were built for (default aarch64-apple-darwin). They are
#                     read from <app folder>/target/$TARGET/release, else <app folder>/target/release.
#   BIN_DIR           read the binaries from this folder instead.
#   SKETCH_AI_DIR     SketchDeck: the folder sketchdeck/packaging/ai-bridge.mjs made (--out); it becomes
#                     Contents/Resources/ai. Required, unless NO_AI=1 (local tests only).
#   SKETCH_TOOLS_DIR  SketchDeck: a folder whose files go to Contents/MacOS/tools (cloudflared). Optional.
#   TEAM_KEY_FILE     SketchDeck: the locked team code, copied to Contents/MacOS/team.key. Optional.
#   BUILD_SHA         recorded in FrameDeck's and MotionDeck's Info.plist (default $GITHUB_SHA).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

die() { echo "error: $*" >&2; exit 1; }

[[ $# -eq 3 ]] || die "usage: $0 <craftdeck|sketchdeck|framedeck|motiondeck> <version> <out folder>"
APP_ID="$1"
VERSION="$2"
OUT="$3"
# macOS wants a numeric version (1.2 or 1.2.3): anything after a '-' is dropped there.
SHORT_VERSION="${VERSION%%-*}"
[[ "$SHORT_VERSION" =~ ^[0-9]+(\.[0-9]+){0,2}$ ]] || die "version '$VERSION' must start with a number like 1.2"

# What each app is: its folder in the repo, name, executables, icon and Info.plist template.
#   TEMPLATE       the app's own Info.plist template (file types, microphone text, ...), or none
#   TEMPLATE_NAME  the name the template gives its executable and icon (replaced here)
#   ICNS / PNG     a ready .icns, or a square PNG to make one from. All four use a ready .icns, which
#                  tools/make-assets.ps1 copies from CraftDeck logo/final/hd/mac/
TEMPLATE="" TEMPLATE_NAME="" ICNS="" PNG="" CATEGORY="public.app-category.graphics-design"
case "$APP_ID" in
  craftdeck)
    SRC="$ROOT"; NAME=CraftDeck; EXES=(craftdeck)
    # The logo's Mac icon (Apple's grid; tools/make-assets.ps1 copies it from the HD logos).
    ICNS="$ROOT/assets/craftdeck.icns"
    CATEGORY="public.app-category.productivity" ;;
  sketchdeck)
    SRC="$ROOT/sketchdeck"; NAME=SketchDeck; EXES=(lumen)
    ICNS="$SRC/assets/app-icon/lumen.icns" ;;
  framedeck)
    SRC="$ROOT/framedeck"; NAME=FrameDeck; EXES=(videokit videokit-cli)
    TEMPLATE="$SRC/packaging/macos/Info.plist.in"; TEMPLATE_NAME=Video
    ICNS="$SRC/assets/app-icon/videokit.icns"
    CATEGORY="public.app-category.video" ;;
  motiondeck)
    SRC="$ROOT/motiondeck"; NAME=MotionDeck; EXES=(motionkit motionkit-cli)
    TEMPLATE="$SRC/packaging/macos/Info.plist.in"; TEMPLATE_NAME=Motion
    ICNS="$SRC/assets/app-icon/motionkit.icns" ;;
  *) die "unknown app '$APP_ID' (craftdeck, sketchdeck, framedeck or motiondeck)" ;;
esac
BUNDLE_ID="com.ninetyoneninjas.$APP_ID"
MAIN_EXE="${EXES[0]}"

TARGET="${TARGET:-aarch64-apple-darwin}"
if [[ -z "${BIN_DIR:-}" ]]; then
  BIN_DIR="$SRC/target/$TARGET/release"
  [[ -d "$BIN_DIR" ]] || BIN_DIR="$SRC/target/release"
fi
for exe in "${EXES[@]}"; do
  [[ -f "$BIN_DIR/$exe" ]] || die "$NAME: $BIN_DIR/$exe is missing (build it first)"
done

mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
APP="$OUT/$NAME.app"
echo "==> $APP ($BUNDLE_ID $VERSION) from $BIN_DIR"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# ---- programs ----------------------------------------------------------------------------------
for exe in "${EXES[@]}"; do
  cp "$BIN_DIR/$exe" "$APP/Contents/MacOS/$exe"
  chmod 755 "$APP/Contents/MacOS/$exe"
  echo "    $exe: $(lipo -archs "$APP/Contents/MacOS/$exe" 2>/dev/null || file -b "$APP/Contents/MacOS/$exe")"
done
# Licence notices, when the app has them.
for f in NOTICE LICENSE LICENSE-MIT LICENSE-APACHE; do
  if [[ -f "$SRC/$f" ]]; then cp "$SRC/$f" "$APP/Contents/Resources/"; fi
done
# Licences of the fonts built into the app (assets/fonts/OFL-<family>.txt, e.g. FrameDeck's Inter).
for f in "$SRC"/assets/fonts/OFL-*.txt; do
  if [[ -f "$f" ]]; then cp "$f" "$APP/Contents/Resources/"; fi
done

# ---- SketchDeck's extras: the AI connection, the tunnel tool and the team code -----------------
# Same places as the SketchDeck 1.x Mac build (the old build-lumen.yml): SketchDeck looks for
# tools/ and team.key beside its program, CraftDeck for the AI connection in Contents/Resources/ai.
if [[ "$APP_ID" = sketchdeck ]]; then
  if [[ -n "${SKETCH_AI_DIR:-}" ]]; then
    [[ -f "$SKETCH_AI_DIR/canvas-mcp/src/server.js" ]] || die "SKETCH_AI_DIR ($SKETCH_AI_DIR) has no canvas-mcp/src/server.js"
    ditto "$SKETCH_AI_DIR" "$APP/Contents/Resources/ai"
  elif [[ "${NO_AI:-0}" != 1 ]]; then
    die "SketchDeck needs SKETCH_AI_DIR (the folder sketchdeck/packaging/ai-bridge.mjs made)"
  fi
  if [[ -n "${SKETCH_TOOLS_DIR:-}" ]]; then
    mkdir -p "$APP/Contents/MacOS/tools"
    ditto "$SKETCH_TOOLS_DIR" "$APP/Contents/MacOS/tools"
    chmod 755 "$APP/Contents/MacOS/tools/"* 2>/dev/null || true
  fi
  if [[ -n "${TEAM_KEY_FILE:-}" ]] && [[ -s "$TEAM_KEY_FILE" ]]; then
    tr -d '[:space:]' <"$TEAM_KEY_FILE" >"$APP/Contents/MacOS/team.key"
  fi
fi

# ---- icon --------------------------------------------------------------------------------------
if [[ -n "$ICNS" ]]; then
  cp "$ICNS" "$APP/Contents/Resources/$NAME.icns"
else
  [[ -f "$PNG" ]] || die "$NAME: icon $PNG is missing"
  have="$(sips -g pixelWidth "$PNG" | awk '/pixelWidth/ {print $2}')"
  ICONSET="$WORK/icon.iconset"
  mkdir -p "$ICONSET"
  # Each size the source is big enough for (iconutil takes a partial set).
  for s in 16 32 128 256 512; do
    if (( s <= have )); then sips -z "$s" "$s" "$PNG" --out "$ICONSET/icon_${s}x${s}.png" >/dev/null; fi
    d=$((s * 2))
    if (( d <= have )); then sips -z "$d" "$d" "$PNG" --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null; fi
  done
  iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/$NAME.icns"
fi

# ---- Info.plist --------------------------------------------------------------------------------
PLIST="$APP/Contents/Info.plist"
if [[ -n "$TEMPLATE" ]]; then
  # The app's own template keeps its file types and other keys; its executable and icon name
  # (<string>Video</string> / <string>Motion</string>) become the bundle's.
  sed -e "s/@VERSION@/$VERSION/g" -e "s/@SHORT_VERSION@/$SHORT_VERSION/g" \
    -e "s/@BUILD_SHA@/${BUILD_SHA:-${GITHUB_SHA:-unknown}}/g" \
    -e "s#<string>$TEMPLATE_NAME</string>#<string>$NAME</string>#g" \
    "$TEMPLATE" >"$PLIST"
else
  cat >"$PLIST" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleSignature</key>
  <string>????</string>
  <key>NSRequiresAquaSystemAppearance</key>
  <false/>
</dict>
</plist>
PLIST
fi

pb() { /usr/libexec/PlistBuddy -c "$1" "$PLIST" >/dev/null; }
# Set a key, adding it when the plist doesn't have it yet.
put() { # key type value
  pb "Delete :$1" 2>/dev/null || true
  pb "Add :$1 $2 $3"
}
put CFBundleName string "$NAME"
put CFBundleDisplayName string "$NAME"
put CFBundleIdentifier string "$BUNDLE_ID"
put CFBundleExecutable string "$MAIN_EXE"
put CFBundleIconFile string "$NAME"
put CFBundlePackageType string APPL
put CFBundleShortVersionString string "$SHORT_VERSION"
put CFBundleVersion string "$SHORT_VERSION"
put LSMinimumSystemVersion string 11.0
put LSApplicationCategoryType string "$CATEGORY"
put NSHighResolutionCapable bool true
# A normal app with a Dock icon and menu bar (not a menu-bar-only helper).
put LSUIElement bool false
# English only.
put CFBundleLocalizations array
pb "Add :CFBundleLocalizations:0 string en"

if [[ "$APP_ID" = sketchdeck ]]; then
  # SketchDeck opens .sketchdeck files (and the older .lumen ones) from Finder
  # (apps/lumen/src/apple_events.rs).
  pb "Delete :CFBundleDocumentTypes" 2>/dev/null || true
  pb "Delete :UTExportedTypeDeclarations" 2>/dev/null || true
  cat >"$WORK/types.plist" <<'TYPES'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key>
      <string>SketchDeck Design</string>
      <key>CFBundleTypeRole</key>
      <string>Editor</string>
      <key>LSHandlerRank</key>
      <string>Owner</string>
      <key>CFBundleTypeIconFile</key>
      <string>SketchDeck</string>
      <key>LSItemContentTypes</key>
      <array><string>com.ninetyoneninjas.sketchdeck.design</string></array>
    </dict>
  </array>
  <key>UTExportedTypeDeclarations</key>
  <array>
    <dict>
      <key>UTTypeIdentifier</key>
      <string>com.ninetyoneninjas.sketchdeck.design</string>
      <key>UTTypeDescription</key>
      <string>SketchDeck Design</string>
      <key>UTTypeConformsTo</key>
      <array><string>public.data</string></array>
      <key>UTTypeIconFile</key>
      <string>SketchDeck</string>
      <key>UTTypeTagSpecification</key>
      <dict>
        <key>public.filename-extension</key>
        <array><string>sketchdeck</string><string>lumen</string></array>
      </dict>
    </dict>
  </array>
</dict>
</plist>
TYPES
  pb "Merge $WORK/types.plist"
fi

plutil -lint "$PLIST"
printf 'APPL????' >"$APP/Contents/PkgInfo"

# ---- sign (ad hoc) -----------------------------------------------------------------------------
# Finder data and other extended attributes make codesign fail ("detritus not allowed").
xattr -cr "$APP"
codesign --force --deep -s - "$APP"
# A warning only: SketchDeck's AI runtime (Contents/Resources/ai) holds code signed by its makers,
# which the 1.x builds shipped the same way.
codesign --verify --deep --strict "$APP" || echo "warning: codesign --verify reported the above for $NAME.app" >&2
echo "==> $APP ready"
