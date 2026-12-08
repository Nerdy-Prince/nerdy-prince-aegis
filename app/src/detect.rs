//! Host observation for "smart mode": find a VPN or proxy that is already running.
//!
//! Linux is read directly from `/proc` and `/sys` (no external tools, no shelling out).
//! The judgement about *what was found* lives in `aegis_core::env`; this module only
//! gathers facts and never changes anything.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use aegis_core::{EnvSignals, ProbeHit};

/// Ports conventionally used by local proxies. The probe step below does not rely on this
/// list — it verifies whatever is listening — but it helps pick a heuristic winner.
const PROXY_PORTS: &[u16] = &[
    1080, 1081, 1086, 1087, 10808, 10809, 10810, 10811, 10812, 2080, 2081, 2334, 7890, 7891, 7892,
    7897, 8118, 8123, 8231, 9000, 9050, 9090, 20170, 20171, 14985, 14986, 5353,
];

/// A listening loopback TCP socket.
struct Listener {
    addr: Ipv4Addr,
    port: u16,
    inode: u64,
}

/// Observe the host and return raw signals for `aegis_core::env::detect`.
#[must_use]
pub fn observe() -> EnvSignals {
    let sockets = listening_tcp();
    let owners = socket_owners();
    let processes = process_names();

    let mut vpn_apps: Vec<String> = Vec::new();
    let mut proxy_apps: Vec<String> = Vec::new();
    for (name, _pid) in &processes {
        let lowered = name.to_ascii_lowercase();
        if vpn_apps.iter().any(|v| v == &lowered) || proxy_apps.iter().any(|v| v == &lowered) {
            continue;
        }
        if aegis_core::env::looks_like_proxy_app(&lowered) {
            proxy_apps.push(lowered);
        } else if aegis_core::env::looks_like_vpn_app(&lowered) {
            vpn_apps.push(lowered);
        }
    }
    if !proxy_apps.is_empty() {
        proxy_apps.sort();
        proxy_apps.dedup();
    }
    if !vpn_apps.is_empty() {
        vpn_apps.sort();
        vpn_apps.dedup();
    }

    // Verify which loopback listeners actually speak a proxy protocol. This is local
    // loopback-only (a SOCKS5 greeting and a CONNECT to ourselves), so it makes no
    // external traffic and needs no window; the UI still gates real probes separately.
    let mut probe_hits: Vec<ProbeHit> = Vec::new();
    let mut heuristic_proxy: Option<String> = None;
    for socket in &sockets {
        let endpoint = format!("{}:{}", socket.addr, socket.port);
        let owner = owners.get(&socket.inode).cloned();
        let hit = probe_endpoint(&endpoint, owner.clone());
        if let Some(hit) = hit {
            if !probe_hits.iter().any(|h| h.endpoint == hit.endpoint) {
                probe_hits.push(hit);
            }
            continue;
        }
        if heuristic_proxy.is_none() {
            let by_port = PROXY_PORTS.contains(&socket.port);
            let by_name = owner
                .as_deref()
                .is_some_and(aegis_core::env::looks_like_proxy_app);
            let owned_by_proxy = owner
                .as_deref()
                .is_some_and(aegis_core::env::looks_like_proxy_app);
            if by_port || by_name || owned_by_proxy {
                heuristic_proxy = Some(endpoint);
            }
        }
    }
    // Prefer the most believable verified proxy over the heuristic one.
    probe_hits.sort_by_key(|hit| std::cmp::Reverse(hit_score(hit)));
    let local_proxy = probe_hits
        .first()
        .map(|h| h.endpoint.clone())
        .or(heuristic_proxy);

    let tun_ifaces = tun_interfaces();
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
        default_route_tunneled: default_route_uses_tunnel(),
        probe_hits,
    }
}

/// Ports not worth probing for a proxy (resolvers, printers, SSH, web servers).
const PROBE_SKIP_PORTS: &[u16] = &[22, 53, 80, 443, 631, 5353];

/// Try to prove `endpoint` is a proxy, using loopback-local handshakes only.
///
/// Returns `Some(ProbeHit)` when the endpoint answered a SOCKS5 greeting or an HTTP
/// CONNECT on `127.0.0.1`. Never dials the public internet.
///
/// An **HTTP-only** answer is only accepted when the port is conventional for a proxy or
/// the owner looks like a proxy app; several unrelated daemons answer `CONNECT` (e.g. an
/// editor's language server) and must not be mistaken for a tunnel.
fn probe_endpoint(endpoint: &str, owner: Option<String>) -> Option<ProbeHit> {
    let addr: SocketAddr = endpoint.parse().ok()?;
    if PROBE_SKIP_PORTS.contains(&addr.port()) {
        return None;
    }
    let timeout = Duration::from_millis(300);

    let socks5 = probe_socks5(addr, timeout);
    let http = if socks5 {
        false
    } else {
        probe_http_connect(addr, timeout)
    };
    if !socks5 && !http {
        return None;
    }
    let conventional = PROXY_PORTS.contains(&addr.port());
    let proxy_owner = owner
        .as_deref()
        .is_some_and(aegis_core::env::looks_like_proxy_app);
    if !socks5 && !conventional && !proxy_owner {
        // An HTTP CONNECT from something that is not obviously a proxy — ignore it.
        return None;
    }
    Some(ProbeHit {
        endpoint: endpoint.to_owned(),
        socks5,
        http,
        owner,
    })
}

/// Rank a verified hit so the most believable proxy is chosen first.
///
/// Higher is better: a SOCKS5 handshake is strong; a conventional port or a
/// proxy-looking owner each add confidence.
fn hit_score(hit: &ProbeHit) -> u32 {
    let mut score = 0;
    if hit.socks5 {
        score += 4;
    }
    if let Some(port) = hit
        .endpoint
        .rsplit_once(':')
        .and_then(|(_, p)| p.parse::<u16>().ok())
    {
        if PROXY_PORTS.contains(&port) {
            score += 3;
        }
    }
    if hit
        .owner
        .as_deref()
        .is_some_and(aegis_core::env::looks_like_proxy_app)
    {
        score += 3;
    }
    score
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

/// All processes as `(comm, pid)`, best effort. Reads `/proc/<pid>/comm`.
fn process_names() -> Vec<(String, u32)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return out;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        if let Ok(comm) = std::fs::read_to_string(format!("/proc/{pid}/comm")) {
            let comm = comm.trim().to_owned();
            if !comm.is_empty() {
                out.push((comm, pid));
            }
        }
    }
    out
}

/// Loopback TCP listeners from `/proc/net/tcp`.
fn listening_tcp() -> Vec<Listener> {
    let mut out = Vec::new();
    let Ok(raw) = std::fs::read_to_string("/proc/net/tcp") else {
        return out;
    };
    for line in raw.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 {
            continue;
        }
        let state = fields[3];
        if state != "0A" {
            // 0A = LISTEN
            continue;
        }
        let Some((hex_addr, hex_port)) = fields[1].split_once(':') else {
            continue;
        };
        let Ok(port) = u16::from_str_radix(hex_port, 16) else {
            continue;
        };
        let Ok(raw_ip) = u32::from_str_radix(hex_addr, 16) else {
            continue;
        };
        // /proc prints IPv4 little-endian.
        let addr = Ipv4Addr::from(raw_ip.to_le_bytes());
        if !addr.is_loopback() && !addr.is_unspecified() {
            continue;
        }
        let inode = fields[9].parse::<u64>().unwrap_or(0);
        out.push(Listener { addr, port, inode });
    }
    out
}

/// Map socket inode → owning process name, by scanning `/proc/<pid>/fd`.
fn socket_owners() -> HashMap<u64, String> {
    let mut out = HashMap::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return out;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        let comm = std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .map(|c| c.trim().to_owned())
            .unwrap_or_default();
        let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
            continue;
        };
        for fd in fds.flatten() {
            if let Ok(target) = std::fs::read_link(fd.path()) {
                let text = target.to_string_lossy();
                if let Some(inode) = text
                    .strip_prefix("socket:[")
                    .and_then(|rest| rest.strip_suffix(']'))
                    .and_then(|num| num.parse::<u64>().ok())
                {
                    out.entry(inode).or_insert_with(|| comm.clone());
                }
            }
        }
    }
    out
}

/// TUN/TAP-style interfaces that are up.
fn tun_interfaces() -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/class/net") else {
        return out;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let lowered = name.to_ascii_lowercase();
        let by_name = lowered.starts_with("tun")
            || lowered.starts_with("tap")
            || lowered.starts_with("utun")
            || lowered.starts_with("wg")
            || lowered.starts_with("ppp")
            || lowered.starts_with("aegis");
        // ARPHRD_NONE (65534) is what a point-to-point TUN reports.
        let by_type = std::fs::read_to_string(entry.path().join("type"))
            .ok()
            .and_then(|t| t.trim().parse::<u32>().ok())
            == Some(65534);
        if by_name || by_type {
            out.push(name);
        }
    }
    out
}

/// Whether the host already carries a tunnel interface that is up.
///
/// This is what makes a "direct baseline" untrustworthy: `/proc/net/route` only shows the
/// main table, while a policy-routed TUN can carry the real default path without appearing
/// there. If any TUN/TAP-type interface is up, we treat the baseline as tunnelled.
pub fn baseline_may_be_tunneled() -> bool {
    default_route_uses_tunnel() || !tun_interfaces().is_empty()
}

/// Whether the IPv4 default route currently points at a tunnel-looking interface.
fn default_route_uses_tunnel() -> bool {
    let Ok(raw) = std::fs::read_to_string("/proc/net/route") else {
        return false;
    };
    for line in raw.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 2 {
            continue;
        }
        // Destination 00000000 == default route.
        if fields[1] != "00000000" {
            continue;
        }
        let iface = fields[0].to_ascii_lowercase();
        if iface.starts_with("tun")
            || iface.starts_with("utun")
            || iface.starts_with("wg")
            || iface.starts_with("ppp")
            || iface.starts_with("aegis")
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observing_never_panics() {
        let signals = observe();
        // On any Linux box this is well-formed; we only assert it does not explode.
        let _ = signals.local_proxy;
        let _ = signals.tun_ifaces;
        let _ = signals.proxy_apps;
        let _ = signals.probe_hits;
    }

    #[test]
    fn proxy_probe_rejects_a_dead_port() {
        // Port 1 on loopback is not a proxy; the probe must return false quickly.
        let addr: SocketAddr = "127.0.0.1:1".parse().unwrap();
        assert!(!probe_socks5(addr, Duration::from_millis(150)));
        assert!(!probe_http_connect(addr, Duration::from_millis(150)));
    }

    #[test]
    fn tun_detection_reads_sysfs() {
        // Should return without panic and only list real interfaces.
        for iface in tun_interfaces() {
            assert!(!iface.is_empty());
        }
    }
}
