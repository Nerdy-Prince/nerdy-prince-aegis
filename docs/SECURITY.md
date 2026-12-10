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

## 5. Network surface (v0.6.0)

Aegis opens real sockets only after the user grants **network egress** with a deliberate
hold, and every run is audited. The endpoints are user-editable and validated:

- **IP / IPv6 / DNS echo, geolocation, reputation, RDAP, NTP** — each must be an
  `http(s)://` URL with a host (or, for NTP, a plain host/IP). `file:`, `gopher:` and
  control characters are rejected at validation time.
- **Reputation** defaults to `http://ip-api.com/json/` (its free tier has **no** HTTPS
  endpoint). This request carries **no secrets** — only a public IP being looked up — and
  the app labels the endpoint as editable, so a user who does not want it can point it
  anywhere or at nothing.
- **RDAP** queries the five RIRs to read the *registered* country/owner of the exit.
- The **exit-quality** and **smart-mode** verdicts are *estimates from measured signals*,
  and every note says so. They are never presented as a guarantee.

## 6. "Zero leak" honesty matrix

The app reports facts, not slogans.

| Check | Method | Honest state |
|-------|--------|--------------|
| Egress IPv4/IPv6 | HTTP echo probes through and around the tunnel | Verified / Unverified / Attention |
| IPv6 escape | Direct IPv6 echo reachability | Attention when reachable |
| DNS | Resolver identity through and around the tunnel | Verified / Attention / Unverified |
| Timezone | System API compare, DST-aware | **Identity fingerprint** (Verified / Attention), never a traffic leak |
| Clock drift | SNTP, with an HTTP `Date` fallback | Verified / Unverified |
| Exit quality | Reputation flags + RDAP registered country + owner | Advisory only — never fails the verdict |
| Home country | Every probe that points back home | Alert (its own banner) |
| WebRTC | Belongs to browsers; the shell states `not applicable` | Unsupported |
| Per-app scope | Env-based launch + process-family detection | Preview / Unsupported with reason |

**Leak vs fingerprint.** Only a channel that lets a **packet** escape outside the tunnel is a
`leak` and can fail the verdict (egress, IPv6, DNS). A channel that exposes *identity* without
leaking traffic (the system timezone, the locale) is a **fingerprint**: reported separately, with
its own action, and it never turns a working tunnel into "leaking". Exiting a different country
makes the timezone differ by design, so counting it as a leak made every scan red.

**Baseline rule:** when the system is *already* routed through a tunnel, an equal
 direct/exit IP is **not** reported as a leak — Aegis says the baseline is tunnelled and
 lists only the channels it could actually measure. It never invents a leak to look busy.

**Fail-closed rule:** the fail-closed ruleset is only emitted when Aegis knows both the tunnel
 interface and the tunnel **server's** address; otherwise it stays on the IPv6-only closure and
 says why, rather than cut the tunnel's own transport. If the tunnel or kill-switch state is
 unknown, the dashboard shows `NOT PROTECTED` in red and blocks actions that would create traffic.

**System-proxy rule:** `apply system proxy` writes the desktop's own store (GNOME gsettings,
 XFCE `xfconf-query`, KDE `kwriteconfig5/6`) **and** a session `environment.d` drop-in. It says
 which layers it wrote and which apps (that ignore the system proxy) still need the per-app scope.

## 7. Per-OS constraints (planned, not faked)

- **Windows:** WFP filters for per-app tunneling; `tzutil`/registry for timezone;
  elevation via a signed helper or service; WinDivert optional.
- **Linux:** `nftables` kill switch, `cgroup`/network-namespace scoping; timezone via
  `timedatectl` + polkit; no universal per-app timezone spoof without injection.
- **macOS:** Network Extension (entitlements, notarization), `systemsetup` for time;
  per-app timezone is **not** guaranteed; the UI will say so.

## 8. Supply chain & releases

- `cargo-deny` (advisories, licenses, sources), `cargo-audit` in CI.
- Locked dependency graphs (`Cargo.lock`, `package-lock.json`) committed.
- No postinstall scripts in app dependencies; review before adding.
- CI builds on all three OSes; release artifacts are signed/notarized where identities
  are configured. Unsigned local builds are labeled as such in the README.

## 9. Reporting a vulnerability

Open a private security advisory in the repository (or contact the maintainer directly).
Never include live credentials, exit-node keys, or personal traffic captures.
