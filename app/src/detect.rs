//! Host observation for "smart mode": find a VPN or proxy that is already running.
//!
//! Linux is read directly from `/proc` and `/sys` (no external tools, no shelling out).
//! The judgement about *what was found* lives in `aegis_core::env`; this module only
//! gathers facts and never changes anything.

use std::collections::HashMap;
use std::net::Ipv4Addr;

use aegis_core::EnvSignals;

/// Known local-proxy client process names (userspace SOCKS/HTTP front-ends).
const PROXY_NAMES: &[&str] = &[
    "xray",
    "v2ray",
    "sing-box",
    "singbox",
    "clash",
    "clash-meta",
    "mihomo",
    "hysteria",
    "hysteria2",
    "trojan",
    "naive",
    "ss-local",
    "shadowsocks",
    "shadowsocks-libev",
    "tuic",
    "tuic-client",
    "arman",
    "arman-vpn",
    "v2raya",
    "nekoray",
    "nekobox",
    "tun2socks",
    "gost",
];

/// Known VPN client process names.
const VPN_NAMES: &[&str] = &[
    "openvpn",
    "wg-quick",
    "wireguard-go",
    "wg",
    "tailscale",
    "tailscaled",
    "zerotier-one",
    "openconnect",
    "vpnc",
    "strongswan",
    "charon",
    "nordvpn",
    "protonvpn",
    "mullvad",
    "mullvad-daemon",
    "warp-svc",
    "cloudflared",
    "pppd",
    "networkmanager",
];

/// Ports conventionally used by local proxies.
const PROXY_PORTS: &[u16] = &[
    1080, 1081, 1086, 1087, 10808, 10809, 10810, 10811, 10812, 2080, 2081, 2334, 7890, 7891, 7892,
    7897, 8118, 8123, 8231, 9000, 9050, 9090, 10808, 20170, 20171,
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
        if PROXY_NAMES
            .iter()
            .any(|candidate| lowered.contains(candidate))
        {
            proxy_apps.push(lowered);
        } else if VPN_NAMES
            .iter()
            .any(|candidate| lowered == *candidate || lowered.contains(candidate))
        {
            vpn_apps.push(lowered);
        }
    }

    // A loopback listener that either belongs to a known proxy process or uses a
    // conventional proxy port.
    let mut local_proxy: Option<String> = None;
    for socket in &sockets {
        let owner = owners.get(&socket.inode);
        let by_port = PROXY_PORTS.contains(&socket.port);
        let by_name = owner.is_some_and(|name| {
            let lowered = name.to_ascii_lowercase();
            PROXY_NAMES
                .iter()
                .any(|candidate| lowered.contains(candidate))
        });
        if by_port || by_name {
            local_proxy = Some(format!("{}:{}", socket.addr, socket.port));
            break;
        }
    }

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
        env_proxy,
        default_route_tunneled: default_route_uses_tunnel(),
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
    }

    #[test]
    fn tun_detection_reads_sysfs() {
        // Should return without panic and only list real interfaces.
        for iface in tun_interfaces() {
            assert!(!iface.is_empty());
        }
    }
}
