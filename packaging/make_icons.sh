#!/usr/bin/env bash
# Regenerates every platform icon from the 1024px master `assets/icon/dotnote.png`.
# Runs on macOS (needs `sips` and `iconutil`, both built in). Re-run after changing the master.
set -euo pipefail
cd "$(dirname "$0")/.."

MASTER=assets/icon/dotnote.png
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

resize() { sips -z "$1" "$1" "$MASTER" --out "$2" >/dev/null; }

# macOS: .icns from an .iconset folder (sizes and names are fixed by Apple).
# The master has macOS-style padding (square = 824 of 1024 px), which looks small next to
# other Dock icons. Trim it to 940 px (keeps the drop shadow) so the square spans ~88%.
sips -c 940 940 "$MASTER" --out "$WORK/mac_master.png" >/dev/null
ICONSET="$WORK/Dotnote.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$WORK/mac_master.png" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  sips -z "$((size * 2))" "$((size * 2))" "$WORK/mac_master.png" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o packaging/macos/Dotnote.icns

# Windows: multi-size .ico. Windows icons fill the whole canvas, so crop away the
# macOS-style padding first (the rounded square spans 824 of the 1024 px, centered).
sips -c 824 824 "$MASTER" --out "$WORK/win_master.png" >/dev/null
ICO_PNGS=()
for size in 16 24 32 48 64 128 256; do
  sips -z "$size" "$size" "$WORK/win_master.png" --out "$WORK/ico_$size.png" >/dev/null
  ICO_PNGS+=("$WORK/ico_$size.png")
done
python3 packaging/make_ico.py packaging/windows/dotnote.ico "${ICO_PNGS[@]}"

# Linux (Fedora): freedesktop hicolor theme layout, used by the .desktop file and .rpm.
# GNOME icons fill more of the canvas than macOS ones (the square spans ~88%), so trim
# part of the padding (940 px keeps the drop shadow) to match the other dock icons.
sips -c 940 940 "$MASTER" --out "$WORK/linux_master.png" >/dev/null
for size in 16 32 48 64 128 256 512; do
  dir="packaging/linux/icons/hicolor/${size}x${size}/apps"
  mkdir -p "$dir"
  sips -z "$size" "$size" "$WORK/linux_master.png" --out "$dir/dotnote.png" >/dev/null
done

echo "Icons regenerated from $MASTER"
