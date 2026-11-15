#!/usr/bin/env bash
# Regenerates the app icons in assets/icons/ from the cuecut mark (cream disc on a
# near-black tile), drawn by scripts/brand-mark.swift.
#
#   scripts/make-icons.sh
#
# macOS only (uses sips, iconutil and swift from the Xcode command line tools,
# plus the system python3 — no third-party packages).
#
# Outputs (commit these):
#   assets/icons/AppIcon.icns     macOS app icon. Rounded-square tile on the
#                                 Big Sur+ icon grid (824/1024 tile, 100 px
#                                 margin, soft shadow), sizes 16..1024 incl. @2x.
#   assets/icons/app.ico          Windows exe icon: 16, 24, 32, 48, 64, 128, 256.
#   assets/icons/app-1024.png     macOS master, handy for docs and stores.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/assets/icons"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
SRC="$WORK/source.png"

for tool in sips iconutil swift python3; do
    command -v "$tool" >/dev/null || { echo "missing required tool: $tool" >&2; exit 1; }
done
mkdir -p "$OUT"
swift "$ROOT/scripts/brand-mark.swift" icon "$SRC" 1500

# --- masters ---------------------------------------------------------------
# macOS: Apple icon grid — 824 px tile centred on a 1024 canvas, corner radius
# ~22.5 % of the tile, with a soft drop shadow.
swift "$ROOT/scripts/icon-master.swift" "$SRC" "$WORK/mac-1024.png" 1024 0.0977 0.225 shadow

# --- macOS .icns -----------------------------------------------------------
ICONSET="$WORK/AppIcon.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$WORK/mac-1024.png" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" "$WORK/mac-1024.png" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$OUT/AppIcon.icns"
cp "$WORK/mac-1024.png" "$OUT/app-1024.png"

# --- Windows .ico ----------------------------------------------------------
ICO_PNGS=()
for size in 16 24 32 48 64 128 256; do
    # Windows icons use the full canvas; a small corner radius matches
    # Windows 11. Each size is rendered straight from the 1500 px source.
    swift "$ROOT/scripts/icon-master.swift" "$SRC" "$WORK/win-$size.png" "$size" 0 0.08
    ICO_PNGS+=("$WORK/win-$size.png")
done
python3 -I "$ROOT/scripts/make-ico.py" "$OUT/app.ico" "${ICO_PNGS[@]}"

echo "wrote:"
ls -l "$OUT"
