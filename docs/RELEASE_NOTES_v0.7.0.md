# Nerdy Prince Aegis v0.7.0

**Fixed: Aegis now actually finds the VPN or proxy you already have running — and a TUN VPN is no longer a dead end.**

## What was wrong

Smart mode could only recognise a proxy if it listened on a *conventional* port **and** the
owning process was on a short built-in list. A client like **Lantern** opens its own loopback
proxy on a non-standard port, and with a TUN interface (`tun0`) up at the same time the
detector gave up on the proxy and reported only *"TUN VPN"* — which is not adoptable. Result:
no *adopt* button anywhere, and the whole feature looked broken.

## What's fixed

- **Verified proxy detection.** Aegis now probes every loopback listener with a local-only
  handshake (a SOCKS5 greeting, or an HTTP `CONNECT` to `127.0.0.1`) and adopts whatever
  genuinely answers as a proxy — no port guessing required. Tested live against Lantern:
  it finds `127.0.0.1:14986` and offers to adopt it.
- **A TUN no longer hides a proxy.** When a proxy *and* a TUN are both up, the proxy wins
  (it is the thing Aegis can actually use), and the TUN is reported as a gap to watch.
- **No more false positives.** Editor/language-server daemons that answer `CONNECT` are no
  longer mistaken for a tunnel.
- **Lantern, Arman, Tor, privoxy** and friends are recognised by name.
- **The button is where you can see it.** A new **"Existing VPN or proxy"** card appears on
  **Home** and **Verify** with a one-tap **"use this as my proxy"**. It also runs
  **automatically on launch** (read-only, local) — you no longer have to go hunting in
  Settings. Still available in the command palette and in Settings.
- **Smart mode is on by default.**

## Safety

Detection is read-only and entirely local: it reads `/proc`, checks interfaces, and does
loopback-only handshakes. It never opens an external socket and never changes system routing
by itself. Adopting only fills in the proxy profile — the action is still yours.

## Verified

- `cargo test --workspace` → **135 tests pass** (108 core + 27 app), including new cases for a
  verified-proxy-beats-TUN classification and a headless render test of the new card.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `nerdy-prince-aegis --detect` run against a live Lantern + `tun0` host → `kind: local_proxy`,
  `target: 127.0.0.1:14986`, `canAdopt: true`.

## Install

- **Linux:** `nerdy-prince-aegis_0.7.0_amd64.deb` or `_linux-x86_64.tar.gz`
- **macOS:** `_macos-universal.zip` (Intel + Apple Silicon)
- **Windows:** `_windows-x64.zip`

Your existing `settings.json` and audit journal are untouched by the upgrade.

---

MIT © [Nerdy Prince](https://github.com/Nerdy-Prince) · [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)
