#!/bin/bash
# Draws every app icon from src-tauri/icons/source. Run it after changing an SVG there.
# icon.svg follows the macOS icon grid. icon-32.svg and icon-16.svg are drawn for those sizes on whole
# pixels, so the horns and the face stay apart.
set -euo pipefail
cd "$(dirname "$0")/.."
icons=src-tauri/icons
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

npx tauri icon "$icons/source/icon.svg" -o "$work/all" >/dev/null
npx tauri icon "$icons/source/icon.svg" -o "$work/large" -p 64 -p 128 -p 256 -p 512 -p 1024 >/dev/null
npx tauri icon "$icons/source/icon-32.svg" -o "$work/small" -p 32 >/dev/null
npx tauri icon "$icons/source/icon-16.svg" -o "$work/small" -p 16 >/dev/null

set="$work/icon.iconset"
mkdir "$set"
for size in 16 32 128 256 512; do
  for scale in 1 2; do
    pixels=$((size * scale))
    from=large; [ "$pixels" -le 32 ] && from=small
    suffix=; [ "$scale" = 2 ] && suffix=@2x
    cp "$work/$from/${pixels}x${pixels}.png" "$set/icon_${size}x${size}$suffix.png"
  done
done
iconutil -c icns "$set" -o "$icons/icon.icns"
for file in "$icons"/*.png "$icons/icon.ico"; do cp "$work/all/$(basename "$file")" "$file"; done
cp "$work/small/32x32.png" "$icons/32x32.png"
