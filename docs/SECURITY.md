# Security Model

## 1. Trust boundaries

| Boundary | Untrusted side | Control |
|----------|----------------|---------|
| WebView ↔ Rust IPC | Renderer can be compromised by a future XSS | Strict CSP, no remote content, typed commands, exhaustive validation, capability allowlist |
| Rust ↔ OS | Platform APIs may lie or fail | Explicit error states, fail-closed policy, audit trail |
| Rust ↔ network (P6+) | Exit node, DNS, observers | Kill switch, DNS pinning, IPv6 policy, leak probes |
| Local disk | Other local users | `0600` files, OS keychain for secrets, encryption at rest |

## 2. Tauri hardening

- **Capabilities:** `core:default` plus window drag/minimize/maximize/close only.
  No `fs`, `shell`, `http`, `process`, `updater`, or `opener` plugins.
- **CSP (production):**
  ```
  default-src 'none';
  script-src 'self';
  style-src 'self';
  font-src 'self';
  img-src 'self' data: blob:;
  connect-src ipc: http://ipc.localhost;
  worker-src 'self' blob:;
  media-src 'self';
  object-src 'none';
  base-uri 'none';
  form-action 'none'
  ```
  `devCsp` adds only Vite HMR (`ws://localhost:1420`, inline styles).
- **No remote loading:** fonts and all assets are bundled. No iframes, no `eval`.
- **IPC:** every field validated in Rust. Unknown enum values fail deserialization.
  Length caps and Unicode bidi/control rejection on audit text.
- **Logging:** structured `tracing`; never log secrets, tokens, or payload bytes.

## 3. Secrets & local data

- **Now:** no secrets exist. Vault state is shown as `NOT PROVISIONED`; the app does not
  pretend a vault is sealed.
- **Planned (P6):**
  - random master key generated once, stored with `keyring` (Windows Credential
    Manager / macOS Keychain / Secret Service).
  - optional passphrase mode: Argon2id → ChaCha20-Poly1305 key wrapping.
  - per-profile records encrypted at rest; `zeroize` on drop.
  - never in `localStorage`, never in plain JSON, never in logs.

## 4. Audit chain

- Append-only JSONL in the platform app-data directory, mode `0600`.
- SHA-256 over canonical fields including `prevHash`.
- Startup verification; broken chain → visible alert and append freeze.
- No secrets in entries by construction (typed kinds + bounded strings).
- Future: optional HMAC with a keychain-held key for stronger tamper evidence, plus
  signed export bundles.

## 5. "Zero leak" honesty matrix

The app reports facts, not slogans.

| Check | P6 method | Honest state |
|-------|-----------|--------------|
| Egress IPv4/IPv6 | DNS + HTTP echo probes through and around the tunnel | Verified / Unverified / Unsupported |
| DNS | Forced resolver through tunnel; query TS resolution test | Verified / Unverified |
| WebRTC | Browser policy guidance + test page; shell cannot control every browser | Unsupported where not enforceable |
| Timezone | System API compare, DST-aware | Verified / Unverified |
| Clock drift | NTP probe; requires network consent | Verified / Unknown |
| Per-app scope | WFP / cgroups / Network Extension | Verified / Unsupported with reason |

**Fail-closed rule:** if the tunnel or kill switch state is unknown, the dashboard shows
`UNPROTECTED` in red and blocks actions that would create traffic. It never guesses.

## 6. Per-OS constraints (planned, not faked)

- **Windows:** WFP filters for per-app tunneling; `tzutil`/registry for timezone;
  elevation via a signed helper or service; WinDivert optional.
- **Linux:** `nftables` kill switch, `cgroup`/network-namespace scoping; timezone via
  `timedatectl` + polkit; no universal per-app timezone spoof without injection.
- **macOS:** Network Extension (entitlements, notarization), `systemsetup` for time;
  per-app timezone is **not** guaranteed; the UI will say so.

## 7. Supply chain & releases

- `cargo-deny` (advisories, licenses, sources), `cargo-audit` in CI.
- Locked dependency graphs (`Cargo.lock`, `package-lock.json`) committed.
- No postinstall scripts in app dependencies; review before adding.
- CI builds on all three OSes; release artifacts are signed/notarized where identities
  are configured. Unsigned local builds are labeled as such in the README.

## 8. Reporting a vulnerability

Open a private security advisory in the repository (or contact the maintainer directly).
Never include live credentials, exit-node keys, or personal traffic captures.
