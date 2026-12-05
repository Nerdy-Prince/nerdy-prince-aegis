# Feature Contracts (P6+)

Each feature is a `ShieldFeature` adapter plus validated IPC. The dashboard shows a
scaffolded card until the adapter reports `Ready`. No feature may claim a check it did
not actually perform.

## Feature 1 — System Tunnel

**Outcome:** all machine traffic exits through a chosen region; if the tunnel drops,
traffic stops (fail closed).

**Pieces**

- Engine adapter (sing-box or equivalent) launched as a supervised sidecar/helper.
- TUN/TAP or transparent proxy with explicit DNS takeover.
- Kill switch: nftables (Linux), WFP (Windows), pf/Network Extension (macOS).
- IPv6 policy: route through the tunnel or block, never fall back silently.
- Leak probes: IPv4/IPv6 echo, DNS resolution identity, UDP, MTU behavior.
- Elevation: signed helper/service; the WebView never runs privileged commands.

**Commands (planned):** `tunnel_status`, `tunnel_connect`, `tunnel_disconnect`,
`tunnel_panic`, `tunnel_verify`.

**UI states:** Disconnected / Connecting / Connected (verified) / Degraded (leak found) /
Unknown (fail closed). Every transition is audited.

**Hard truths:** no engine ships in this milestone; desktop OS firewalls can be
disabled by admins; the app must display "unknown" instead of "safe" in conflicts.

## Feature 2 — Clock & Identity Sync

**Outcome:** timezone, UTC offset, locale, and clock drift agree with the exit region, so
servers and apps do not see contradictory claims.

**Pieces**

- Detect system timezone/locale/clock.
- Compute target-region offset (DST-aware) and drift from an NTP probe (with consent).
- Apply system timezone/locale through native APIs, with per-OS capability notes.
- Re-verify after apply; detect external changes.
- Per-app timezone spoofing is explicitly **not** promised where it requires injection.

**Commands (planned):** `identity_status`, `identity_preview`, `identity_apply`,
`identity_revert`.

**UI states:** In sync / Drift / Partially applied / Unsupported (with reason and
manual instructions).

## Feature 3 — Application Tunnel

**Outcome:** a single app (for example a browser) uses a selected tunnel and identity
profile while the rest of the machine stays untouched.

**Pieces**

- App discovery and explicit selection (no silent wildcard rules).
- Windows: WFP filter by app path/SID; Linux: cgroup v2 + network namespace;
  macOS: Network Extension content filter (entitlements + notarization required).
- Profile = exit region + DNS + timezone/locale + proxy settings.
- Per-app verification: launch probe under the same scope, compare egress and headers.
- Clean teardown and a visible "scope active" indicator.

**Commands (planned):** `app_scope_list`, `app_scope_apply`, `app_scope_revoke`,
`app_scope_verify`.

**Hard truths:** macOS per-app tunneling needs signed entitlements; Linux depends on
cgroup v2 and root helper; Windows needs elevation. Unsupported combinations show an
explicit red/gold state, never a fake green.

## Cross-cutting UX

1. **Proof panel:** timestamped matrix of every check with `Verified / Unverified /
   Unsupported / Simulated` and an export bundle (audit + report + app version).
2. **Fail-closed banner:** if state is unknown, a red persistent strip says
   `UNPROTECTED — traffic blocked` and links to diagnostics.
3. **Kill switch panic action:** hold-to-confirm, immediate, audited, always available
   from the palette.
4. **Consent envelope:** each network feature requires a one-time explicit permission,
   visible permanently in the permission panel.
5. **Undo:** configuration changes keep a 10-second undo and an audit entry; tunnel
   teardown is immediate.

## Data model sketch

```rust
struct Profile {
    id: Uuid,
    label: String,
    region: RegionProfile,
    engine: EngineKind,
    dns: DnsPolicy,
    kill_switch: bool,
    app_scope: Option<AppScope>,
}

struct Verification {
    profile_id: Uuid,
    at: DateTime<Utc>,
    checks: Vec<LeakCheck>,
    verdict: Verdict,
    engine_version: String,
}
```

The existing demo types (`RegionProfile`, `LeakCheck`, `FeatureCard`) are the stable
starting points; all additions remain `#[derive(TS)]` so the frontend cannot drift.
