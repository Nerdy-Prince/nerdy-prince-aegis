# Distribution & Installers

Aegis ships **three separate, native installers**. There is no cross-compiling of
installers: Windows and macOS bundles must be produced on their own OS (signing,
notarization, and `.dmg`/`.msi` tooling do not run on Linux). The CI workflow does this
automatically on three native runners.

## Per-platform outputs

| Platform | Command | Artifacts (in `target/release/bundle/`) |
|----------|---------|---------------------------------------------------|
| Windows | `npm run dist:windows` | `nsis/*-setup.exe` (recommended), `msi/*.msi` |
| Linux | `npm run dist:linux` | `deb/*.deb`, `rpm/*.rpm`, `appimage/*.AppImage` |
| macOS | `npm run dist:macos` | `macos/*.app`, `dmg/*.dmg` |

`npm run app:build` (plain `tauri build`) builds every bundle type available on the
current OS.

## Installation experience

**Windows**
- NSIS installer is **per-user** → no administrator prompt, installs and runs immediately.
- The **WebView2 offline installer is embedded**, so setup works on a machine with no
  internet access and never reaches Microsoft’s CDN (important for blocked networks).
- MSI is available for managed deployments (`perMachine` via WiX).
- Unsigned builds trigger SmartScreen (“More info → Run anyway”). Authenticode signing is
  wired through CI secrets; see below.

**Linux**
- **AppImage** is the most portable: one file, no dependencies, runs on most distros.
  The GStreamer media framework is excluded to keep it small.
- **`.deb` / `.rpm`** declare the `webkit2gtk-4.1` runtime dependency and integrate with
  the desktop (menu entry, icons). Built on Ubuntu 22.04 for a broad glibc baseline.

**macOS**
- Built as a **universal binary** (`--target universal-apple-darwin`) → one `.dmg` for
  both Apple Silicon and Intel.
- Minimum macOS 10.15.
- **Unsigned**: Gatekeeper blocks the first launch. Users either right-click → *Open*, or
  run `xattr -dr com.apple.quarantine "/Applications/Nerdy Prince Aegis.app"`. For a
  warning-free install you need a Developer ID certificate + notarization (recommended for
  your users).

## Building all three automatically (recommended)

Push a tag and the `release` workflow builds all three native bundles and attaches them to
a draft GitHub release:

```bash
git tag v0.1.0 && git push origin v0.1.0
```

The matrix is: `ubuntu-22.04` (deb/rpm/AppImage), `windows-latest` (NSIS/MSI),
`macos-latest` (universal app/dmg). You can also trigger it manually with
`workflow_dispatch`.

## Signing & notarization (enable when you have identities)

Set these repository secrets and the workflow uses them automatically — nothing is
enabled before you add them:

| Secret | Platform |
|--------|----------|
| `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | updater / bundle signing |
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD` | macOS Developer ID `.p12` |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Name (TEAMID)` |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | notarization |
| Windows certificate thumbprint | Authenticode (add to the Windows build env) |

## Local build prerequisites

- **All platforms:** Node ≥ 20, Rust stable.
- **Linux:** `sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libxdo-dev build-essential`.
- **Windows:** MSVC Build Tools + WebView2 SDK (bundler pulls the offline runtime).
- **macOS:** Xcode Command Line Tools; `rustup target add aarch64-apple-darwin x86_64-apple-darwin` for universal builds.

## Where user data lives (uninstallers leave it in place)

| OS | App data (audit journal, settings) | Logs |
|----|------------------------------------|------|
| Windows | `%APPDATA%\com.nerdyprince.aegis` | `%LOCALAPPDATA%\com.nerdyprince.aegis\logs` |
| Linux | `~/.local/share/com.nerdyprince.aegis` | `~/.local/share/com.nerdyprince.aegis/logs` |
| macOS | `~/Library/Application Support/com.nerdyprince.aegis` | `~/Library/Logs/com.nerdyprince.aegis` |

The audit journal is append-only and `0600`; removing the app never rewrites history.

## Verify a build

```bash
sha256sum target/release/bundle/**/*   # publish these with releases
```
