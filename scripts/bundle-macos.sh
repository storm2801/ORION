#!/usr/bin/env bash
# Builds ORION.app for macOS and zips it for distribution.
# Usage: scripts/bundle-macos.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(grep -m1 '^version' "$ROOT/crates/orion-app/Cargo.toml" | sed -E 's/.*"([^"]+)".*/\1/')"
APP="$ROOT/dist/ORION.app"
ZIP="$ROOT/dist/ORION-macos-arm64.zip"

cd "$ROOT"
cargo build --release -p orion-app

if [ ! -f "$ROOT/assets/icons/AppIcon.icns" ]; then
  "$ROOT/scripts/make-icon.sh"
fi

rm -rf "$APP" "$ZIP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$ROOT/target/release/orion" "$APP/Contents/MacOS/orion"
cp "$ROOT/assets/icons/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
cp -R "$ROOT/assets/presets" "$APP/Contents/Resources/presets"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>ORION</string>
    <key>CFBundleDisplayName</key>
    <string>ORION</string>
    <key>CFBundleIdentifier</key>
    <string>com.storm2801.orion</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleExecutable</key>
    <string>orion</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
PLIST

codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true

(cd "$ROOT/dist" && zip -qry "$(basename "$ZIP")" ORION.app)

echo "app: $APP"
echo "zip: $ZIP"
