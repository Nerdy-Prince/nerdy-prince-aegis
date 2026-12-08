# Nerdy Prince Aegis v0.8.0

**Connect is now the front door — and "not secure" only ever means a real leak.**

## The bug you hit

You connected through Lantern and Aegis still said *"not protected"*. Three separate
reasons, only one of which was a real problem:

1. **Exit reputation was failing the verdict.** A datacenter exit scores low on
   "quality", and that check was counted as a security failure. A datacenter exit with
   **no leaks is private**; how much a network owner is liked is not a leak.
2. **`egress` was never marked verified** unless the egress IP *differed* from the direct
   IP — which never happens when a VPN is already routing the whole machine. So the
   verdict could never reach "verified".
3. **Two genuine channels were open**: your **IPv6** path bypassed the tunnel entirely,
   and your **timezone** was 150 minutes off from the exit region.

## What changed

- **The verdict is now about leaks only.** `egress`, `ipv6`, `dns`, `timezone` are the
  security checks. Exit-node quality, locale and the existing-tunnel note still show up
  as information but can no longer say "you are not secure".
- **Big Connect button on Home.** Open the app → press connect → Aegis applies the proxy
  and **automatically runs a leak scan**, then settles into one of: *connecting*,
  *checking*, **connected · secure**, or **connected · still leaking** (with the exact
  channels named).
- **Auto-fix the leaks Aegis can actually close.** When the check finds a leak, the card
  offers **align timezone** (done immediately, no admin) and **copy IPv6 fix** (the exact
  command, because disabling IPv6 needs admin — Aegis will not run it silently). Fixing
  anything re-runs the check automatically.
- **Leak detail moved off the hero.** The status dial and the check matrix now live on
  **Verify**; Home is connect-first.

## Two connection modes (separate screen: **Combine**)

- **Proxy on a port** — Aegis drives traffic through its own proxy endpoint.
- **Complement my VPN** — keep your VPN, and let Aegis only close the channels it leaves
  open. It never changes your VPN's routing, and it refuses to enter complement mode if no
  tunnel is actually detected.

The Combine screen shows, from real measurement: what your VPN covers, the gaps Aegis will
close, and which channels are still open right now.

## Verified

- `cargo test --workspace` → **140 tests** (108 core + 32 app), including the new
  connect/auto-verify state machine and the "reputation is not a leak" verdict rule.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- Live on the dev box with Lantern + `tun0`: verdict is driven by `IPv6` + `timezone`
  only; `exit_quality` (datacenter 40/100) is informational, not a failure.

## Install

`.deb` / `.tar.gz` (Linux), `_macos-universal.zip`, `_windows-x64.zip`.
Your `settings.json` and audit journal are untouched.

---

MIT © [Nerdy Prince](https://github.com/Nerdy-Prince) · [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)