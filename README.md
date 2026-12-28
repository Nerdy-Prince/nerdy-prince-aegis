# <img src=".github/np/logo.svg" width="44" height="44" align="absmiddle" alt=""> Aegis

Aegis brings time zone settings, network identity and per-app tunnels into one desktop interface. It runs locally without a web engine.

![Aegis — Per-app tunnels & network identity](.github/np/banner.png)

**by [Nerdy Prince](https://github.com/Nerdy-Prince) · [github.com/Nerdy-Prince/nerdy-prince-aegis](https://github.com/Nerdy-Prince/nerdy-prince-aegis) · [X @Nerdy_Prince1](https://x.com/Nerdy_Prince1)**

[![latest release](https://img.shields.io/github/v/release/Nerdy-Prince/nerdy-prince-aegis?label=release&color=737bf6)](https://github.com/Nerdy-Prince/nerdy-prince-aegis/releases)
[![license](https://img.shields.io/badge/license-MITNC-1.0-blue)](LICENSE)
[![pure rust](https://img.shields.io/badge/shell-pure%20rust-737bf6)](#)

A local-first desktop command center for people living under sanctions and network
discrimination. It keeps your **network path, clock, timezone, and per-app scope** in
agreement — so services see one coherent identity — while making every claim it makes
verifiable and every action auditable.

> **Persian mission:** آجیس برای این ساخته می‌شود که هیچ‌کس به‌خاطر مرز، زبان، ساعت یا
> موقعیت جغرافیایی‌اش مورد آزار قرار نگیرد؛ و هیچ‌چیز بدون اجازهٔ صریح کاربر از دستگاه بیرون نرود.

**Design:** calm slate — a quiet deep background, one indigo accent, and a strict colour
language where **green means a real probe passed**. See `docs/DESIGN_SYSTEM.md`.

> **Status (v0.11.0):** a **pure‑Rust egui app** (no web engine): ~50–85 MB RSS idle,
> ~11 MB binary. It runs **real** reachability, IP-leak, DNS, SNTP and **exit-quality**
> probes, and adds **split tunnelling** ("don't tunnel my own country"), **smart mode**
> (detect an existing VPN/proxy by *verifying* its loopback listener — then one-tap
> adopt it), and a redesigned, plain-language UI. v0.11.0 fixed the verdict (a working
> tunnel is no longer called "leaking" over its timezone), applies the system proxy on
> **every** desktop (GNOME/XFCE/KDE + a session environment file), and made the
> fail-closed ruleset safe for an existing VPN's own transport. A full fail-closed
> kernel tunnel is still on the roadmap — see `docs/TUNNEL_ARCHITECTURE.md`.
> Nothing is claimed safe by default.

## Two shells

| Shell | Path | Memory | Stack |
|-------|------|--------|-------|
| **Aegis Core (current)** | `app/` | ~50–85 MB | pure Rust · egui/eframe · no WebView |
| Tauri (legacy reference) | `src-tauri/` | ~300 MB | Tauri 2 · WebKit |

Build and run the current app:

```bash
cargo run -p aegis-app                 # desktop app
cargo run -p aegis-app -- --selftest   # headless: real probes -> JSON
cargo run -p aegis-app -- --detect     # headless: smart-mode detection -> JSON
cargo run -p aegis-app -- --scan        # headless: process families
./app/packaging/build-linux.sh         # .deb + .tar.gz (Linux)
./app/packaging/build-macos.sh         # universal .app + .zip (macOS)
scripts/install-desktop-shortcut.sh    # Linux: install to ~/.local + desktop launcher
```

### Platform support (honest)

| OS | Arch | Download | Notes |
|----|------|----------|-------|
| **Linux** | x86_64 | `.deb`, `.tar.gz` | built + run on the author's machine |
| **Windows** | x86_64 | `.exe` in `.zip` | GUI build (no console); unsigned → SmartScreen |
| **macOS** | arm64 **+** x86_64 | `.app` in `.zip` | **genuine universal** (lipo-combined); ad-hoc signed → right-click Open |

No arm64-Linux artifact yet (x86_64 only) — build from source. macOS/Windows artifacts
come from CI and are not run on real hardware by the author.

---

## What works today

- **Plain-language Home screen** — status ring, one sentence, one hold-to-check button.
- **Connection** — proxy profile (SOCKS5 / HTTP / HTTPS), a real reachability handshake,
  and reversible OS-proxy apply/revert.
- **Split tunnel** — bypass whole countries, domain suffixes, or CIDR ranges; force a host
  back onto the tunnel; preview the routing decision before you trust it.
- **Apps** — launch an app and its whole process family with the proxy environment applied
  (and the split-tunnel `NO_PROXY`), or release it.
- **Identity** — DST-aware timezone alignment and SNTP clock drift.
- **Verify** — direct vs tunnelled IP, IPv6 escape, DNS resolver, timezone, clock drift,
  **exit-node quality** (reputation + registered country + owner), and a pulsing
  home-country exposure alarm.
- **Journal** — an append-only SHA-256 hash chain with startup verification and append-freeze
  on tampering.
- **Smart mode** — observe an existing VPN/proxy (local proxy, TUN, VPN app, env) and reason
  about its gaps; adopt an adoptable local proxy in one click.
- **Honest by design** — every check is `Verified / Unverified / Attention / Unsupported /
  Simulated`. A green check appears only after a real probe runs.

---

## Prerequisites

| Tool | Version |
|------|---------|
| Node | ≥ 20 (legacy Tauri shell only) |
| Rust | stable (2021 edition, 1.77+) |
| OS libs | egui build deps (see below) |

**Linux (Debian/Ubuntu family)** — the egui shell needs:

```bash
sudo apt-get update && sudo apt-get install -y \
  libxkbcommon-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev \
  libxinerama-dev libgl1-mesa-dev libwayland-dev libasound2-dev pkg-config
```

For the **legacy** Tauri shell only: `libwebkit2gtk-4.1-dev build-essential curl wget file
libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`.

---

## Quality gates

```bash
cargo test --workspace                 # domain + widget interaction tests (178)
cargo clippy --workspace --all-targets # must be clean
cargo fmt --all -- --check
cargo deny check                       # advisories · licenses · sources · bans
```

Performance: the pure‑Rust shell idles at **~50–85 MB RSS** with an ~11 MB binary and
sub‑second cold start. Turning background animation off drops CPU to near idle.

---

## Project structure

```
nerdy-prince-aegis/
├─ crates/aegis-core/     # pure domain
│  ├─ audit · clock · countries · error · features · status
│  ├─ policy   # split-tunnel decision engine
│  ├─ exitq    # exit-node quality classifier
│  ├─ env      # smart-mode detection model
│  └─ posture · proxy · report · settings · tunnel
├─ app/                    # pure-Rust egui shell (current)
│  ├─ src/theme · paint · widgets · screens · state
│  ├─ src/probe.rs         # real network probes + exit quality
│  ├─ src/detect.rs        # /proc + /sys observation for smart mode
│  ├─ src/procscan.rs      # process families
│  └─ src/system.rs        # OS proxy, proxy env, launch/kill
├─ src-tauri/              # legacy Tauri/WebKit shell (reference)
├─ docs/                   # STATE · ARCHITECTURE · SECURITY · DESIGN_SYSTEM · FEATURES · …
└─ .github/workflows/      # ci.yml · release.yml
```

## Keyboard & UX

- `Ctrl/Cmd + K` — command palette (fuzzy, grouped, keyboard-first).
- `Space`/`Enter` held for ~1.2–1.4 s — confirm a sensitive action; release or `Escape`
  cancels.
- **Advanced** toggle in the top bar reveals optional settings (probe endpoints, modules).
- Everything works with animation off; turning it off drops CPU to near idle.

## How to extend (adding a real feature)

1. Add pure, tested logic to `crates/aegis-core` first (e.g. a new classifier).
2. Observe/act in a thin shell adapter (`app/src/…`), never in the domain crate.
3. Add a screen or panel that says plainly what was measured. Only flip a check to
   `Verified` when a real probe ran. Fail closed: unknown is `Unprotected`, not
   "probably fine".
4. Add a locking test for every fix; keep `clippy -D warnings` and `fmt` clean.

## Security posture (summary)

No telemetry · no remote code · strict input validation · append-only SHA-256 audit chain
with startup verification and append-freeze on tampering · the OS proxy is always
reversible · `cargo-deny` in CI. Full model in `docs/SECURITY.md`, including the per-OS
honesty matrix for leak prevention.

## Brand

**Nerdy Prince Aegis** — designed, built, and maintained by **Nerdy Prince**.

- GitHub: [@Nerdy-Prince](https://github.com/Nerdy-Prince) · [nerdy-prince-aegis](https://github.com/Nerdy-Prince/nerdy-prince-aegis)
- X / Twitter: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

“Nerdy Prince” and the Aegis mark are original. Built to be useful in Iran, China, Russia,
and everywhere people are blocked by geography rather than merit.

---

**Nerdy Prince Aegis** · crafted by **[Nerdy Prince](https://github.com/Nerdy-Prince)** ·
[GitHub](https://github.com/Nerdy-Prince/nerdy-prince-aegis) · [X @Nerdy_Prince1](https://x.com/Nerdy_Prince1)

---

<!-- np-star -->
## ⭐ Like this project?

If this project was useful to you, please consider leaving a **⭐ star** on GitHub.
It costs you nothing, but it helps the project get discovered by others who need it —
and it's a big motivation for me to keep improving it.

- ⭐ **Star on GitHub:** [https://github.com/Nerdy-Prince/nerdy-prince-aegis](https://github.com/Nerdy-Prince/nerdy-prince-aegis)
- 🐦 **Follow on X:** [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)
- 💻 **More of my projects:** [github.com/Nerdy-Prince](https://github.com/Nerdy-Prince)

