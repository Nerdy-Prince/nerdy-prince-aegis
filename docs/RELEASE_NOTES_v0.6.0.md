# Nerdy Prince Aegis — v0.6.0

**A ground-up redesign and a much deeper security engine.**
"Nothing is claimed safe until a real probe proves it."

## The look

The neon cyberpunk glass is gone. v0.6.0 is **calm slate**: a deep quiet background, one
restrained indigo accent, and a strict colour language where **green means a real probe
passed**. The hero screen is plain-language and simple; everything technical is one click
away and marked *Advanced*. The Aegis mark is a shield with a soft check.

## New capabilities

### Split tunnel — "don't tunnel my own country" (on/off)
Keep any country — or any site or address range — **off** the tunnel while everything else
stays tunnelled. Pick countries by code, add domain suffixes (`example.ir`) and CIDRs
(`203.0.113.0/24`), or force a host back onto the tunnel. A **live route preview** shows
exactly where a host would go and *why* (`country_tld`, `bypass_domain`, …). Loopback and
private ranges are always direct.

### Smart mode — detect an existing VPN/proxy
Aegis watches the machine for a tunnel that is **already** running: a local SOCKS/HTTP
proxy, a TUN/TAP interface, a known VPN client, or proxy environment variables. It explains
the verdict and the gaps (`Browser WebRTC and DNS can still leak…`) and, when the provider
is a local proxy, offers a one-click **adopt as my proxy**.

### Exit-node quality
The Verify screen now scores your actual exit: reputation flags (proxy / hosting / VPN /
Tor), the **registered country from the RIR registry** vs geolocation, and the network
owner. On this machine it reports, truthfully:
`datacenter · 40/100 — "Network owner reads as infrastructure: Mozilla Corporation · MOZILLA-FIREFOX-VPN"`.

### Smarter, quieter checks
- When your system is **already** routed through a tunnel, an equal direct/exit IP is no
  longer screamed as a "leak" — Aegis says the baseline is tunnelled and lists the channels
  it *can* measure (IPv6, DNS, timezone).
- Auto-guard can now repeat (5 min / 15 min / hour, or launch only).
- The OS-proxy bypass list and per-app `NO_PROXY` now fold in your split-tunnel rules.

## Engineering

- **Four new pure, unit-tested domain modules** in `crates/aegis-core`:
  `policy` (split-tunnel), `exitq` (exit quality), `env` (detection model), and a hardened
  `posture` (baseline-aware). All validation is pure and total.
- **127 tests**, `clippy -D warnings` clean, `fmt` clean.
- Settings are validated (endpoints must be `http(s)` with a host) and the journal stays
  append-only and hash-chained.
- Still **pure Rust, no web engine, no telemetry, no remote code**.

## Verified live

`--selftest` and `--detect` were run against the real local proxy
(`socks5://127.0.0.1:10810`): reachability ok, IPv6 escape and DNS flagged, home country
not leaked, existing TUN detected, and the exit correctly scored as datacenter/VPN.

## Full changelog

See `docs/STATE.md` and the diff from `v0.5.0`.

---

**Nerdy Prince Aegis** · crafted by **[Nerdy Prince](https://github.com/Nerdy-Prince)** ·
[GitHub](https://github.com/Nerdy-Prince/nerdy-prince-aegis) · [X @Nerdy_Prince1](https://x.com/Nerdy_Prince1)