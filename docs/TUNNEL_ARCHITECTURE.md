# Tunnel architecture — honest state, learned designs, and the plan

> **Read this before claiming Aegis keeps anyone safe.** As of `v0.4.1`, Aegis is a
> **proxy configurator and verifier**, not a whole-system tunnel. This document records
> the truth, what we learned from real projects, and the design we intend to build.

## 1. What Aegis actually does today (v0.4.1)

| Capability | Status | Reality |
|---|---|---|
| Configure a SOCKS5/HTTP/HTTPS proxy | ✅ real | You supply host/port/credentials. |
| Probe reachability + IP leaks | ✅ real | Direct vs proxied IP, IPv6 escape, DNS resolver, SNTP drift, timezone. |
| "Apply system proxy" | ⚠️ partial | Writes GNOME `gsettings` / macOS `networksetup` / Windows WinINET. Only **apps that honour the OS proxy** (mostly browsers). |
| Per-app scope | ⚠️ partial | Launches an app with `ALL_PROXY`/`HTTP(S)_PROXY` env vars; the **process family inherits** them. Apps that ignore the env are **not** covered. |
| Whole-system tunnel (TUN) | ❌ not built | No TUN device, no routes. |
| Kill switch (fail-closed) | ❌ not enforced | Needs packet filtering with root/admin. |
| Packet-level app scoping | ❌ not built | Env-based launching only. |

**Verdict:** turning Aegis on today does **not** tunnel every app. A user cannot yet rely on
it alone. The app itself says this (Tunnel → Kill switch: *"not enforced"*); that honesty is
deliberate and must not be replaced with a fake green.

## 2. What "tunnel everything" actually requires

1. **A TUN device** (or WireGuard interface) that captures IP packets.
2. **Routes** that send the default route into the device, so *all* apps' traffic follows.
3. **DNS control** — otherwise DNS queries leak to the local resolver.
4. **IPv6 handling** — if IPv6 isn't routed into the tunnel, it bypasses it (fail-open).
5. **A fail-closed kill switch** — a default-deny firewall rule that exists *before* the app
   starts, so a tunnel drop blocks traffic instead of leaking it.
6. **Privilege separation** — steps 1–5 need root/admin; the UI must not run privileged.

## 3. What we learned (approach, not code)

### Arman VPN (`armanlife/arman-vpn-client`, GPL-3.0) — whole-system TUN
- A small **privileged helper** (`arman-vpn-tun`) owns the TUN adapter, its routes and the
  DNS filters: Windows **service** in `Program Files`, Linux **systemd** service in `/opt`,
  macOS **launchd** daemon in `/Library/Application Support`. The **core app stays an
  ordinary unprivileged program** and talks to the helper over a local protocol
  (`internal/tunapi`).
- It runs the TUN device with **`sagernet/sing-tun`** plus a **gVisor userspace TCP/IP stack**;
  the flow handler speaks only the standard library, so a dependency update can't widen the
  privileged surface.
- **`BlockIPv6`** when the tunnel has no IPv6 — fail-closed instead of fail-open.
- **TLS fingerprint spoofing** (`uTLS`, looks like Firefox) and **TLS fragmentation** to slip
  past DPI; upstream **SOCKS5** and a **relay server** when the network blocks direct.
- **Encrypted DNS (DoH)**; **smart routing / split tunnelling** as an *exclude* list
  ("programs that bypass the VPN").
- Honest limitation it documents: only TCP 80/443/8080/8443 and a UDP range are carried.

### Per-app on Linux (three credible patterns)
| Pattern | Projects | Boundary | Notes |
|---|---|---|---|
| **netns + veth** | `mullvad-netns`, various | Independent routing, DNS, firewall | Strongest isolation; needs full lifecycle + a namespace kill switch. |
| **cgroup v2 + nftables + fwmark** | `byway`, `netscope`, `netslice` | Traffic steering by process group | Catches new processes (fanotify/proc connector); can attach running apps. Kill switch = blackhole fallback route. |
| **TUN shared via cgroup** | `netslice` (Xray TUN) | Only selected apps use the TUN | Combines a userspace tunnel with cgroup selection. |

### Cross-platform per-app
- **Windows:** WFP (Windows Filtering Platform) callout driver, or a WFP-based helper.
- **macOS:** Network Extension (`NEPacketTunnelProvider`), signed and entitled.

### Licensing note (important)
Arman VPN is **GPL-3.0**; Aegis is **MIT**. Copying GPL code into Aegis would force the whole
project to GPL. We therefore **learn the architecture and re-implement cleanly** — never paste
GPL source. This is exactly why "learn it, don't drop it in" is the right instinct.

## 4. Proposed Aegis design

```
        ┌──────────────────────────┐        unix socket / loopback (local, auth'd)
        │  aegis-app (unprivileged)│◀──────────────────────────────────────────┐
        │  egui UI · probes · audit│                                            │
        └──────────────────────────┘                                            │
                    │ spawns / controls                                        │
                    ▼                                                          │
        ┌──────────────────────────────────────────────┐                        │
        │  aegis-helper (root/admin, tiny, audited)    │────────────────────────┘
        │  · owns the TUN device + routes + DNS        │
        │  · installs the fail-closed kill switch first │
        │  · per-app selection via cgroup/nftables…     │
        │  · refuses anything outside its fixed policy  │
        └──────────────────────────────────────────────┘
```

- **Fail-closed by construction:** the kill switch rule set is loaded **before** the tunnel is
  declared up, and atomic (nftables whole-ruleset replace). If the tunnel drops, traffic is
  denied, not leaked.
- **Privilege separation:** the helper takes a fixed, validated request set (start/stop,
  interface params, per-app add/remove) — never arbitrary commands.
- **Per-app:**
  - Linux: cgroup v2 + nftables fwmark routing, with a blackhole fallback (borrowed idea).
  - Windows: WFP.
  - macOS: Network Extension.
- **DNS + IPv6:** namespace/route-scoped resolver; IPv6 either tunnelled or blocked.
- **Antispoof (optional, later):** TLS fragmentation / uTLS-style handshake mimicry.

This is **not implemented yet.** Until the helper exists, Aegis must keep saying so.

## 5. Beyond the tunnel: nationality / identity surfaces

Tunnelling hides the IP. It does **not** by itself hide everything that reveals where a person
is. Current coverage:

| Surface | Covered? | Where |
|---|---|---|
| Public IPv4 (direct vs exit) | ✅ probed | leak scan |
| IPv6 escape | ✅ probed | leak scan |
| DNS resolver identity + **leak decision** | ✅ decided | direct vs proxied resolver match ⇒ `attention` |
| Timezone / UTC offset | ✅ probed | leak scan |
| Clock drift (SNTP) | ✅ probed | leak scan |
| Home-country exposure | ✅ alarm | leak scan |
| System locale / language | 👁 read-only | `locale` check (LC_ALL/LANG) |
| WebRTC (browser) | ⛔ marked unsupported | native app; belongs to app scopes |
| TLS fingerprint (JA3/JA4) | ❌ not addressed | — |
| TCP/IP fingerprint (p0f: TTL/MTU/window) | ❌ not addressed | — |
| HTTP headers (Accept-Language, UA) | ❌ not addressed | app/browser level |
| Geolocation / WebGL / canvas (browser) | ❌ not addressed | browser level |
| EDNS Client Subnet via DNS | ❌ not addressed | — |
| Ports not carried by a proxy (SMTP/SSH/…) | ❌ not addressed | tunnel-level |

**So: no, the other surfaces are not fully covered.** The honest roadmap:
`docs/SECURITY.md` should carry this list as the per-OS honesty matrix.

## 6. Roadmap (phases)

1. **v0.4.1 (done):** proxy config + real leak probes + home-country alarm + responsive UI.
2. **Done (unreleased):** **path posture & auto-guard** (detect tunnelled/leaking/partial; react;
   do nothing if clean) + **DNS leak decision** + **locale readout** + the pure **`tunnel`
   planner** (`TunnelPlan::linux_commands`, fail-closed ordering, tested).
3. **Next:** TCP/TLS fingerprint *readout* (report only, no spoofing) so the surface is visible.
4. **Tunnel:** `aegis-helper` binary that consumes `TunnelPlan` (Linux first: TUN + nftables +
   cgroup; then Windows WFP, macOS Network Extension). Runs only with explicit root consent.
5. **Antispoof (optional):** TLS fragmentation / handshake mimicry.

Each phase ships only when a **real** probe confirms it; nothing is marked verified on faith.
