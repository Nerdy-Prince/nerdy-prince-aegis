# Aegis — project state (single source of truth)

Keep this file current. Everything needed to continue the project lives here or in the repo.

## Identity

- **Product:** Nerdy Prince Aegis — local-first identity/tunnel command center for people
  under network discrimination (Iran/China/Russia). GitHub `Nerdy-Prince`,
  X `Nerdy_Prince1`.
- **Repo (public):** `github.com/Nerdy-Prince/nerdy-prince-aegis`
- **Workspace path:** `/home/nerdy-prince/Documents/Default Project/nerdy-prince-aegis`
- **Version:** workspace `0.11.0` (tag `v0.11.0`).
- **Design:** calm slate (see `docs/DESIGN_SYSTEM.md`). One indigo brand hue; **green =
  confirmed safety only**; amber = warning; red = danger. Fonts: Inter + Space Mono
  (bundled). No neon, no glow spam.

## Workspace members

| Member | What | Stack | Memory |
|--------|------|-------|--------|
| `app/` | **Current shell** `aegis-app`, bin `nerdy-prince-aegis` | pure Rust · egui/eframe **0.29.1** | ~50–85 MB |
| `crates/aegis-core/` | Pure domain: audit, clock, regions, countries, report, settings, **proxy**, **posture**, **policy**, **exitq**, **env**, status, tunnel | pure Rust, 104 tests | — |
| `src-tauri/` | **Legacy** Tauri/WebKit shell (kept for reference) | Tauri 2 | ~300 MB |

## Shipped in v0.11.0 — the verdict finally makes sense

The three things that made Aegis feel broken on a real, already-VPN'd machine.

- **`posture::Posture` gained `identity: Vec<String>`**, separate from `leaks`. The timezone
  moved out of `SECURITY_CHECKS` in `probe.rs` into this group. Exiting a different country
  makes the offset differ by design, so counting it as a leak left every scan `Attention` and
  the Connect button stuck on "still leaking". A tunnelled clean path is now `Contained`.
- **`system::apply_linux` writes the right desktop store.** It detects the desktop
  (`XDG_CURRENT_DESKTOP`, then which tool exists) and writes gsettings (GNOME), `xfconf-query`
  (XFCE), or `kwriteconfig5/6` (KDE), **plus** `~/.config/environment.d/aegis-proxy.conf` for the
  whole session. The old code only wrote gsettings and silently no-op'd elsewhere.
- **`contain::Containment` gained `exit_endpoints`.** A fail-closed IPv4 drop must let the
  tunnel's own encrypted transport reach its server, or it collapses the VPN. `Tunnel` mode now
  permits those addresses and **refuses** (staying IPv6-only, with a reason) when they are
  unknown. `Settings.tunnel_endpoints` holds them; a Settings field edits them; `--print-rules`
  previews the result.
- **`smart_mode` documented honestly**, and the detection summary leads with the whole picture
  ("Your VPN is on (tun0) and it also exposes a SOCKS5 proxy…"). The launch detection scan
  always runs (it is a read-only local read); `smart_mode` governs the extra periodic re-scan.
- **"Existing tunnel" is informational** (`Verified` when a TUN is up, not `Unverified`).

## Shipped in v0.6.0 — a ground-up redesign

### Domain (pure, unit-tested — `crates/aegis-core`)
- **`policy` (new):** split-tunnel decision engine. `BypassPolicy::decide(host, ip) ->
  RouteDecision` with precedence allow-rule → bypass-CIDR → bypass-domain (longest suffix) →
  country-TLD → default tunnel; loopback/private always direct. Validated rules; CIDR
  matching for v4/v6; domain normalisation. 9 tests.
- **`exitq` (new):** exit-node quality. `classify(&ExitSignals) -> ExitQuality` scores an
  exit from reputation flags (proxy/hosting/vpn/tor), the registry-vs-geo country
  mismatch, and the network owner name. Notes explain the score. 5 tests.
- **`env` (new):** smart-mode detection model. `detect(&EnvSignals) -> Detected` classifies
  a pre-existing local proxy / TUN VPN / VPN app / env proxy and lists the gaps Aegis can
  close; `adopt_endpoint` converts an adoptable proxy to `host:port`. 6 tests.
- **`posture`:** `PostureSignals.baseline_tunneled` — when the system is already routed
  through a tunnel, an equal direct/exit IP is **not** reported as a leak. +1 test.
- **`settings`:** new fields `reputation_echo_url` (default `http://ip-api.com/json/`),
  `rdap_echo_url`, `guard_interval`, `smart_mode`, `bypass: BypassPolicy`,
  `keep_system_proxy`. `validated()` now checks endpoints are `http(s)` with a host.
- **`report`:** `LeakReport` carries `exit_quality` and `detected`.

### Shell (`app/src`)
- **Complete visual redesign** — new `theme` (calm slate palette, Inter + Space Mono), new
  `paint` (soft wash, dot grid, shield-with-check mark), rewritten `widgets` (+ `segmented`).
- **New screen structure:** Home · Connection · Split tunnel · Apps · Identity · Verify ·
  Journal · Settings. Home is plain-language; Advanced toggle reveals endpoints + module map.
- **Split-tunnel screen** — per-country switches, domain/CIDR add-remove, and a live
  "test the policy" route preview with the human reason.
- **Smart mode** — `detect::observe()` reads `/proc`/`/sys` (listening loopback proxies,
  TUN/TAP interfaces, VPN process names, proxy env) and the Settings screen shows the
  verdict + gaps with a one-click "adopt as my proxy".
- **Exit-node quality panel** on Verify — live reputation + RDAP registered country +
  network owner; classified and scored.
- **Auto-guard** now honours a repeat interval (5 min / 15 min / hour / launch).
- **Probe engine** (`probe.rs`): real reputation lookup (ip-api `fields`), RDAP over the
  five RIRs (ARIN vCard label → country name → code), exit-quality wiring, and the
  `baseline_tunneled` false-leak fix.
- **`detect.rs` (new):** Linux `/proc/net/tcp` listeners + `/proc/<pid>/fd` socket owners,
  `/sys/class/net` TUN detection (by name and `type == 65534`), `/proc/net/route`.
- **`system.rs`:** the OS-proxy bypass list now folds in the split-tunnel countries
  (as TLDs), domains and CIDRs; `proxy_env` uses the same list for `NO_PROXY`; app launch
  requires an absolute path.

## Build / run / verify

```bash
cd "…/nerdy-prince-aegis"
cargo run -p aegis-app                     # run the shell
cargo run -p aegis-app -- --selftest       # headless real probes -> JSON
cargo run -p aegis-app -- --detect         # headless smart-mode detection -> JSON
cargo run -p aegis-app -- --scan           # headless process-family table
AEGIS_DATA_DIR=/tmp/x … --selftest         # use an alternate settings dir
cargo test --workspace                     # 127 tests
cargo clippy --workspace --all-targets     # must be clean
cargo fmt --all -- --check
./app/packaging/build-linux.sh             # .deb + .tar.gz  -> target/appdist/
```

## Verified live on this machine (v0.6.0)

- `--detect`: found the real local proxy `127.0.0.1:10810` **and** the `arman-vpn` TUN
  interface; classified as `local_proxy`, adoptable, with both gaps listed.
- `--selftest` against `socks5://127.0.0.1:10810`: reachability **ok (~200 ms)**; direct IP
  and exit IP both `63.245.x` (this box is already on a tunnel, so the posture correctly
  says "baseline is tunnelled" instead of a false leak); **IPv6 escape** and **DNS** flagged;
  home country `IR` **not seen**.
- Exit-node quality, live: **`datacenter · 40/100`**, notes
  *"Network owner reads as infrastructure: Mozilla Corporation · MOZILLA-FIREFOX-VPN"* —
  i.e. the exact `registered country = US` observation that started this thread is now
  surfaced automatically.
- All 8 screens render (screenshots in the conversation artifacts); 127 tests pass; clippy
  clean.

## Platform support (honest matrix)

| OS | Arch | Artifact | Signed | Verified how |
|----|------|----------|--------|--------------|
| **Linux** | x86_64 | `.deb` + `.tar.gz` | n/a | built + run + screenshotted on the author's machine |
| **Windows** | x86_64 | `.exe` in `.zip` | unsigned (SmartScreen warn) | cross-compiled by CI; no GUI console (`windows_subsystem = "windows"`) |
| **macOS** | arm64 **+** x86_64 | `.app` in `.zip` | ad-hoc signed (right-click → Open) | CI builds both targets and `lipo`s them into one **universal** binary |

- **No arm64 Linux artifact** yet (x86_64 only) — build from source.
- macOS/Windows builds come from CI and are **not run on real hardware by the author**;
the macOS builder now proves universality with `lipo`, and Windows cross-compiles cleanly.
- `scripts/install-desktop-shortcut.sh` installs to `~/.local` and adds a desktop +
menu launcher on Linux.

## Known limitations (state honestly, never fake)

- No fail-closed kill switch yet (needs root packet filtering: nftables / WFP / Network
  Extension). The OS proxy + split-tunnel bypass are set, but packets are not policed.
- Per-app **packet-level** scoping not implemented (env-based launching + family detection
  only; apps that ignore proxy env vars fall outside the tunnel — stated in-app).
- macOS/Windows builds unsigned (macOS: right-click → Open; Windows: SmartScreen).
- The reputation default is HTTP (ip-api free tier has no HTTPS); it carries no secrets,
  only a public IP being looked up.

## Roadmap

1. ✅ Split tunnel, smart mode, exit quality, redesign (shipped in v0.6.0).
2. Real kill switch + packet-level app scoping (Linux nftables + cgroup / Windows WFP /
   macOS NECP), with an elevation helper.
3. Vault (keychain + Argon2/ChaCha) for stored proxy credentials.