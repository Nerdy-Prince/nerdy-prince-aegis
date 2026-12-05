#!/usr/bin/env bash
# Build the Linux installers: .deb, .rpm and .AppImage.
#
# Requires the Tauri Linux system dependencies (WebKitGTK 4.1 dev + friends). If they are
# missing this script tells you the exact apt command instead of failing cryptically.
set -euo pipefail
cd "$(dirname "$0")/.."

# rustup installs here; non-login shells may not have it on PATH.
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

if ! command -v cargo >/dev/null 2>&1; then
  echo "cargo not found. Install Rust: https://rustup.rs" >&2
  exit 1
fi

if ! command -v pkg-config >/dev/null 2>&1 && ! command -v pkgconf >/dev/null 2>&1; then
  cat >&2 <<'MSG'
Missing pkg-config.
Install the Tauri Linux dependencies first:

  sudo apt-get update && sudo apt-get install -y \
    libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libxdo-dev build-essential
MSG
  exit 1
fi

if ! pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
  cat >&2 <<'MSG'
Missing WebKitGTK 4.1 development headers.
Install the Tauri Linux dependencies first:

  sudo apt-get update && sudo apt-get install -y \
    libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libxdo-dev build-essential
MSG
  exit 1
fi

echo "==> Building frontend"
npm run build

echo "==> Bundling .deb and .rpm"
npx tauri build --bundles deb,rpm

echo "==> Bundling .AppImage (downloads linuxdeploy on first run)"
npx tauri build --bundles appimage || echo "!! AppImage bundling failed (often a network fetch); .deb/.rpm are still built."

echo
echo "==> Artifacts:"
BUNDLE_ROOT=""
for candidate in src-tauri/target/release/bundle target/release/bundle; do
  if [ -d "$candidate" ]; then BUNDLE_ROOT="$candidate"; break; fi
done
if [ -n "$BUNDLE_ROOT" ]; then
  find "$BUNDLE_ROOT" -maxdepth 2 -type f \
    \( -name '*.deb' -o -name '*.rpm' -o -name '*.AppImage' \) \
    -printf '  %p  (%s bytes)\n' | sort
else
  echo "  (no bundle directory found)"
fi
