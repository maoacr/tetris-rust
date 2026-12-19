#!/usr/bin/env bash
#
# Regenerates assets/AppIcon.icns from assets/icon.svg.
#
# The result is committed, so building the app needs none of this. Run it only
# after changing the artwork.
#
# Requires librsvg for the conversion:
#
#     brew install librsvg

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SVG="$ROOT/assets/icon.svg"
ICONSET="$(mktemp -d)/AppIcon.iconset"
OUTPUT="$ROOT/assets/AppIcon.icns"

if ! command -v rsvg-convert >/dev/null 2>&1; then
    echo "error: falta rsvg-convert (brew install librsvg)" >&2
    exit 1
fi

mkdir -p "$ICONSET"

# The sizes macOS asks for, each at its plain and its Retina resolution.
for size in 16 32 128 256 512; do
    rsvg-convert -w "$size" -h "$size" "$SVG" -o "$ICONSET/icon_${size}x${size}.png"
    rsvg-convert -w "$((size * 2))" -h "$((size * 2))" "$SVG" \
        -o "$ICONSET/icon_${size}x${size}@2x.png"
done

iconutil --convert icns "$ICONSET" --output "$OUTPUT"
rm -rf "$(dirname "$ICONSET")"

echo "Listo: $OUTPUT"
