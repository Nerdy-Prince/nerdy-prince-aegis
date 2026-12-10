//! Fail-closed leak containment rulesets.
//!
//! This module is **pure**: it builds nftables rulesets as text and never runs anything.
//! The shell pipes the text to `nft` and can always remove the table atomically. Keeping
//! the rules here makes them reviewable and unit-testable — a kill switch that is wrong
//! by one line cuts the user off the network, so it must be provable, not eyeballed.
//!
//! Design notes (why it is shaped this way):
//!
//! * **Everything lives in one dedicated table** (`inet aegis_kill`) so teardown is a
//!   single atomic `delete table`. Never touch the user's other tables.
//! * **IPv6 is dropped, never "handled".** An IPv6 route that bypasses the tunnel is the
//!   most common real leak; there is no reason for a tunnelled machine to emit IPv6 to
//!   the internet, so the rule is an unconditional drop. This is safe in every mode.
//! * **IPv4 is only filtered when a tunnel interface exists.** In "proxy on a port" mode
//!   the proxy itself dials the internet, so dropping IPv4 would break the very path we
//!   advertise. In that mode we close IPv6 and rely on the OS proxy for the rest, and we
//!   say so instead of pretending.
//! * **Loopback, established traffic and DHCP always pass** so the machine does not brick
//!   itself, and DNS-to-local-resolver is left alone (dropping it would silently break
//!   name resolution before we can point it at the tunnel).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The nftables table name Aegis owns. Teardown is `delete table inet aegis_kill`.
pub const TABLE: &str = "aegis_kill";

/// What the containment is allowed to enforce on this host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ContainmentMode {
    /// Only IPv6 is closed. Safe with nothing but a loopback proxy.
    Ipv6Only,
    /// IPv6 closed **and** IPv4 restricted to one tunnel interface (fail-closed).
    Tunnel,
}

/// Parameters for one containment ruleset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Containment {
    /// Which mode to build.
    pub mode: ContainmentMode,
    /// The tunnel interfaces to permit in [`ContainmentMode::Tunnel`]. A client can rename
    /// its interface between sessions (`tun0` → `arman-vpn`), so we allow the whole set
    /// that is up right now rather than one brittle name.
    pub tunnel_ifaces: Vec<String>,
    /// A loopback proxy endpoint, permitted so the proxy can still reach itself.
    pub proxy_host: Option<String>,
    /// The loopback proxy port.
    pub proxy_port: Option<u16>,
    /// The **exit endpoints** the tunnel's own encrypted transport must reach directly
    /// (the VPN server's IPs, as `a.b.c.d/32` or a `v6/128`). In
    /// [`ContainmentMode::Tunnel`] these are allowed out, because the encrypted packets
    /// that *carry* the tunnel leave the machine toward the server on the physical NIC,
    /// not on `tun0`. Without this, a fail-closed IPv4 drop cuts the tunnel's own
    /// transport and the VPN collapses — the exact lockout the user saw. When these are
    /// unknown, callers must not use `Tunnel` mode and must say so.
    pub exit_endpoints: Vec<String>,
}

/// Validate an interface name so it can never break out of the quoted nft token.
#[must_use]
pub fn iface_is_safe(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 15
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Validate an exit-endpoint CIDR so it can never break out of the nft token.
///
/// A bare IP without `/32` or `/128` is normalised in the caller; here we only require a
/// dotted-quad or a colon-form address, optionally with a prefix — never arbitrary text.
#[must_use]
pub fn endpoint_is_safe(endpoint: &str) -> bool {
    let value = endpoint.trim();
    if value.is_empty() || value.len() > 64 {
        return false;
    }
    let (addr, prefix) = match value.split_once('/') {
        Some((addr, prefix)) => (addr, Some(prefix)),
        None => (value, None),
    };
    if let Some(prefix) = prefix {
        if prefix.parse::<u8>().map_or(true, |n| n > 128) {
            return false;
        }
    }
    addr.parse::<std::net::Ipv4Addr>().is_ok() || addr.parse::<std::net::Ipv6Addr>().is_ok()
}

/// Build the full ruleset text, including the table declaration.
///
/// Returns `Err` with a plain-language reason when the inputs cannot produce a *sound*
/// ruleset (e.g. tunnel mode without a usable interface name) — failing loudly is better
/// than emitting a rule that silently does nothing.
///
/// # Errors
///
/// Returns a `String` reason when the configuration would produce an unsound ruleset.
pub fn ruleset(c: &Containment) -> Result<String, String> {
    let mut out = String::new();
    out.push_str("table inet ");
    out.push_str(TABLE);
    out.push_str(" {\n");
    out.push_str("  chain out {\n");
    out.push_str("    type filter hook output priority 0; policy accept;\n");
    out.push_str("    # never break the machine's own plumbing\n");
    out.push_str("    oifname \"lo\" accept\n");
    out.push_str("    ct state established,related accept\n");
    out.push_str("    udp dport { 67, 68 } accept\n");
    out.push_str("    # DNS to the local stub resolver must survive or names stop resolving\n");
    out.push_str("    ip daddr 127.0.0.0/8 udp dport 53 accept\n");
    out.push_str("    ip daddr 127.0.0.0/8 tcp dport 53 accept\n");

    if let (Some(host), Some(port)) = (&c.proxy_host, c.proxy_port) {
        if port == 0 {
            return Err("the proxy port is zero".to_owned());
        }
        let loopback = host == "127.0.0.1" || host == "localhost" || host == "::1";
        let is_ipv4 = host.parse::<std::net::Ipv4Addr>().is_ok();
        if !loopback && is_ipv4 {
            // A non-loopback *IP* proxy needs its exact address permitted; a loopback proxy
            // is already covered by `oifname "lo" accept` above. We only emit this for a
            // literal IPv4 address — a hostname would not resolve inside nft. Never permit
            // a bare port on every interface; that would be a hole, not a fix.
            out.push_str(&format!(
                "    # reach the configured proxy\nip daddr {host} tcp dport {port} accept\n"
            ));
        }
    }

    match c.mode {
        ContainmentMode::Ipv6Only => {}
        ContainmentMode::Tunnel => {
            let usable: Vec<&String> = c
                .tunnel_ifaces
                .iter()
                .filter(|name| iface_is_safe(name))
                .collect();
            if usable.is_empty() {
                return Err("tunnel mode needs at least one safe tunnel interface name".to_owned());
            }
            let underlay: Vec<&String> = c
                .exit_endpoints
                .iter()
                .filter(|endpoint| endpoint_is_safe(endpoint))
                .collect();
            if underlay.is_empty() {
                // Refusing here is the whole point: without allowing the tunnel's own
                // server addresses, a fail-closed IPv4 drop cuts the tunnel's transport
                // and collapses it. Better to say so than to lock the user out.
                return Err(
                    "tunnel mode needs the tunnel server's address(es); without them a \
                     fail-closed IPv4 drop would cut the tunnel itself"
                        .to_owned(),
                );
            }
            out.push_str("    # the tunnelled traffic may leave on these\n");
            for iface in usable {
                out.push_str(&format!("oifname \"{iface}\" accept\n"));
            }
            // The tunnel's encrypted transport travels toward its server directly, so only
            // those addresses may leave on the physical link — never arbitrary traffic.
            out.push_str("    # the tunnel's own encrypted transport to its server\n");
            for endpoint in underlay {
                out.push_str(&format!("ip daddr {endpoint} accept\n"));
            }
        }
    }

    // The actual leak closure. IPv6 is never permitted out to the internet.
    out.push_str("    # close the IPv6 path entirely: it bypasses an IPv4 tunnel\n");
    out.push_str("    meta nfproto ipv6 drop\n");

    if c.mode == ContainmentMode::Tunnel {
        out.push_str("    # fail closed: anything not on the tunnel is dropped\n");
        out.push_str("    meta nfproto ipv4 drop\n");
    }

    out.push_str("  }\n}\n");
    Ok(out)
}

/// The command to install a ruleset (`nft -f -` on stdin) and the exact teardown.
#[must_use]
pub fn teardown_command() -> String {
    format!("delete table inet {TABLE}")
}

/// A one-line, honest description of what this containment does **not** cover.
#[must_use]
pub fn limitation(c: &Containment) -> &'static str {
    match c.mode {
        ContainmentMode::Ipv6Only => {
            "IPv6 is closed. IPv4 still follows the OS proxy, so an app that ignores the proxy can reach IPv4 directly — switch to a tunnel to fail closed."
        }
        ContainmentMode::Tunnel => {
            "All traffic not on the tunnel interface is dropped, including IPv6. Only the tunnel itself and its server's own address are allowed out — so the tunnel's transport keeps working while everything else fails closed."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ipv6_only() -> Containment {
        Containment {
            mode: ContainmentMode::Ipv6Only,
            tunnel_ifaces: Vec::new(),
            proxy_host: Some("127.0.0.1".to_owned()),
            proxy_port: Some(14986),
            exit_endpoints: Vec::new(),
        }
    }

    fn tunnel() -> Containment {
        Containment {
            mode: ContainmentMode::Tunnel,
            tunnel_ifaces: vec!["tun0".to_owned()],
            proxy_host: None,
            proxy_port: None,
            exit_endpoints: vec!["198.51.100.7/32".to_owned()],
        }
    }

    #[test]
    fn always_closes_ipv6() {
        for c in [ipv6_only(), tunnel()] {
            let set = ruleset(&c).unwrap();
            assert!(
                set.contains("meta nfproto ipv6 drop"),
                "ipv6 must be dropped"
            );
        }
    }

    #[test]
    fn ipv6_only_mode_does_not_drop_ipv4() {
        let set = ruleset(&ipv6_only()).unwrap();
        assert!(!set.contains("meta nfproto ipv4 drop"));
        assert!(!set.contains("oifname \"tun0\""));
    }

    #[test]
    fn tunnel_mode_permits_the_interface_and_drops_the_rest() {
        let set = ruleset(&tunnel()).unwrap();
        assert!(set.contains("oifname \"tun0\" accept"));
        assert!(set.contains("meta nfproto ipv4 drop"));
        // order matters: the accept must come before the drop
        let accept = set.find("oifname \"tun0\" accept").unwrap();
        let drop = set.find("meta nfproto ipv4 drop").unwrap();
        assert!(accept < drop, "allow must precede the catch-all drop");
    }

    #[test]
    fn tunnel_mode_permits_the_tunnel_servers_own_address() {
        // Regression: without this the fail-closed IPv4 drop cut the tunnel's own
        // encrypted transport to its server, collapsing the VPN the user trusted.
        let set = ruleset(&tunnel()).unwrap();
        assert!(set.contains("ip daddr 198.51.100.7/32 accept"));
        let server = set.find("ip daddr 198.51.100.7/32 accept").unwrap();
        let drop = set.find("meta nfproto ipv4 drop").unwrap();
        assert!(server < drop, "the server allow must precede the drop");
    }

    #[test]
    fn tunnel_mode_without_a_server_address_refuses_rather_than_locks_out() {
        // Better to refuse than to emit a ruleset that would cut the tunnel down.
        let c = Containment {
            mode: ContainmentMode::Tunnel,
            tunnel_ifaces: vec!["tun0".to_owned()],
            proxy_host: None,
            proxy_port: None,
            exit_endpoints: Vec::new(),
        };
        let err = ruleset(&c).unwrap_err();
        assert!(err.contains("tunnel server"), "{err}");
    }

    #[test]
    fn endpoint_validator_rejects_injection_and_bare_text() {
        assert!(endpoint_is_safe("198.51.100.7/32"));
        assert!(endpoint_is_safe("2001:db8::1/128"));
        assert!(!endpoint_is_safe("198.51.100.7; drop"));
        assert!(!endpoint_is_safe("example.com"));
        assert!(!endpoint_is_safe("198.51.100.7/999"));
        assert!(!endpoint_is_safe(""));
    }

    #[test]
    fn loopback_established_and_dhcp_always_pass() {
        let set = ruleset(&ipv6_only()).unwrap();
        assert!(set.contains("oifname \"lo\" accept"));
        assert!(set.contains("ct state established,related accept"));
        assert!(set.contains("udp dport { 67, 68 } accept"));
    }

    #[test]
    fn table_is_ours_and_teardown_is_atomic() {
        let set = ruleset(&ipv6_only()).unwrap();
        assert!(set.contains("table inet aegis_kill"));
        assert_eq!(teardown_command(), "delete table inet aegis_kill");
    }

    #[test]
    fn rejects_unsafe_interface_names() {
        for bad in ["", "tun 0", "tun0\"; drop", "a".repeat(16).as_str()] {
            let c = Containment {
                mode: ContainmentMode::Tunnel,
                tunnel_ifaces: vec![bad.to_owned()],
                proxy_host: None,
                proxy_port: None,
                exit_endpoints: vec!["198.51.100.7/32".to_owned()],
            };
            assert!(ruleset(&c).is_err(), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn tunnel_mode_without_an_interface_is_an_error() {
        let c = Containment {
            mode: ContainmentMode::Tunnel,
            tunnel_ifaces: Vec::new(),
            proxy_host: None,
            proxy_port: None,
            exit_endpoints: vec!["198.51.100.7/32".to_owned()],
        };
        assert!(ruleset(&c).is_err());
    }

    #[test]
    fn tunnel_mode_allows_every_safe_interface_and_skips_unsafe_ones() {
        // A client can rename its interface; be safe to whichever names exist.
        let c = Containment {
            mode: ContainmentMode::Tunnel,
            tunnel_ifaces: vec![
                "tun0".to_owned(),
                "bad name".to_owned(),
                "arman-vpn".to_owned(),
            ],
            proxy_host: None,
            proxy_port: None,
            exit_endpoints: vec!["198.51.100.7/32".to_owned()],
        };
        let set = ruleset(&c).unwrap();
        assert!(set.contains("oifname \"tun0\" accept"));
        assert!(set.contains("oifname \"arman-vpn\" accept"));
        assert!(!set.contains("bad name"));
    }

    #[test]
    fn a_zero_proxy_port_is_rejected() {
        let mut c = ipv6_only();
        c.proxy_port = Some(0);
        assert!(ruleset(&c).is_err());
    }

    #[test]
    fn remote_proxy_endpoints_are_not_special_cased_on_loopback() {
        let mut c = ipv6_only();
        c.proxy_host = Some("10.0.0.5".to_owned());
        let set = ruleset(&c).unwrap();
        // no *bare* port rule (a line that starts with the port match)
        assert!(!set
            .lines()
            .any(|l| l.trim_start().starts_with("tcp dport 14986")));
        // but a non-loopback proxy address is permitted explicitly, scoped to it
        assert!(set.contains("ip daddr 10.0.0.5 tcp dport 14986 accept"));
    }

    #[test]
    fn loopback_proxy_does_not_add_a_bare_port_hole() {
        let set = ruleset(&ipv6_only()).unwrap();
        assert!(
            !set.lines()
                .any(|l| l.trim_start().starts_with("tcp dport 14986")),
            "no bare-port hole"
        );
        assert!(set.contains("oifname \"lo\" accept"));
    }

    #[test]
    fn limitation_text_is_honest_about_each_mode() {
        assert!(limitation(&ipv6_only()).contains("IPv4 still follows"));
        assert!(limitation(&tunnel()).contains("dropped"));
    }
}
