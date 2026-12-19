#!/usr/bin/env bash
#
# Builds Tetris.app.
#
# The bundle exists for one reason beyond tidiness: an Info.plist is the only
# way to tell macOS that this application is happy on the integrated GPU.
# Without it, a plain binary on a dual-GPU MacBook Pro wakes the discrete Radeon
# the moment it opens a Metal device, which costs battery and heat for a game
# that draws a few hundred rectangles.

# Pass --universal to produce a binary that runs natively on both Intel and
# Apple Silicon. It builds twice, so it is reserved for releases; a plain run
# builds for this machine only and stays quick.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP="$ROOT/target/Tetris.app"
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"

UNIVERSAL=no
for argument in "$@"; do
    case "$argument" in
        --universal) UNIVERSAL=yes ;;
        *) echo "uso: $(basename "$0") [--universal]" >&2; exit 2 ;;
    esac
done

INTEL=x86_64-apple-darwin
APPLE_SILICON=aarch64-apple-darwin

if [ "$UNIVERSAL" = yes ]; then
    for target in "$INTEL" "$APPLE_SILICON"; do
        rustup target add "$target" >/dev/null
        cargo build --release --manifest-path "$ROOT/Cargo.toml" -p tetris --target "$target"
    done
    BINARY="$ROOT/target/tetris-universal"
    # `lipo` is what makes one file serve both architectures; macOS picks the
    # slice that matches the machine it is launched on.
    lipo -create -output "$BINARY" \
        "$ROOT/target/$INTEL/release/tetris" \
        "$ROOT/target/$APPLE_SILICON/release/tetris"
else
    cargo build --release --manifest-path "$ROOT/Cargo.toml" -p tetris
    BINARY="$ROOT/target/release/tetris"
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BINARY" "$APP/Contents/MacOS/tetris"

# The icon is committed rather than generated here, so building the app needs no
# image tooling. Run scripts/make-icon.sh after changing assets/icon.svg.
cp "$ROOT/assets/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>Tetris</string>
    <key>CFBundleDisplayName</key>
    <string>Tetris</string>
    <key>CFBundleIdentifier</key>
    <string>ar.com.tetris</string>
    <key>CFBundleExecutable</key>
    <string>tetris</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIconName</key>
    <string>AppIcon</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.puzzle-games</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <!-- Keeps the game on the integrated GPU on dual-GPU Macs. -->
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
PLIST

# An ad-hoc signature carries no identity and does not satisfy Gatekeeper, but
# it does make the bundle a valid signed binary, which keeps macOS from
# refusing to launch it outright on stricter configurations.
if command -v codesign >/dev/null 2>&1; then
    codesign --force --deep --sign - "$APP" >/dev/null 2>&1 \
        || echo "aviso: no se pudo firmar el bundle (no es necesario para ejecutarlo localmente)"
fi

echo "Listo: $APP"
echo "Arquitecturas: $(lipo -archs "$APP/Contents/MacOS/tetris")"
