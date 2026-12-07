# Nerdy Prince Aegis — v0.6.1

**Packaging and platform fixes.** This release makes sure each download is actually the
build it claims to be, and that it behaves correctly on every OS.

## Fixed

### macOS — the "universal" build was not universal
`v0.6.0` shipped a file named `…_macos-universal.zip` that in fact contained an
**arm64-only** binary (the CI runner is Apple Silicon). Intel Macs could not run it.
`build-macos.sh` now builds **both** `aarch64-apple-darwin` and `x86_64-apple-darwin` and
combines them with `lipo` into a **genuine universal** binary, then ad-hoc signs the
`.app`. If a target is missing it prints which single architecture it fell back to instead
of silently over-claiming. (Verified: the released binary now reports
`Mach-O universal binary with 2 architectures`.)

### Windows — no more console window
The release build of a GUI app should not open a black console window. `main.rs` now sets
`windows_subsystem = "windows"` for release builds on Windows. (The `--selftest` / `--scan`
/ `--detect` flags still print to a console when you run a debug or console build.)

### Linux — accurate packaging
The `.deb` / `.tar.gz` remain `x86_64`, named exactly that, built on Ubuntu 22.04 so they
run on glibc 2.35+ distros.

## Desktop shortcut (Linux)
A `scripts/install-desktop-shortcut.sh` is included so the app can be installed to
`~/.local/bin` with a menu entry and a desktop launcher in one step.

## Also in this release (from v0.6.0)
The calm redesign, split tunnelling, smart mode, exit-node quality, and clickable
GitHub/X brand links.

## Honest status

- **No fail-closed kill switch yet** (needs root packet filtering). The OS proxy and
  split-tunnel bypass are set, but packets are not policed.
- **Per-app packet-level scoping** is not implemented (env-based launch + process-family
  detection only).
- **macOS and Windows builds are unsigned.** macOS: right-click → Open on first launch.
  Windows: SmartScreen may warn; choose *More info → Run anyway*.
- **arm64 Linux** has no prebuilt artifact yet (x86_64 only) — build from source.

---

**Nerdy Prince Aegis** · crafted by **[Nerdy Prince](https://github.com/Nerdy-Prince)** ·
[GitHub](https://github.com/Nerdy-Prince/nerdy-prince-aegis) · [X @Nerdy_Prince1](https://x.com/Nerdy_Prince1)