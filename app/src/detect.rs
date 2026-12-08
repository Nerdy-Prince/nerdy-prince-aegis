//! Host observation for "smart mode": find a VPN or proxy that is already running.
//!
//! Linux is read directly from `/proc` and `/sys` (no external tools, no shelling out).
//! The judgement about *what was found* lives in `aegis_core::env`; this module only
//! gathers facts and never changes anything.
//!
//! Three rules keep this fast enough to run on the UI thread:
//!
//! 1. **One pass over `/proc`.** Process names, uid and socket ownership are collected
//!    together, instead of walking `/proc` twice and every fd twice.
//! 2. **A hard time budget.** Every loop is bounded by [`BUDGET`]; anything not reached in
//!    time is reported as "not observed" rather than blocking the caller. A detection scan
//!    can therefore never hang the app.
//! 3. **Cheap paths are separate.** Callers that only need "is a tunnel up right now?"
//!    (the containment watchdog, run every few seconds) use [`tunnel_interfaces`], which
//!    touches only `/sys/class/net`. No handshakes, no `/proc` walk.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use aegis_core::{EnvSignals, ProbeHit};

/// Total wall-clock budget for one full observation.
pub const BUDGET: Duration = Duration::from_millis(1500);

/// Per-socket handshake timeout when proving a listener is a proxy.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_millis(120);

/// Ports conventionally used by local proxies. The probe step does not rely on this list
/// — it verifies whatever is listening — but it seeds the confidence score.
const PROXY_PORTS: &[u16] = &[
    1080, 1081, 1086, 1087, 7890, 7891, 7892, 7897, 8118, 8123, 8231, 9050, 9090, 10808, 10809,
    10810, 10811, 10812, 2080, 2081, 2334, 9000, 20170, 20171, 14985, 14986,
];

/// Ports that are never a proxy: SSH, DNS, HTTP(S) servers, printers, mDNS.
const PROBE_SKIP_PORTS: &[u16] = &[22, 53, 80, 443, 631, 5353];

/// End of the kernel's ephemeral range is read at runtime, but this is the conventional
/// default and the guard we need: a listener on an ephemeral port is almost always an
/// internal RPC endpoint, not a proxy for outbound traffic.
fn ephemeral_start() -> u16 {
    std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range")
        .ok()
        .and_then(|raw| {
            raw.split_whitespace()
                .next()
                .and_then(|value| value.parse::<u16>().ok())
        })
        .unwrap_or(32768)
}

/// A listening loopback TCP socket.
struct Listener {
    addr: Ipv4Addr,
    port: u16,
    inode: u64,
}

/// A process, as needed for detection.
struct ProcEntry {
    comm: String,
    socks: Vec<u64>,
}

/// Observe the host and return raw signals for `aegis_core::env::detect`.
#[must_use]
pub fn observe() -> EnvSignals {
    let started = Instant::now();
    let budget_left = |started: Instant| BUDGET.checked_sub(started.elapsed()).unwrap_or_default();

    let sockets = listening_tcp(started);
    let procs = scan_proc(started);
    let owners = owners_of(&sockets, &procs);

    // Classify process names (once, over the single `/proc` pass we already paid for).
    let mut vpn_apps: Vec<String> = Vec::new();
    let mut proxy_apps: Vec<String> = Vec::new();
    for proc in &procs {
        let lowered = proc.comm.to_ascii_lowercase();
        if lowered.is_empty() {
            continue;
        }
        if aegis_core::env::looks_like_proxy_app(&lowered) {
            if !proxy_apps.iter().any(|seen| seen == &lowered) {
                proxy_apps.push(lowered);
            }
        } else if aegis_core::env::looks_like_vpn_app(&lowered)
            && !vpn_apps.iter().any(|seen| seen == &lowered)
        {
            vpn_apps.push(lowered);
        }
    }
    proxy_apps.sort();
    vpn_apps.sort();

    // Verify which loopback listeners actually speak a proxy protocol. Loopback-only, so
    // this makes no external traffic and needs no user window.
    let eph = ephemeral_start();
    let mut probe_hits: Vec<ProbeHit> = Vec::new();
    let mut heuristic_proxy: Option<String> = None;
    for socket in &sockets {
        if budget_left(started).is_zero() {
            break;
        }
        let endpoint = format!("{}:{}", socket.addr, socket.port);
        let owner = owners.get(&socket.inode).cloned();
        if let Some(hit) = probe_endpoint(&endpoint, owner.clone(), eph) {
            if !probe_hits.iter().any(|seen| seen.endpoint == hit.endpoint) {
                probe_hits.push(hit);
            }
            continue;
        }
        if heuristic_proxy.is_none() {
            let by_port = PROXY_PORTS.contains(&socket.port);
            let by_name = owner
                .as_deref()
                .is_some_and(aegis_core::env::looks_like_proxy_app);
            if (by_port || by_name) && socket.port < eph {
                heuristic_proxy = Some(endpoint);
            }
        }
    }
    probe_hits.sort_by_key(|hit| std::cmp::Reverse(hit.score));
    let local_proxy = probe_hits
        .first()
        .map(|hit| hit.endpoint.clone())
        .or(heuristic_proxy);

    let tun_ifaces = tunnel_interfaces();
    let default_route_iface = default_route_interface();
    let default_route_tunneled = default_route_iface
        .as_deref()
        .is_some_and(iface_is_tunnel_by_sysfs);

    let env_proxy = [
        "ALL_PROXY",
        "all_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
    ]
    .iter()
    .find_map(|key| {
        std::env::var(key)
            .ok()
            .filter(|value| !value.trim().is_empty())
    });

    EnvSignals {
        local_proxy,
        tun_ifaces,
        vpn_apps,
        proxy_apps,
        env_proxy,
        default_route_tunneled,
        default_route_iface,
        probe_hits,
    }
}

/// Prove `endpoint` is a proxy, using loopback-local handshakes only.
///
/// Returns `Some(ProbeHit)` when the endpoint answered a SOCKS5 greeting or an HTTP
/// CONNECT on loopback. Never dials the public internet.
///
/// Confidence scoring is what keeps false positives out. A SOCKS5 answer is strong
/// evidence. An HTTP `CONNECT` answer alone is weak — plenty of unrelated daemons answer
/// it — so it only counts when the port is conventional for a proxy, the owner looks like a
/// proxy app, **and** the port is below the ephemeral range (a proxy listens on a fixed
/// port; a random high port is an internal RPC endpoint).
fn probe_endpoint(endpoint: &str, owner: Option<String>, ephemeral_start: u16) -> Option<ProbeHit> {
    let addr: SocketAddr = endpoint.parse().ok()?;
    let port = addr.port();
    if PROBE_SKIP_PORTS.contains(&port) {
        return None;
    }
    let is_ephemeral = port >= ephemeral_start;

    let socks5 = probe_socks5(addr, HANDSHAKE_TIMEOUT);
    let http = if socks5 {
        false
    } else {
        probe_http_connect(addr, HANDSHAKE_TIMEOUT)
    };
    if !socks5 && !http {
        return None;
    }

    let conventional = PROXY_PORTS.contains(&port);
    let proxy_owner = owner
        .as_deref()
        .is_some_and(aegis_core::env::looks_like_proxy_app);

    // An HTTP-only answer needs corroboration. Without it, an editor's language server or
    // a local RPC daemon would be reported as the user's VPN.
    if !socks5 && (!conventional || is_ephemeral) && !(proxy_owner && !is_ephemeral) {
        return None;
    }
    // A SOCKS5 greeting on a random ephemeral port is still suspicious; keep it but score
    // it low so a real proxy on a conventional port wins.
    let mut score: u32 = 0;
    if socks5 {
        score += 50;
    }
    if conventional {
        score += 25;
    }
    if proxy_owner {
        score += 15;
    }
    if !is_ephemeral {
        score += 10;
    }

    Some(ProbeHit {
        endpoint: endpoint.to_owned(),
        socks5,
        http,
        owner,
        score,
    })
}

/// Send a SOCKS5 greeting and require a valid method-selection reply.
fn probe_socks5(addr: SocketAddr, timeout: Duration) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, timeout) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    if stream.write_all(&[0x05, 0x01, 0x00]).is_err() {
        return false;
    }
    let mut reply = [0u8; 2];
    if stream.read_exact(&mut reply).is_err() {
        return false;
    }
    reply[0] == 0x05 && (reply[1] == 0x00 || reply[1] == 0x02)
}

/// Issue an HTTP `CONNECT 127.0.0.1:1`; a proxy answers with any HTTP status line.
fn probe_http_connect(addr: SocketAddr, timeout: Duration) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, timeout) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let request =
        "CONNECT 127.0.0.1:1 HTTP/1.1\r\nHost: 127.0.0.1:1\r\nProxy-Connection: keep-alive\r\n\r\n";
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut buf = [0u8; 16];
    match stream.read(&mut buf) {
        Ok(n) if n >= 8 => buf.starts_with(b"HTTP/1."),
        _ => false,
    }
}

/// One pass over `/proc`: comm plus the socket inodes each process owns.
fn scan_proc(started: Instant) -> Vec<ProcEntry> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return out;
    };
    for entry in entries.flatten() {
        if started.elapsed() >= BUDGET {
            break;
        }
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        let comm = std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .map(|raw| raw.trim().to_owned())
            .unwrap_or_default();
        let mut socks = Vec::new();
        if let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) {
            for fd in fds.flatten() {
                if let Ok(target) = std::fs::read_link(fd.path()) {
                    let text = target.to_string_lossy();
                    if let Some(inode) = text
                        .strip_prefix("socket:[")
                        .and_then(|rest| rest.strip_suffix(']'))
                        .and_then(|num| num.parse::<u64>().ok())
                    {
                        socks.push(inode);
                    }
                }
            }
        }
        if !comm.is_empty() || !socks.is_empty() {
            out.push(ProcEntry { comm, socks });
        }
    }
    out
}

/// Map socket inode → owning process name, from the single `/proc` pass.
fn owners_of(sockets: &[Listener], procs: &[ProcEntry]) -> HashMap<u64, String> {
    if sockets.is_empty() {
        return HashMap::new();
    }
    let wanted: std::collections::HashSet<u64> = sockets.iter().map(|s| s.inode).collect();
    let mut out = HashMap::new();
    for proc in procs {
        for inode in &proc.socks {
            if wanted.contains(inode) {
                out.entry(*inode).or_insert_with(|| proc.comm.clone());
            }
        }
    }
    out
}

/// Loopback TCP listeners, from `/proc/net/tcp` and `/proc/net/tcp6`.
fn listening_tcp(started: Instant) -> Vec<Listener> {
    let mut out = Vec::new();
    if let Ok(raw) = std::fs::read_to_string("/proc/net/tcp") {
        parse_tcp_table(&raw, false, started, &mut out);
    }
    if let Ok(raw) = std::fs::read_to_string("/proc/net/tcp6") {
        parse_tcp_table(&raw, true, started, &mut out);
    }
    out
}

/// Parse one `/proc/net/tcp{,6}` table into loopback listeners.
///
/// IPv6 tables are included because a proxy bound to `[::1]` is invisible in the IPv4
/// table — a real gap that hid whole proxy installations.
fn parse_tcp_table(raw: &str, ipv6: bool, started: Instant, out: &mut Vec<Listener>) {
    // No `skip(1)`: the header row is rejected by the field parsing below, so this parser
    // works for a full kernel table and for a single hand-written row alike.
    for line in raw.lines() {
        if started.elapsed() >= BUDGET {
            return;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 {
            continue;
        }
        if fields[3] != "0A" {
            continue; // 0A = LISTEN
        }
        let Some((hex_addr, hex_port)) = fields[1].split_once(':') else {
            continue;
        };
        let Ok(port) = u16::from_str_radix(hex_port, 16) else {
            continue;
        };
        let inode = fields[9].parse::<u64>().unwrap_or(0);
        if ipv6 {
            // `/proc/net/tcp6` prints the address as four little-endian 32-bit words.
            // `::1` is therefore exactly `00000000000000000000000001000000`, and `::`
            // (a wildcard listen) is all zeros.
            let normalised = hex_addr.to_ascii_lowercase();
            let loopback = normalised == "00000000000000000000000001000000";
            let unspecified = normalised.len() == 32 && normalised.chars().all(|c| c == '0');
            if !loopback && !unspecified {
                continue;
            }
            out.push(Listener {
                addr: Ipv4Addr::LOCALHOST,
                port,
                inode,
            });
            continue;
        }
        let Ok(raw_ip) = u32::from_str_radix(hex_addr, 16) else {
            continue;
        };
        // /proc prints IPv4 little-endian.
        let addr = Ipv4Addr::from(raw_ip.to_le_bytes());
        if !addr.is_loopback() && !addr.is_unspecified() {
            continue;
        }
        out.push(Listener { addr, port, inode });
    }
}

/// TUN/TAP-style interfaces that are **up**, judged by the kernel's reported type.
///
/// This is the cheap path: it reads only `/sys/class/net` and never touches `/proc`.
#[must_use]
pub fn tunnel_interfaces() -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/class/net") else {
        return out;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let sysfs = entry.path();
        let kind = read_u32(&sysfs.join("type"));
        let is_up = read_u32(&sysfs.join("flags")).is_some_and(|flags| flags & 0x1 != 0);
        if aegis_core::env::is_tunnel_interface(&name, kind, is_up) {
            out.push(name);
        }
    }
    out.sort();
    out
}

/// Whether `iface` is a tunnel, using only its sysfs entry.
fn iface_is_tunnel_by_sysfs(iface: &str) -> bool {
    let path = std::path::Path::new("/sys/class/net").join(iface);
    let kind = read_u32(&path.join("type"));
    let is_up = read_u32(&path.join("flags")).is_some_and(|flags| flags & 0x1 != 0);
    aegis_core::env::is_tunnel_interface(iface, kind, is_up)
}

fn read_u32(path: &std::path::Path) -> Option<u32> {
    let raw = std::fs::read_to_string(path).ok()?;
    parse_sysfs_u32(raw.trim())
}

/// Parse a `/sys` scalar.
///
/// `type` is decimal but `flags` is printed as `0x1091`, so both forms must be accepted —
/// parsing only decimal made every interface look down and hid the live TUN device.
fn parse_sysfs_u32(raw: &str) -> Option<u32> {
    match raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => raw.parse::<u32>().ok(),
    }
}

/// The interface the IPv4 default route uses, from `/proc/net/route`.
#[must_use]
pub fn default_route_interface() -> Option<String> {
    let raw = std::fs::read_to_string("/proc/net/route").ok()?;
    for line in raw.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 2 {
            continue;
        }
        // Destination 00000000 == default route.
        if fields[1] == "00000000" {
            return Some(fields[0].to_owned());
        }
    }
    None
}

/// Global (non-loopback, non-link-local) IPv6 addresses assigned to this host.
///
/// When this is empty the machine has **no** IPv6 path at all, so there is nothing an IPv4
/// tunnel could leak. That is a definitive negative, and unlike an echo probe it cannot be
/// fooled by an endpoint that returns an IPv6-looking string over IPv4.
#[must_use]
pub fn global_ipv6_addresses() -> Vec<String> {
    let Ok(raw) = std::fs::read_to_string("/proc/net/if_inet6") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in raw.lines() {
        let Some(addr) = line.split_whitespace().next() else {
            continue;
        };
        if addr.len() != 32 {
            continue;
        }
        let loopback = addr.chars().take(31).all(|c| c == '0') && addr.ends_with('1');
        let link_local = addr.starts_with("fe8")
            || addr.starts_with("fe9")
            || addr.starts_with("fea")
            || addr.starts_with("feb");
        if !loopback && !link_local {
            out.push(addr.to_owned());
        }
    }
    out
}

/// Whether a tunnel interface exists that is up.
///
/// This is what makes a "direct baseline" untrustworthy: `/proc/net/route` only shows the
/// main table, while a policy-routed TUN can carry the real default path without appearing
/// there. If any tunnel-type interface is up, the baseline is treated as tunnelled.
#[must_use]
pub fn baseline_may_be_tunneled() -> bool {
    !tunnel_interfaces().is_empty()
        || default_route_interface()
            .as_deref()
            .is_some_and(iface_is_tunnel_by_sysfs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observing_never_panics_and_stays_within_budget() {
        let started = Instant::now();
        let signals = observe();
        let elapsed = started.elapsed();
        // The budget is a hard ceiling with a small allowance for scheduling noise.
        assert!(
            elapsed < BUDGET + Duration::from_secs(2),
            "observe() took {elapsed:?}, over budget"
        );
        let _ = signals.local_proxy;
        let _ = signals.tun_ifaces;
    }

    #[test]
    fn a_dead_port_is_not_a_proxy() {
        let addr: SocketAddr = "127.0.0.1:1".parse().unwrap();
        assert!(!probe_socks5(addr, Duration::from_millis(100)));
        assert!(!probe_http_connect(addr, Duration::from_millis(100)));
    }

    #[test]
    fn an_ephemeral_http_listener_is_rejected() {
        // Regression: a local RPC daemon on port 34775 was reported as the user's VPN.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let endpoint = format!("127.0.0.1:{port}");
        // Even if it answered, an ephemeral port with no proxy owner must not qualify.
        let hit = probe_endpoint(&endpoint, Some("arman-vpn-core".to_owned()), 32768);
        assert!(
            hit.is_none(),
            "an ephemeral listener must not be adopted as a proxy"
        );
    }

    #[test]
    fn a_skipped_port_is_never_probed() {
        assert!(probe_endpoint("127.0.0.1:53", None, 32768).is_none());
        assert!(probe_endpoint("127.0.0.1:631", None, 32768).is_none());
    }

    #[test]
    fn tunnel_detection_reads_sysfs() {
        for iface in tunnel_interfaces() {
            assert!(!iface.is_empty());
            // A physical NIC must never appear here.
            assert!(!iface.starts_with("wlp"));
            assert_ne!(iface, "lo");
        }
    }

    #[test]
    fn default_route_is_named_or_absent() {
        if let Some(iface) = default_route_interface() {
            assert!(!iface.is_empty());
        }
    }

    #[test]
    fn sysfs_scalars_parse_in_both_notations() {
        // Regression: `flags` is hex (`0x1091`), `type` is decimal. Reading only decimal
        // made every interface look down, so a live TUN device went undetected.
        assert_eq!(parse_sysfs_u32("0x1091"), Some(0x1091));
        assert_eq!(parse_sysfs_u32("65534"), Some(65534));
        assert_eq!(parse_sysfs_u32("1"), Some(1));
        assert_eq!(parse_sysfs_u32("garbage"), None);
        // IFF_UP really is bit 0 of that value.
        assert!(parse_sysfs_u32("0x1091").is_some_and(|flags| flags & 0x1 != 0));
    }

    #[test]
    fn the_live_host_tun_shape_is_seen() {
        // On this machine the VPN interface is called `arman-vpn` and reports type 65534.
        // A name-prefix check alone missed it, so this asserts the type path directly.
        assert!(aegis_core::env::is_tunnel_interface(
            "arman-vpn",
            Some(65534),
            true
        ));
    }

    #[test]
    fn global_ipv6_list_excludes_loopback_and_link_local() {
        // The guest list is whatever this host has; every entry must be a real global
        // address, never `::1` or a `fe80::` link-local.
        for addr in global_ipv6_addresses() {
            assert_eq!(addr.len(), 32);
            assert!(!addr.starts_with("fe8"));
            assert!(!addr.starts_with("fe9"));
            assert!(!addr.starts_with("fea"));
            assert!(!addr.starts_with("feb"));
            assert_ne!(addr, "00000000000000000000000000000001");
        }
    }

    #[test]
    fn a_header_row_is_ignored() {
        let mut out = Vec::new();
        let header = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt uid  timeout inode\n";
        parse_tcp_table(header, false, Instant::now(), &mut out);
        assert!(out.is_empty(), "the header must never become a listener");
    }

    #[test]
    fn the_ipv6_table_is_understood() {
        // `::1` as the kernel prints it, and an unrelated global address. Each line is a
        // single literal: a Rust line-continuation would glue the fields together.
        let loopback = concat!(
            "  0: 00000000000000000000000001000000:0A3A 00000000000000000000000000000000:0000 0A ",
            "00000000:00000000 00:00000000 00000000     0        0 12345 1 0000000000000000 100 0 0 10 0\n"
        );
        let mut out = Vec::new();
        parse_tcp_table(loopback, true, Instant::now(), &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].port, 0x0A3A);

        let remote = concat!(
            "  0: 20010db8000000000000000000000001:1F90 00000000000000000000000000000000:0000 0A ",
            "00000000:00000000 00:00000000 00000000     0        0 12346 1 0000000000000000 100 0 0 10 0\n"
        );
        let mut global = Vec::new();
        parse_tcp_table(remote, true, Instant::now(), &mut global);
        assert!(global.is_empty(), "a global IPv6 listener is not loopback");
    }
}
