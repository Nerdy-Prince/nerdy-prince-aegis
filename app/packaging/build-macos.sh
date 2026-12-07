#!/usr/bin/env bash
# Build a macOS .app bundle + .zip for the pure-Rust Aegis shell (run on macOS).
#
# Produces a **genuine universal** binary (arm64 + x86_64) via `lipo`, so it runs on
# Apple Silicon and Intel Macs alike. If only one target is installed, it falls back to
# that single architecture rather than silently claiming "universal".
set -euo pipefail
cd "$(dirname "$0")/../.."

export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
NAME="nerdy-prince-aegis"
DIST="target/appdist"
APP="$DIST/Nerdy Prince Aegis.app"
rm -rf "$DIST"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

echo "==> Building release binaries (arm64 + x86_64)"
have_arm=false
have_intel=false
if rustup target list --installed | grep -q '^aarch64-apple-darwin$'; then
  cargo build -p aegis-app --release --target aarch64-apple-darwin
  have_arm=true
fi
if rustup target list --installed | grep -q '^x86_64-apple-darwin$'; then
  cargo build -p aegis-app --release --target x86_64-apple-darwin
  have_intel=true
fi
# Fall back to the host target when neither explicit target is installed.
if [ "$have_arm" = false ] && [ "$have_intel" = false ]; then
  echo "    (no cross targets installed; building for the host only)"
  cargo build -p aegis-app --release
fi

echo "==> Assembling the universal binary"
BIN="$APP/Contents/MacOS/$NAME"
if [ "$have_arm" = true ] && [ "$have_intel" = true ]; then
  lipo -create -output "$BIN" \
    "target/aarch64-apple-darwin/release/$NAME" \
    "target/x86_64-apple-darwin/release/$NAME"
  echo "    universal: arm64 + x86_64"
elif [ "$have_arm" = true ]; then
  cp "target/aarch64-apple-darwin/release/$NAME" "$BIN"
  echo "    single arch: arm64"
elif [ "$have_intel" = true ]; then
  cp "target/x86_64-apple-darwin/release/$NAME" "$BIN"
  echo "    single arch: x86_64"
else
  cp "target/release/$NAME" "$BIN"
  echo "    single arch: host"
fi

echo "==> Icon (.icns)"
ICONSET="$DIST/AppIcon.iconset"
mkdir -p "$ICONSET"
for size in 16 32 64 128 256 512; do
  sips -z $size $size app/assets/icon.png --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  dbl=$((size * 2))
  sips -z $dbl $dbl app/assets/icon.png --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns" || true

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Nerdy Prince Aegis</string>
  <key>CFBundleDisplayName</key><string>Nerdy Prince Aegis</string>
  <key>CFBundleIdentifier</key><string>com.nerdyprince.aegis</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleExecutable</key><string>$NAME</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>10.15</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST

# Ad-hoc sign so the bundle is not reported as damaged (no Developer ID required).
codesign --force --deep --sign - "$APP" 2>/dev/null || \
  echo "    (codesign unavailable; the app is unsigned — right-click → Open on first launch)"

echo "==> Zipping .app"
ditto -c -k --sequesterRsrc --keepParent "$APP" "$DIST/${NAME}_${VERSION}_macos-universal.zip"
echo "Artifacts:"; ls -la "$DIST"/*.zip
