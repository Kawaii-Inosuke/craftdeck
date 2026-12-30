#!/usr/bin/env bash
# Makes CraftDeck.pkg, the one Mac installer for CraftDeck, SketchDeck, FrameDeck and MotionDeck.
#
#   packaging/mac/build-pkg.sh <version> <folder with the four .app bundles> <out .pkg>
#
# The folder holds CraftDeck.app, SketchDeck.app, FrameDeck.app and MotionDeck.app (make-app.sh
# makes them). Each becomes a component package installed into /Applications, then productbuild
# joins them into one installer titled "CraftDeck". The packages are not signed (no Apple
# Developer ID yet): the first time, the person right-clicks CraftDeck.pkg and chooses Open.
#
# Bundles are not relocatable (BundleIsRelocatable=false): macOS Installer would otherwise look for
# an app with the same bundle id anywhere on the disk and update that copy instead, so an update
# always replaces /Applications/<App>.app in place. Version checking is off, so running this
# installer always installs its own versions.
#
# Runs on a Mac (GitHub's macOS runner): it needs pkgbuild, productbuild and PlistBuddy.
#
# Environment:
#   HOST_ARCHS  the Mac processors the apps are built for (default arm64: Apple Silicon).
set -euo pipefail

die() { echo "error: $*" >&2; exit 1; }

[[ $# -eq 3 ]] || die "usage: $0 <version> <folder with the .app bundles> <out .pkg>"
VERSION="$1"
APPS_DIR="$(cd "$2" && pwd)"
OUT_PKG="$3"
SHORT_VERSION="${VERSION%%-*}"
HOST_ARCHS="${HOST_ARCHS:-arm64}"

# The bundles in install order; each one's id is com.ninetyoneninjas.<lower-case name>.
APPS=(CraftDeck SketchDeck FrameDeck MotionDeck)
for app in "${APPS[@]}"; do
  [[ -d "$APPS_DIR/$app.app" ]] || die "$APPS_DIR/$app.app is missing (packaging/mac/make-app.sh makes it)"
done

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/packages"

pkg_ids=()
for app in "${APPS[@]}"; do
  lower="$(printf '%s' "$app" | tr '[:upper:]' '[:lower:]')"
  id="com.ninetyoneninjas.$lower.pkg"
  root="$WORK/root-$lower"
  mkdir -p "$root"
  ditto "$APPS_DIR/$app.app" "$root/$app.app"

  # The component list pkgbuild proposes, with relocation and version checking turned off.
  plist="$WORK/$lower-component.plist"
  pkgbuild --analyze --root "$root" "$plist"
  /usr/libexec/PlistBuddy -c "Print :0" "$plist" >/dev/null 2>&1 || die "pkgbuild found no app bundle in $root"
  i=0
  while /usr/libexec/PlistBuddy -c "Print :$i" "$plist" >/dev/null 2>&1; do
    /usr/libexec/PlistBuddy -c "Set :$i:BundleIsRelocatable false" "$plist"
    /usr/libexec/PlistBuddy -c "Set :$i:BundleIsVersionChecked false" "$plist"
    /usr/libexec/PlistBuddy -c "Set :$i:BundleOverwriteAction upgrade" "$plist"
    i=$((i + 1))
  done

  pkgbuild --root "$root" --component-plist "$plist" --identifier "$id" --version "$SHORT_VERSION" \
    --install-location /Applications "$WORK/packages/$app.pkg"
  pkg_ids+=("$id")
done

# One installer, no choices to make: all four apps go in.
DIST="$WORK/distribution.xml"
{
  cat <<XML
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
  <title>CraftDeck</title>
  <organization>com.ninetyoneninjas</organization>
  <options customize="never" require-scripts="false" rootVolumeOnly="true" hostArchitectures="$HOST_ARCHS"/>
  <domains enable_localSystem="true" enable_currentUserHome="false" enable_anywhere="false"/>
  <allowed-os-versions>
    <os-version min="11.0"/>
  </allowed-os-versions>
  <choices-outline>
    <line choice="default">
XML
  for app in "${APPS[@]}"; do
    lower="$(printf '%s' "$app" | tr '[:upper:]' '[:lower:]')"
    echo "      <line choice=\"$lower\"/>"
  done
  cat <<XML
    </line>
  </choices-outline>
  <choice id="default"/>
XML
  for i in "${!APPS[@]}"; do
    app="${APPS[$i]}"
    lower="$(printf '%s' "$app" | tr '[:upper:]' '[:lower:]')"
    echo "  <choice id=\"$lower\" visible=\"false\" title=\"$app\"><pkg-ref id=\"${pkg_ids[$i]}\"/></choice>"
    echo "  <pkg-ref id=\"${pkg_ids[$i]}\" version=\"$SHORT_VERSION\" onConclusion=\"none\">$app.pkg</pkg-ref>"
  done
  echo "</installer-gui-script>"
} >"$DIST"
xmllint --noout "$DIST"

mkdir -p "$(dirname "$OUT_PKG")"
productbuild --distribution "$DIST" --package-path "$WORK/packages" --version "$SHORT_VERSION" "$OUT_PKG"

echo "==> $OUT_PKG ($(du -h "$OUT_PKG" | cut -f1))"
