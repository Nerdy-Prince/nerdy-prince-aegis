#!/usr/bin/env bash
# Build Linux artifacts for the pure-Rust Aegis shell: a .tar.gz and a .deb.
set -euo pipefail
cd "$(dirname "$0")/../.."   # workspace root

export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
NAME="nerdy-prince-aegis"
DIST="target/appdist"
rm -rf "$DIST"
mkdir -p "$DIST/pkg/DEBIAN" "$DIST/pkg/usr/bin" "$DIST/pkg/usr/share/applications" \
  "$DIST/pkg/usr/share/icons/hicolor/256x256/apps" "$DIST/pkg/usr/share/doc/$NAME"

echo "==> Building release binary"
cargo build -p aegis-app --release
BIN="target/release/$NAME"

echo "==> Staging files"
cp "$BIN" "$DIST/pkg/usr/bin/$NAME"
cp app/assets/icon-256.png "$DIST/pkg/usr/share/icons/hicolor/256x256/apps/$NAME.png"
cat > "$DIST/pkg/usr/share/applications/$NAME.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Nerdy Prince Aegis
Comment=Local-first identity and tunnel command center
Exec=$NAME
Icon=$NAME
Terminal=false
Categories=Utility;Network;Security;
DESKTOP

cat > "$DIST/pkg/DEBIAN/control" <<CONTROL
Package: $NAME
Version: $VERSION
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Nerdy Prince
Installed-Size: $(( $(stat -c%s "$BIN") / 1024 ))
Description: Local-first identity and tunnel command center (pure Rust)
 Keeps network path, clock, timezone and app scopes coherent for people under
 network discrimination. Real proxy reachability and IP leak probes, SHA-256
 audit journal, no web engine and no telemetry.
CONTROL

echo "==> Building .deb"
dpkg-deb --build --root-owner-group "$DIST/pkg" "$DIST/${NAME}_${VERSION}_amd64.deb" >/dev/null
echo "==> Building .tar.gz"
tar -C "$DIST/pkg" -czf "$DIST/${NAME}_${VERSION}_linux-x86_64.tar.gz" usr
cp "$BIN" "$DIST/$NAME"

echo
echo "Artifacts:"
ls -la "$DIST"/*.deb "$DIST"/*.tar.gz
