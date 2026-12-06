# Aegis — project state (single source of truth)

Keep this file current. Everything needed to continue the project lives here or in the repo.

## Identity

- **Product:** Nerdy Prince Aegis — local-first identity/tunnel command center for people
  under network discrimination (Iran/China/Russia). GitHub `Nerdy-Prince`,
  X `Nerdy_Prince1`.
- **Repo (public):** `github.com/Nerdy-Prince/nerdy-prince-aegis`
- **Workspace path:** `/home/nerdy-prince/Documents/Default Project/nerdy-prince-aegis`
- **Version:** workspace `0.4.1` (tag `v0.4.1`).
- **Design:** purple cyberpunk **glass** (no vintage/radio symbols). Identity = violet
  `#a970ff` + magenta; **cyan `#2ae8ff` = confirmed safety only**; amber = warning;
  red = danger. Monospace "telegraph" telemetry. Fonts: Rajdhani + Space Mono (bundled).

## Workspace members

| Member | What | Stack | Memory |
|--------|------|-------|--------|
| `app/` | **Current shell** `aegis-app`, bin `nerdy-prince-aegis` | pure Rust · egui/eframe **0.29.1** | ~85 MB |
| `crates/aegis-core/` | Domain: audit chain, clock, regions, countries, report, settings, **proxy**, **posture**, status | pure Rust, 58 tests | — |
| `src-tauri/` | **Legacy** Tauri/WebKit shell (kept for reference) | Tauri 2 | ~300 MB |

## Unreleased (post v0.4.1) — path posture & auto-guard

- **Core `posture` module:** `TunnelState` (`direct`/`leaking`/`partial`/`contained`/`unknown`)
  + `assess(&PostureSignals)` classifies the live path from measured signals (proxy set?,
  direct vs exit IP, **DNS leak**, IPv6 leak, timezone mismatch). Pure + unit-tested.
- **DNS leak decision:** the scan now fetches the resolver **direct and through the proxy**;
  if they match, DNS is flagged (`dns` check → `attention`).
- **Locale readout:** a `locale` check shows `LC_ALL`/`LANG` (visible to local apps) — read-only.
- **Core `tunnel` module:** a **pure planner** — `TunnelPlan` + `linux_commands()` /
  `linux_teardown()` emit the exact TUN + **fail-closed** nftables kill-switch + route sequence
  (kill switch installed *before* the default route). Generates commands as data; **executes
  nothing**. Unit-tested.
- **`LeakReport.posture`** carries the classification; `Settings.auto_guard` (default off).
- **Auto-guard:** when on, Aegis scans **once at launch**, logs an `[posture]` line, and does
  nothing when the path is contained. It **never** changes system routing on its own.
- **Proof screen** shows a *path posture · auto-guard* card: state chip, `direct → exit`,
  summary, and the recommended (safe vs privileged) actions.
- **`docs/TUNNEL_ARCHITECTURE.md`:** honest current-state table, the whole-system TUN design
  learned from Arman VPN (privileged helper + `sing-tun`/gVisor + fail-closed kill switch) and
  the Linux per-app patterns (netns+veth; cgroup v2 + nftables + fwmark), the GPL-vs-MIT
  licensing note, and the nationality-surface checklist. **Tunnelling all apps is NOT built.**
- Working tree is **committed locally, not pushed**; no release cut yet.

## Build / run / verify

```bash
cd "…/nerdy-prince-aegis"
cargo run -p aegis-app                 # run the shell
cargo run -p aegis-app -- --selftest   # headless real probes -> JSON
cargo run -p aegis-app -- --scan        # headless process-family table
cargo test -p aegis-app                # widget interaction tests
cargo test -p aegis-core               # domain tests (also regenerates TS bindings)
cargo fmt --all && cargo clippy -p aegis-core --all-targets -- -D warnings
./app/packaging/build-linux.sh         # .deb + .tar.gz  -> target/appdist/
python3 app/packaging/make_icon.py     # regenerate icon
/tmp/opencode/actionlint .github/workflows/*.yml   # validate workflows
```

Linux Tauri deps (for the legacy shell only): `libwebkit2gtk-4.1-dev …` (already installed).
egui build deps (CI): `libxkbcommon-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev
libxinerama-dev libgl1-mesa-dev libwayland-dev libasound2-dev pkg-config`.

## Key files (current shell)

- `app/src/main.rs` — eframe entry + `--selftest` (real probes → JSON) + `--scan` (families).
- `app/src/theme.rs` — palette, fonts, glass style, `glow`, `vertical_gradient`.
- `app/src/paint.rs` — background (smooth radial mesh), `shield_glyph`, `arc`, `sparkline`.
- `app/src/widgets.rs` — `Tone`, `card_frame`, `chip`, `switch`, `action`,
  `hold_to_confirm` (+ `HoldState`), `nav_item`, `metric`, `data_row`. **Has headless
  interaction tests.**
- `app/src/state.rs` — `AegisApp`, screens enum, jobs (mpsc + threads), audit,
  settings persistence, strip/nav/log/toasts, palette dispatch.
- `app/src/screens.rs` — command / tunnel / identity / proof / audit / doors + palette.
- `app/src/probe.rs` — reachability (SOCKS5/HTTP‑CONNECT by hand), leak scan
  (direct vs proxied IP, IPv6, DNS via edns, SNTP + HTTP‑Date drift), **geo country lookup
  + home‑country exposure**, `base64`.
- `app/src/procscan.rs` — `/proc` → processes grouped into **families** (root + all
  descendants, merged by app‑specific install dir; sub‑dir helpers merge upward; generic
  system dirs never merge). `--scan` prints them. Has tests.
- `app/src/system.rs` — host memory/cores, platform note, system proxy apply/revert
  (Linux gsettings / macOS networksetup / Windows WinINET), and **app‑scope launching**
  (`proxy_env`, `launch_with_proxy` → pid, `kill_tree`). Has tests.

## Verified facts

- Linux release: **85 MB RSS idle**, 11 MB binary, fast cold start.
- `--selftest` really detects: direct IP `63.245.219.71`, an **IPv6 leak**
  (`2a00:8c40:…`), and a **+150 min timezone mismatch** (system UTC+03:30 vs Amsterdam).
- Release `v0.4.1` (public) assets: `…_amd64.deb`, `…_linux-x86_64.tar.gz`,
  `…_windows-x64.zip`, `…_macos-universal.zip` (supersedes `v0.4.0`, whose small-window
  layout was broken).
- CI: `.github/workflows/ci.yml` (domain · supply-chain · ui · shell · **app**) and
  `release.yml` (3‑OS matrix → softprops release with `docs/RELEASE_NOTES_v0.4.1.md`).
  Packaging scripts must be invoked via `bash …` (exec bit is not reliable on macOS).
- Supply chain (`deny.toml`): path deps carry a `version` (no wildcards); `[licenses] private = true`
  skips our `publish = false` crates; allows `BSL-1.0`, `CDLA-Permissive-2.0`, `LicenseRef-UFL-1.0`;
  `chrono`/`chrono-tz` unmaintained advisories are documented in `[advisories] ignore` (no CVE).

## Shipped in v0.4.0–v0.4.1 — home-country alarm + responsive layout

**User: pick the country you are physically in; alarm separately when any trace of it leaks.**
- Core: new `countries` module (72 selectable countries; `flag()` builds the emoji from the ISO
  code; `label()`). `Settings.home_country: Option<String>` (validated) + `geo_echo_url`
  (default `https://ipwho.is/`). `report::HomeCountryFinding` + `LeakReport.home_country`.
- `probe::leak_scan`: when a home country is set, resolves the country of the **direct IP**,
  **exit IP** and **IPv6** via a geo endpoint (field‑name tolerant). Adds a `home_country` check
  row (`… EXPOSED` / `not seen` / `unconfirmed` — never a fake green) and the finding.
- Shell: a pulsing **red banner on every screen** (painted flag + name + where seen), a **HOME LEAK**
  strip chip, a distinct **Alert** audit line, and a **DISMISS / RE‑SCAN** pair. Flag is painted
  natively (`paint::flag`) — colour‑emoji flags do not rasterise in egui.
- Verified live on this machine: set home country = Germany (the real direct IP geo), ran the scan →
  banner “HOME‑COUNTRY EXPOSURE — Germany is still visible · seen via direct IP, IPv6”, audit line,
  and DISMISS/matrix row all correct.
- **Responsive layout fix** (user: “when the app shrinks the design breaks”). Added a `two_col!`
  macro so every two‑column screen stacks into one below 1000 px; the top strip drops secondary
  chips when tight; nav list scrolls under a pinned footer; log panel scales with height; palette
  and text fields clamp to available width. Min window lowered to **720×520**. Verified via X11
  resize + screenshots on all screens at 720×520 and 1500×940 — no overlap.



**A. Interactivity/feedback (user complaint: “buttons do nothing, no effects”).**
Diagnosis: normal buttons fire; the problem was hold‑to‑confirm everywhere + zero feedback.
**Resolved:**
1. ✅ `widgets.rs` rewritten: animated hover/press, hold ring+fill+live %, early‑release
   “KEEP HOLDING” hint, pulsing warn/alert chips, animated switch/nav, `spinner`,
   `progress_bar` (indeterminate ok), `banner`. Headless tests added.
2. ✅ Global **activity rail** in the top strip (spinner + job name + elapsed + sweep);
   **toasts** moved to top‑right with a timer bar; **`blocked()`** gives a not‑allowed
   cursor + amber padlock + shake + toast and routes to the gating screen (Doors).
3. ✅ Screen‑switch sweep; non‑destructive actions are plain animated `action` buttons;
   hold only for sensitive ops (grant network, apply/revert system proxy, run leak scan).

**B. App‑family tunneling (user: an app plus *all* its sub‑processes/branches).**
**Resolved (env‑level):**
1. ✅ `app/src/procscan.rs`: `/proc` → processes → **families** (root + descendants, merged
   by app‑specific install dir; sub‑dirs merge upward; generic dirs never merge); ranked by RSS.
2. ✅ `system::launch_with_proxy(exe, args, profile)` spawns the app with
   `ALL_PROXY`/`HTTP(S)_PROXY` (+lowercase) and `NO_PROXY=localhost,127.0.0.1,::1`;
   children inherit the env → whole family tunnelled for env‑honouring apps. `kill_tree`
   releases the scope.
3. ✅ New `Screen::Apps` + `screens::apps`: launch any exe with args, **Active Scopes**
   list (pid/proxy/uptime, TUNNELED chip, RELEASE), scan & list families, and an honest
   note that apps ignoring the env need packet‑level scoping (roadmap).

**C. QA (headless, real X11 events):** verified end‑to‑end — hold‑to‑grant flips the strip
to PARTIAL/EGRESS‑OPEN and audits it; leak scan shows live progress then real results
(IPv6 leak caught); launch of `/bin/sleep` shows a toast, lands in Active Scopes, and the
child really carries `ALL_PROXY=socks5://127.0.0.1:1080`. `clippy` clean; app 17 + core 43
tests green; `fmt` clean.

## Known limitations (state honestly, never fake)

- No fail‑closed kill switch yet (needs root packet filtering: nftables / WFP / Network Extension).
- Per‑app **packet‑level** scoping not implemented (env‑based launching + process‑family detection
  only; apps that ignore proxy env vars fall outside the tunnel — stated in‑app).
- macOS/Windows builds unsigned (macOS: right‑click → Open; Windows: SmartScreen).
- Hold‑to‑confirm only advances while the UI repaints (widget requests repaint while held).

## Roadmap

1. ✅ Interactivity/feedback + app‑family tunneling (shipped in v0.3.0).
2. Real kill switch + packet‑level app scoping (Linux nftables + cgroup / Windows WFP /
   macOS NECP), with elevation helper.
3. Vault (keychain + Argon2/ChaCha) for stored proxy credentials.
