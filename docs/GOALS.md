# Nerdy Prince Aegis — Product Charter

> **Persian mission line:** آجیس برای این ساخته می‌شود که هیچ‌کس به‌خاطر مرز، زبان، ساعت یا
> موقعیت جغرافیایی‌اش مورد آزار قرار نگیرد؛ و هیچ‌چیز بدون اجازهٔ صریح کاربر از دستگاه بیرون نرود.

## 1. Identity

**Nerdy Prince Aegis** is a local-first desktop command center for people living under
extraterritorial sanctions and network discrimination. It keeps four things coherent:

1. **Network path** — where traffic actually exits.
2. **Time & locale** — what the machine claims about *when* and *where* it is.
3. **Application scope** — which app gets which path and which identity.
4. **Evidence** — what the user can verify, timestamped, without trusting marketing copy.

The visual world is *Cyberpunk Radio Demon*: 1930s broadcast glamour fused with neon
night-city HUD. Red is identity and energy. Brass is authority and craft. Cyan is
**confirmed** safety only. The tone is theatrical, never mocking.

## 2. User promise

> "Everything is in order. You're in control."

A user must always be able to answer, in one glance:

- Am I protected right now?
- What did the app just do?
- What changed, and can I undo it?
- What is *not* guaranteed on this OS and this app?

## 3. Invariants (non-negotiable)

| # | Invariant | Enforcement |
|---|-----------|-------------|
| 1 | **Fail closed** | Unknown tunnel/identity state renders as UNPROTECTED and blocks high-risk paths; never "probably fine". |
| 2 | **No silent egress** | No telemetry, no remote code, no hidden update checks. Network features require explicit consent. |
| 3 | **One privileged boundary** | All OS/network work lives in Rust. The WebView calls validated IPC only. |
| 4 | **Nothing hidden** | Every state change is audited and visible; destructive actions are reversible or require deliberate hold. |
| 5 | **Honest claims** | Every check is `Verified / Unverified / Unsupported / Simulated`. No blanket "100% leak-free" claim. |
| 6 | **Local-first** | Works offline; encrypted-at-rest data; secrets in the OS keychain, never localStorage. |
| 7 | **Accessible by construction** | Keyboard-first, visible focus, reduced-motion and Low FX fallbacks, calm error copy. |
| 8 | **Original brand** | No copied characters, logos, or artwork. "Nerdy Prince" and the Aegis monogram stay consistent across every build. |

## 4. Scope for this milestone

**Built now**

- Tauri 2 shell with strict CSP and minimal capabilities.
- Pure Rust domain crate: audit hash chain, status derivation, clock alignment, feature registry.
- Design system: tokens, typography, panels, buttons, hold-to-confirm, status strip,
  ticker, palette, modal, toggles, toasts.
- Three.js background + hero emblem with shader post-processing, Low FX and
  reduced-motion fallbacks.
- One fully polished **Command Center** dashboard wired to real Rust commands with
  **clearly labeled simulated** security checks.
- Navigation to scaffolded screens (Tunnels, Identity, Apps, Proof, Audit).
- Docs, tests, CI, and a three-OS release workflow.

**Deliberately not built yet**

- Real tunnel engine and kill switch.
- Real timezone/locale mutation.
- Real per-app tunneling.
- Real leak probes or NTP measurement.
- Vault provisioning (keychain + passphrase) — the UI shows honest
  `NOT PROVISIONED` until it exists.

## 5. Feature roadmap (detail in `FEATURES.md`)

| Phase | Feature | User outcome |
|-------|---------|--------------|
| P6 | **System Tunnel** | Whole machine exits through a chosen region; fail-closed kill switch; DNS/IPv6 leak guards. |
| P7 | **Clock & Identity Sync** | Timezone, offset, locale, and measured clock drift agree with the exit region. |
| P8 | **Application Tunnel** | One app (e.g. a browser) gets its own tunnel + identity profile, verified independently. |
| P9 | **Proof Center** | Repeatable, exportable leak-test matrix and independent verification guidance. |

## 6. Anti-goals

- No "military-grade", "untraceable", or "100% safe" marketing.
- No silent auto-update channel, no crash uploads, no analytics SDK.
- No code injection into third-party apps to fake per-app timezones; unsupported
  cases are stated plainly.
- No dark patterns: no pre-checked consent, no scary countdowns, no hiding failures.

## 7. Success metrics

- **Truthfulness:** 100% of dashboard security indicators map to a real backend state
  or a visible `SIMULATED` badge.
- **Performance:** cold start < 1.2 s (measured ~0.85 s on Linux). Memory is
  WebKit-dominated: ~340 MB PSS (~505 MB RSS summed) with FX on, ~300 MB PSS with
  Low FX — the 3D scene itself costs almost nothing. Tracked per platform; see
  `DISTRIBUTION.md`. A pure-Rust shell (egui/Bevy) would be the only path to < 100 MB.
- **Security:** CSP with no remote origins, zero non-core capabilities, `cargo-deny`
  clean, audit chain tamper test passing.
- **Accessibility:** full keyboard path to every action, focus-visible everywhere,
  reduced-motion honored, AA contrast for body text.
- **Recoverability:** every demo mutation has an undo path and an audit entry.

## 8. Decision log

| Date | Decision | Why |
|------|----------|-----|
| 2026-12 | React 19 + Zustand, no UI kit | Component rigor and a11y speed without design compromise. |
| 2026-12 | `ts-rs` generated contracts | One source of truth; no drift between Rust and TS. |
| 2026-12 | Audit chain in SHA-256, not encrypted | Integrity is the requirement; no secrets in log text. |
| 2026-12 | Two WebGL contexts (ambient + hero) | Pixel-perfect layout anchoring, separately disposable. |
| 2026-12 | Demo checks labeled `simulated` | Build trust now; never fake a green check. |
