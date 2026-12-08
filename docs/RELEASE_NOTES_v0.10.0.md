# Nerdy Prince Aegis v0.10.0 — VPN detection, fixed

This release is a focused repair of **detection** and the **leak scan**, the two things that
made the app feel broken on a real machine: it could not say which VPN was on, and the scan
never finished.

## Detection: identified by what it is, not what it is called

- **A tunnel is a tunnel.** Interfaces are now judged by the kernel's reported type and the
  `IFF_UP` flag, with a name-prefix fallback — not by the name alone. A TUN device called
  `arman-vpn` (no `tun` prefix) is detected correctly; a physically-down interface is not
  mistaken for a live tunnel.
- **Every provider is listed.** One blended verdict is gone. Aegis reports the **mode**
  (`no VPN — direct`, `VPN active`, `proxy active`, `VPN + proxy`, `env proxy`) **and** every
  provider it found, each with its evidence. "Which VPN is on?" now has an answer.
- **The TUN list survives a proxy win.** Previously, when a local proxy was the adoptable
  provider, the detected interface list was discarded — which silently downgraded the
  fail-closed firewall to IPv6-only. The interface list is now always carried through.
- **Protocol is verified, not assumed.** Adopting a proxy uses the protocol that actually
  answered the handshake; an HTTP-only proxy is no longer adopted as SOCKS5.
- **False positives removed.** Listeners on the ephemeral port range (an internal RPC
  endpoint returned by a VPN client, for example) are no longer reported as proxies, and
  `[::1]` listeners from `/proc/net/tcp6` are now seen at all.

## The scan: fast, bounded, and honest

- **It terminates.** The post-connect leak check could be dropped by the job that queued it,
  leaving the button on "checking" forever. Jobs now chain correctly, and a hard deadline
  releases any run that never reports back, with a plain explanation.
- **It is quick.** The independent channels run concurrently instead of in series: a full
  scan on a live link went from over a minute (effectively never finishing) to a few seconds.
- **It no longer freezes the window.** The containment watchdog used the full observer — with
  TCP handshakes — on the UI thread every three seconds. It now uses a sysfs-only check.
- **Its verdict is correct.** A machine whose traffic is already fully tunnelled used to
  report "no security" because a direct baseline could not be measured; it can now reach
  *Verified*. Conversely, a scan that could not measure a security channel reports
  **Unverified**, never a fake green.
- **Two false leaks removed.** An equal DNS resolver is not a leak when system DNS is already
  tunnelled, and an echo endpoint that answers an IPv6-looking string over IPv4 is no longer
  reported as IPv6 exposure — the host's own address table is the authority.

## Hardening and hygiene

- One pass over `/proc` (was two full walks, including every file descriptor twice), with a
  bounded time budget so observation can never hang.
- `cargo test --workspace` now covers 178 tests, including a locking regression test for
  every bug above (the dropped verify, the stuck worker, the interface list, the ephemeral
  port, the hex `flags` parsing, the IPv6/Iv4 false positives).

## Upgrading

Replace the installed binary. Settings, the audit journal and any adopted proxy are
unchanged.

— crafted by [Nerdy Prince](https://github.com/Nerdy-Prince) · [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)
