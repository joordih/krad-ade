#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

export MACOSX_DEPLOYMENT_TARGET=13.0
export CEF_PATH="${CEF_PATH:-$PWD/cef}"
IDENTITY="${KRAD_SIGN_IDENTITY:--}"
NAME="krad-artifact-engine"
IDENTIFIER="dev.krad.artifact-engine"
FRAMEWORK="Chromium Embedded Framework.framework"
HELPERS=("" " (GPU)" " (Renderer)" " (Plugin)" " (Alerts)" " (Aperitif)" " (Aperitif Renderer)")
DIST="dist"
APP="$DIST/Krad Artifact Engine.app"

write_plist() {
  local bundle="$1" name="$2" identifier="$3"
  cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundleIdentifier</key><string>$identifier</string>
  <key>CFBundleExecutable</key><string>$name</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>CFBundleShortVersionString</key><string>1</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>LSUIElement</key><string>1</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
}

cargo build --release --bins
BUILT="target/release"
CEF_DIR="$("$BUILT/$NAME" --print-cef-dir)"

rm -rf "$APP"
FRAMEWORKS="$APP/Contents/Frameworks"
mkdir -p "$APP/Contents/MacOS" "$FRAMEWORKS"
cp "$BUILT/$NAME" "$APP/Contents/MacOS/"
write_plist "$APP" "$NAME" "$IDENTIFIER"

cp -Rc "$CEF_DIR/$FRAMEWORK" "$FRAMEWORKS/$FRAMEWORK"
rm -f "$FRAMEWORKS/$FRAMEWORK/Libraries/libvk_swiftshader.dylib" \
  "$FRAMEWORKS/$FRAMEWORK/Libraries/vk_swiftshader_icd.json"
find "$FRAMEWORKS/$FRAMEWORK/Resources" -maxdepth 1 -name '*.lproj' ! -name 'en.lproj' \
  -exec rm -rf {} +
codesign --force --deep --sign "$IDENTITY" "$FRAMEWORKS/$FRAMEWORK"

for kind in "${HELPERS[@]}"; do
  helper="$NAME Helper$kind"
  bundle="$FRAMEWORKS/$helper.app"
  suffix="$(printf '%s' "$kind" | tr -d ' ()' | tr '[:upper:]' '[:lower:]')"
  mkdir -p "$bundle/Contents/MacOS"
  cp "$BUILT/$NAME-helper" "$bundle/Contents/MacOS/$helper"
  write_plist "$bundle" "$helper" "$IDENTIFIER.helper${suffix:+.$suffix}"
  codesign --force --sign "$IDENTITY" "$bundle"
done

cp NOTICE "$DIST/NOTICE"
codesign --force --sign "$IDENTITY" "$APP"
codesign --verify --strict "$APP"
echo "$PWD/$APP"
