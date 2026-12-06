# Nerdy Prince Aegis

**by [Nerdy Prince](https://github.com/Nerdy-Prince) · [github.com/Nerdy-Prince/nerdy-prince-aegis](https://github.com/Nerdy-Prince/nerdy-prince-aegis) · [X @Nerdy_Prince1](https://x.com/Nerdy_Prince1)**

[![latest release](https://img.shields.io/github/v/release/Nerdy-Prince/nerdy-prince-aegis?label=release&color=7c3aed)](https://github.com/Nerdy-Prince/nerdy-prince-aegis/releases)
[![license](https://img.shields.io/badge/license-MIT-7c3aed)](LICENSE)
[![pure rust](https://img.shields.io/badge/shell-pure%20rust-7c3aed)](#)

A local-first desktop command center for people living under sanctions and network
discrimination. It keeps your **network path, clock, timezone, and per-app scope** in
agreement — so services see one coherent identity — while making every claim it makes
verifiable and every action auditable.

> **Persian mission:** آجیس برای این ساخته می‌شود که هیچ‌کس به‌خاطر مرز، زبان، ساعت یا
> موقعیت جغرافیایی‌اش مورد آزار قرار نگیرد؛ و هیچ‌چیز بدون اجازهٔ صریح کاربر از دستگاه بیرون نرود.

**Identity:** *Cyberpunk Radio Demon* — 1930s broadcast glamour fused with neon night-city
HUD. Red is identity and energy, brass is authority and craft, **cyan is confirmed safety
only**. The tone is theatrical, never mocking.

> **Status (v0.5.0):** the shell is a **pure‑Rust egui app** (no web
> engine): ~85 MB RSS idle instead of ~300 MB, and it performs **real** reachability and
> IP‑leak probes. The design is **purple cyberpunk glass**. `v0.5.0` adds a **path posture**
> classifier (tunnelled / leaking / partial), a **DNS‑leak decision**, a locale readout, an
> **auto‑guard** that reacts to the live path and does nothing when there is nothing to fix,
> and a pure, reviewable **tunnel planner**. It still does **not** tunnel every app and no
> kill switch is enforced yet — see `docs/TUNNEL_ARCHITECTURE.md`. The previous Tauri/WebKit
> shell remains in `src-tauri/` as a legacy reference. Nothing is claimed safe by default.

## Two shells

| Shell | Path | Memory | Stack |
|-------|------|--------|-------|
| **Aegis Core (current)** | `app/` | ~85 MB | pure Rust · egui/eframe · no WebView |
| Tauri (legacy reference) | `src-tauri/` | ~300 MB | Tauri 2 · WebKit |

Build and run the current app:

```bash
cargo run -p aegis-app                 # desktop app
cargo run -p aegis-app -- --selftest   # headless: run the real probes and print JSON
./app/packaging/build-linux.sh         # .deb + .tar.gz (Linux)
./app/packaging/build-macos.sh         # .app + .zip (macOS)
```

---

## What works today

- **Tauri 2 shell** with a strict CSP, minimal capabilities, and no `fs`/`shell`/`http`
  plugins. All privileged logic lives in Rust; the WebView only calls validated IPC.
- **Pure Rust domain crate** (`crates/aegis-core`): hash-chained audit journal, DST-aware
  clock alignment, region profiles, feature registry, locked permission envelope.
  **37 unit tests**, `clippy -D warnings` clean.
- **Generated TS contracts** via `ts-rs` — Rust types are the single source of truth.
- **Design system**: tokens, Poiret One / JetBrains Mono / Inter typography, and the full
  component set (Button, HoldToConfirm, Panel, StatusStrip, CommandPalette, LogTicker,
  Modal, Toggle, Badge, Toasts).
- **Three.js scene**: shader sunburst, radio rings, wireframe skyline, dust, a procedural
  vintage microphone with neon rim light, and a single fullscreen post pass
  (scanlines · grain · chromatic aberration · glitch) with an adaptive quality governor.
- **Dashboard** wired end to end: persistent security strip, hold-to-confirm arming with
  undo, live telegraph audit feed, region selector, signal matrix, command palette
  (`Ctrl/Cmd+K`), and Low FX / reduced-motion fallbacks.
- **Honest by design**: every security check is `Verified / Unverified / Unsupported /
  Simulated`. This build links **no network stack**, so its checks say so.

---

## Prerequisites

| Tool | Version |
|------|---------|
| Node | ≥ 20 (22 recommended) |
| Rust | stable (2021 edition, 1.77+) |
| OS libs | Tauri 2 requirements (see below) |

**Linux (Debian/Ubuntu family)** — one command:

```bash
sudo apt-get update && sudo apt-get install -y \
  libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

Fedora: `webkit2gtk4.1-devel openssl-devel libappindicator-gtk3-devel librsvg2-devel`.
Arch: `webkit2gtk-4.1 base-devel curl wget file openssl libxdo librsvg`.
macOS/Windows need only Xcode Command Line Tools / MSVC Build Tools + WebView2.

Install Rust if missing:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

---

## Run

```bash
npm install

# Browser design preview (in-memory mock backend, no WebGL dependencies on Rust)
npm run dev            # http://127.0.0.1:1420

# The real desktop app
npm run app:dev        # Tauri window, real Rust IPC + audit journal on disk
```

### Build installers (three separate outputs)

Each platform builds natively — no cross-compiling of installers:

```bash
npm run dist:windows   # nsis/*-setup.exe, msi/*.msi
npm run dist:linux     # deb/*.deb, rpm/*.rpm, appimage/*.AppImage
npm run dist:macos     # macos/*.app + dmg/*.dmg (universal: Apple Silicon + Intel)
```

CI builds all three and attaches them to a draft release on any `v*` tag
(`.github/workflows/release.yml`). Full details — signing, notarization, install notes,
and where user data lives — are in [`docs/DISTRIBUTION.md`](docs/DISTRIBUTION.md).

---

## Quality gates

```bash
npm run build                 # tsc --noEmit + vite build
npm run test                  # vitest (format + palette logic)
cargo test -p aegis-core      # domain tests; also regenerates TS bindings
cargo clippy -p aegis-core --all-targets -- -D warnings
cargo fmt --all -- --check
cargo deny check              # advisories · licenses · sources · bans
npm run bindings              # regenerate src/lib/bindings from Rust
```

Performance: the current pure‑Rust shell idles at **~85 MB RSS** with an 11 MB binary and
sub‑second cold start. The legacy Tauri/WebKit shell (kept for reference) uses ~300 MB.
The 3D/A glass visuals are drawn natively, so there is no web engine and no GPU overflow:
turning background animation off drops CPU to near idle.

---

## Project structure

```
nerdy-prince-aegis/
├─ crates/aegis-core/     # pure domain: audit, clock, regions, report, settings, status
├─ src-tauri/             # thin Tauri shell: commands, state, logging, capabilities, CSP
│  ├─ src/commands/       # system.rs · audit.rs · demo.rs · settings.rs
│  └─ capabilities/       # minimum allowlist (window controls only)
├─ src/                   # React UI
│  ├─ styles/             # tokens · base · shell · components · screens
│  ├─ lib/                # ipc.ts (only invoke caller) · mock.ts · format · fx · sound
│  │  └─ bindings/        # generated by ts-rs — do not edit
│  ├─ store/              # zustand: system state + UI prefs
│  ├─ components/         # design-system components
│  ├─ three/              # scenes, shaders, lazy mount hooks
│  └─ screens/            # Dashboard, stub screens
├─ docs/                  # GOALS · ARCHITECTURE · SECURITY · DESIGN_SYSTEM · FEATURES
└─ .github/workflows/     # ci.yml · release.yml (3-OS matrix)
```

## Keyboard & UX

- `Ctrl/Cmd + K` — command palette (fuzzy search, grouped, keyboard-first).
- `Space`/`Enter` held for 1.4 s — confirm the shield; release or `Escape` cancels.
- `Esc` — close palette/dialog. Everything else is a normal tabbed button.
- Status strip is always visible; the telegraph feed pauses on demand.
- Toggle **FX low** in the strip (or `prefers-reduced-motion`) to drop WebGL, grain, blur,
  and non-essential motion for a static fallback.

## How to extend (adding a real feature)

1. Implement a `ShieldFeature` adapter (see `docs/FEATURES.md`) for the OS:
   Windows WFP · Linux nftables + cgroups/netns · macOS Network Extension.
2. Add validated, audited commands in `src-tauri/src/commands/`.
3. Export new DTOs with `#[derive(TS)]` and run `npm run bindings`.
4. Replace a `FeatureCard.state` of `Scaffolded` with `Ready`; the dashboard renders it
   with no markup change. Stub screens become real screens.
5. Only flip a check to `Verified` when a real probe ran. Never remove `simulated` for
   show. Fail closed: unknown state is `Unprotected`, not "probably fine".

## Security posture (summary)

Strict CSP with no remote origins · no telemetry · no remote code · secrets designed for the
OS keychain (never `localStorage`) · append-only SHA-256 audit chain with startup
verification and append-freeze on tampering · `cargo-deny` in CI. Full model in
`docs/SECURITY.md`, including the per-OS honesty matrix for leak prevention.

## Brand

**Nerdy Prince Aegis** — designed, built, and maintained by **Nerdy Prince**.

- GitHub: [@Nerdy-Prince](https://github.com/Nerdy-Prince) · [nerdy-prince-aegis](https://github.com/Nerdy-Prince/nerdy-prince-aegis)
- X / Twitter: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

“Nerdy Prince” and the Aegis monogram are original. No existing character, logo, or
artwork is copied. Built to be useful in Iran, China, Russia, and everywhere people are
blocked by geography rather than merit.

---

**Nerdy Prince Aegis** · crafted by **[Nerdy Prince](https://github.com/Nerdy-Prince)** ·
[GitHub](https://github.com/Nerdy-Prince/nerdy-prince-aegis) · [X @Nerdy_Prince1](https://x.com/Nerdy_Prince1)
