# Architecture

## 1. Layers

```
┌──────────────────────────────────────────────────────────────┐
│ app/ — pure-Rust egui shell (no WebView)                     │
│  screens.rs · widgets.rs · paint.rs · theme.rs · state.rs    │
│  UI state + thin adapters only.                              │
└──────────────────────────────┬───────────────────────────────┘
                               │  direct calls (same process)
┌──────────────────────────────▼───────────────────────────────┐
│ app/src adapters                                             │
│  probe.rs   — real reachability, leak, exit-quality probes    │
│  detect.rs  — /proc + /sys observation for smart mode         │
│  procscan.rs— process families                                │
│  system.rs  — OS proxy (reversible), proxy env, launch/kill   │
└──────────────────────────────┬───────────────────────────────┘
┌──────────────────────────────▼───────────────────────────────┐
│ crates/aegis-core (pure domain — no I/O, no platform deps)   │
│  audit · clock · countries · error · features · status       │
│  policy (split tunnel) · exitq (exit quality) · env (detect) │
│  posture · proxy · report · settings · tunnel                │
│  fully unit tested · ts-rs bindings for the legacy shell     │
└──────────────────────────────────────────────────────────────┘
┌──────────────────────────────────────────────────────────────┐
│ src-tauri/ — legacy Tauri/WebKit shell (reference only)      │
└──────────────────────────────────────────────────────────────┘
```

## 2. Repository map

| Path | Responsibility |
|------|----------------|
| `app/` | The **current** pure-Rust egui app (`nerdy-prince-aegis`). |
| `app/src/probe.rs` | Real network probes: SOCKS5/HTTP handshake, IP/IPv6/DNS echo, SNTP, reputation, RDAP, exit quality. |
| `app/src/detect.rs` | Smart-mode observation: `/proc/net/tcp` listeners + fd owners, `/sys/class/net` TUNs, `/proc/net/route`. |
| `app/src/procscan.rs` | `/proc` → application families. |
| `app/src/system.rs` | OS proxy apply/revert, proxy env, launch/kill. |
| `crates/aegis-core/` | Domain logic and shared DTOs; no platform or UI deps. |
| `src/` | Legacy React UI + generated `ts-rs` bindings. |
| `src-tauri/` | Legacy Tauri shell, capabilities, CSP, commands. |
| `docs/` | Charter, security model, design system, feature contracts, state. |

## 3. State ownership

| State | Owner | Persistence |
|-------|-------|-------------|
| Settings, proxy profile, bypass policy, home country | `aegis-core::Settings` | `settings.json` in the app-data dir |
| Audit journal | `aegis-core::AuditStore` | append-only `audit.jsonl`, mode `0600` |
| Live probe results | `app::state::AegisApp` | in memory (a run copies JSON on request) |
| Secrets (planned) | OS keychain | never `localStorage`, never plain JSON |

## 4. Why the domain crate stays pure

The security-relevant decisions — split-tunnel routing, exit-quality scoring, posture
classification, detection reasoning, validation, the audit chain — live in
`crates/aegis-core` with **no sockets, no filesystem, no platform calls**. The shell
measures, hands the raw facts in, and displays the verdict. That keeps every decision
auditable and unit-tested, and means the UI can never invent a "safe" result the network
did not show.

## 5. Legacy shell

`src-tauri/` and `src/` are kept for reference (a WebKit front-end and the `ts-rs`
bindings the domain still exports). New work happens in `app/`.
