# Nerdy Prince Aegis v0.11.0 — "the verdict finally makes sense"

This release fixes the three things that made Aegis feel broken on a real, already-VPN'd
machine: it stayed on **"still leaking" forever**, its **"apply system proxy" did nothing on a
non-GNOME desktop**, and a **fail-closed ruleset could cut the VPN's own transport**. It also
tightens the honesty of the detection and the leak report.

## The verdict: a tunnel that works is no longer called "leaking"

- **The timezone is a fingerprint, not a leak.** The security verdict used to include the
  system timezone. But the whole point of a tunnel is to exit a *different* country, so the
  offset always differs — which made every scan report **Attention** and left the Connect
  button stuck on *"Connected · still leaking"* even on a perfectly clean path. The timezone
  (and the locale) now live in a separate **identity fingerprints** group: reported plainly,
  never counted as a traffic leak, and each with an action that can actually close it.
- **A matching baseline with a tunnel up is *Contained*, not *Partial*.** When the machine is
  already routed through a TUN, the "direct" probe is itself tunnelled, so the direct and exit
  IPs match for a perfectly innocent reason. That is now reported as contained (no traffic
  leak), not as a permanent warning.
- **"Existing tunnel" is informational.** The detector already verified the shape (a TUN of
  ARPHRD type 65534 that is up, a loopback proxy that answered a real handshake). Marking that
  row *unverified* made a healthy VPN look like a failed check on every scan.
- **You can close the timezone gap for real.** On Linux with admin rights, **Align clock to
  exit** sets the system timezone to match the region you exit from, so the clock stops
  identifying your real location.

## The system proxy actually applies on your desktop

- The old code only ever wrote `org.gnome.system.proxy` (gsettings). On **XFCE** or **KDE** that
  silently did nothing while reporting success — the user could not tell. Aegis now detects the
  desktop (`XDG_CURRENT_DESKTOP`, then which tool exists) and writes the right store:
  **GNOME/Cinnamon** (gsettings), **XFCE** (`xfconf-query`), **KDE** (`kwriteconfig5/6`).
- It also writes **`~/.config/environment.d/aegis-proxy.conf`**, a session drop-in read on the
  next login, so `*_PROXY` is set for the whole session on *every* desktop — the one path that
  works for CLI tools too. Reverting removes it.
- The result message names exactly which layers were written and warns that already-running
  apps, and apps that ignore the system proxy, still need the per-app scope.

## The kill switch can no longer cut your VPN

- **The tunnel's own transport is allowed out.** A fail-closed IPv4 drop that only permits
  `oifname tun0` cuts the *encrypted* packets the tunnel sends to its server over the physical
  NIC — the exact way a "kill switch" collapses the VPN it was meant to protect. `Tunnel` mode
  now also permits the tunnel **server's own address(es)** and refuses to build at all when
  they are unknown (falling back to the IPv6-only closure, and saying why), rather than emitting
  a ruleset that locks the user out.
- A new **Settings → "your VPN's server address(es)"** field takes those addresses
  (comma-separated `a.b.c.d/32`). `--print-rules` previews the exact ruleset before you grant
  root.

## Detection and honesty

- **The detection summary leads with the whole picture.** On a "VPN + proxy" machine it now
  says *"Your VPN is on (tun0) and it also exposes a SOCKS5 proxy…"* instead of starting with
  the proxy, so "which VPN is on?" is answered at a glance. The launch scan always runs (it is a
  read-only local read); **`smart_mode` is now actually honoured** — with it on, Aegis re-detects
  after every check so a client that connected since launch is reflected without a manual scan.
- **Exit-node quality is worded honestly.** The free reputation endpoint calls almost every
  datacenter/VPN address an "open proxy"; that panel now explains it is relay/datacenter
  infrastructure common to VPN exits, still a risk estimate, never a guarantee.

## Tests

- `cargo test --workspace` — **184 tests** (134 core + 50 app), including new regression tests:
  timezone is a fingerprint not a leak; a tunnelled clean path is contained; the fail-closed
  ruleset permits the server address and refuses without it; the exit-endpoint validator rejects
  injection and bare text; the containment mode needs both a tunnel and its server address.

— crafted by [Nerdy Prince](https://github.com/Nerdy-Prince) · [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)
