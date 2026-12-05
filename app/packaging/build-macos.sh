#!/usr/bin/env bash
# Build a macOS .app bundle + .dmg for the pure-Rust Aegis shell (run on macOS).
set -euo pipefail
cd "$(dirname "$0")/../.."

export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
NAME="nerdy-prince-aegis"
APP="target/appdist/Nerdy Prince Aegis.app"
DIST="target/appdist"
rm -rf "$DIST"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

echo "==> Building release binary"
cargo build -p aegis-app --release
cp "target/release/$NAME" "$APP/Contents/MacOS/$NAME"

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

echo "==> Zipping .app"
ditto -c -k --sequesterRsrc --keepParent "$APP" "$DIST/${NAME}_${VERSION}_macos-universal.zip"
echo "Artifacts:"; ls -la "$DIST"/*.zip
