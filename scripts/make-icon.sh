#!/usr/bin/env bash
# Builds macOS app icon assets from the brand image:
#   assets/icons/orion-icon.png  (1024x1024 rounded PNG)
#   assets/icons/AppIcon.icns    (multi-resolution iconset)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC="$ROOT/assets/icons/ORION_BG.webp"
OUT_PNG="$ROOT/assets/icons/orion-icon.png"
OUT_ICNS="$ROOT/assets/icons/AppIcon.icns"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

sips -s format png "$SRC" --out "$TMP/source.png" >/dev/null
swift "$ROOT/scripts/make-icon.swift" "$TMP/source.png" "$OUT_PNG"

ICONSET="$TMP/AppIcon.iconset"
mkdir -p "$ICONSET"
for spec in "16 16x16" "32 16x16@2x" "32 32x32" "64 32x32@2x" \
            "128 128x128" "256 128x128@2x" "256 256x256" "512 256x256@2x" \
            "512 512x512" "1024 512x512@2x"; do
  size="${spec%% *}"
  name="${spec#* }"
  sips -z "$size" "$size" "$OUT_PNG" --out "$ICONSET/icon_${name}.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$OUT_ICNS"

echo "icon: $OUT_PNG"
echo "icns: $OUT_ICNS"
