#!/usr/bin/env bash
# Install Nerdy Prince Aegis for the current user and add a desktop + menu shortcut.
#
# Does not need root: it installs into ~/.local (bin, icons, applications) and drops a
# launcher on the Desktop. Re-run after rebuilding to refresh the binary.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
NAME="nerdy-prince-aegis"
BIN_SRC="$REPO/target/release/$NAME"
BIN_DST="$HOME/.local/bin/$NAME"
ICON_DST="$HOME/.local/share/icons/hicolor/256x256/apps/$NAME.png"
DESKTOP="$HOME/.local/share/applications/$NAME.desktop"
DESKTOP_COPY="$HOME/Desktop/$NAME.desktop"

if [ ! -x "$BIN_SRC" ]; then
  echo "error: $BIN_SRC not found. Build it first: cargo build -p aegis-app --release" >&2
  exit 1
fi

echo "==> Installing $NAME"
mkdir -p "$(dirname "$BIN_DST")" "$(dirname "$ICON_DST")" "$(dirname "$DESKTOP")"
cp "$BIN_SRC" "$BIN_DST"
cp "$REPO/app/assets/icon-256.png" "$ICON_DST"

cat > "$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=Nerdy Prince Aegis
GenericName=Network Security
Comment=Local-first identity and tunnel command center
Exec=$BIN_DST
Icon=$NAME
Terminal=false
Categories=Utility;Network;Security;
StartupNotify=true
Keywords=aegis;vpn;proxy;leak;privacy;
EOF

if [ -d "$HOME/Desktop" ]; then
  cp "$DESKTOP" "$DESKTOP_COPY"
  chmod +x "$DESKTOP_COPY"
  # Mark trusted on GNOME/XFCE so it launches without an "untrusted" prompt.
  gio set "$DESKTOP_COPY" metadata::trusted true 2>/dev/null || true
else
  echo "    (no ~/Desktop directory; installed to the application menu only)"
fi

update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
echo "==> Done"
echo "    binary:  $BIN_DST"
echo "    menu:    $DESKTOP"
[ -f "$DESKTOP_COPY" ] && echo "    desktop: $DESKTOP_COPY"
