//! Environment detection: recognise a VPN/proxy that is **already** running on the machine
//! and reason about how it interacts with Aegis.
//!
//! The shell does the observing (reading `/proc`, `/sys`, env vars) and hands the
//! raw facts here. All judgement — is this a VPN? is it leaking? should Aegis adopt it? —
//! is pure and unit-testable, so "smart mode" is explainable rather than magic.
//!
//! Two properties matter more than cleverness:
//!
//! * **Every provider is reported.** A machine can run a TUN VPN *and* a loopback proxy at
//!   the same time (that is the common LAN-client-with-local-proxy shape). Collapsing that
//!   into a single winner is what made "which VPN is on?" unanswerable.
//! * **A tunnel is identified by what it is, not by what it is called.** Interface names are
//!   arbitrary — `arman-vpn` is a TUN device with no `tun` prefix — so the kernel-reported
//!   ARPHRD type and the `IFF_UP` flag decide, with a name-prefix fallback for platforms that
//!   hide the type.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What kind of tunnel provider was detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum VpnKind {
    /// A userspace SOCKS5/HTTP proxy listening on loopback (what Aegis can adopt directly).
    LocalProxy,
    /// A TUN/TAP based VPN client (system-wide routing).
    TunVpn,
    /// A commercial VPN client application.
    VpnApp,
    /// Only proxy environment variables are set.
    EnvProxy,
    /// Nothing detected.
    #[default]
    None,
}

impl VpnKind {
    /// Human label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::LocalProxy => "local proxy",
            Self::TunVpn => "TUN VPN",
            Self::VpnApp => "VPN app",
            Self::EnvProxy => "proxy env vars",
            Self::None => "none",
        }
    }

    /// Whether Aegis can point its own probes at this provider directly.
    #[must_use]
    pub const fn adoptable(self) -> bool {
        matches!(self, Self::LocalProxy | Self::EnvProxy)
    }
}

/// The shape of the machine's network path, so the UI can say plainly *which* world the
/// user is in instead of showing one blended "detected" verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EnvironmentMode {
    /// No tunnel and no proxy: traffic leaves directly.
    #[default]
    Direct,
    /// A TUN/WireGuard style tunnel is up and carries the traffic. No local proxy.
    VpnOnly,
    /// A loopback proxy is listening. No system tunnel.
    ProxyOnly,
    /// Both: a VPN client that also exposes a local proxy (the common client shape).
    VpnPlusProxy,
    /// Only `*_PROXY` environment variables point somewhere.
    EnvProxyOnly,
    /// Something is half-configured: an app is running, or an interface is up, but Aegis
    /// could not confirm a usable endpoint. Reported honestly rather than guessed at.
    Ambiguous,
}

impl EnvironmentMode {
    /// Human label for the UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Direct => "no VPN — direct",
            Self::VpnOnly => "VPN active",
            Self::ProxyOnly => "proxy active",
            Self::VpnPlusProxy => "VPN + proxy",
            Self::EnvProxyOnly => "env proxy",
            Self::Ambiguous => "unconfirmed",
        }
    }

    /// Whether any tunnel-like path is present.
    #[must_use]
    pub const fn has_tunnel(self) -> bool {
        matches!(self, Self::VpnOnly | Self::VpnPlusProxy)
    }

    /// Whether Aegis has a proxy endpoint it can actually use.
    #[must_use]
    pub const fn has_proxy(self) -> bool {
        matches!(
            self,
            Self::ProxyOnly | Self::VpnPlusProxy | Self::EnvProxyOnly
        )
    }
}

/// Lower-cased substrings that identify a *userspace proxy* process, the kind Aegis can
/// adopt directly. Kept here (not in the shell) so the judgement is unit-testable.
pub const PROXY_APP_HINTS: &[&str] = &[
    "xray",
    "v2ray",
    "sing-box",
    "singbox",
    "clash",
    "clash-meta",
    "clash-verge",
    "mihomo",
    "hysteria",
    "trojan",
    "naive",
    "ss-local",
    "ssserver",
    "shadowsocks",
    "tuic",
    "arman",
    "v2raya",
    "nekoray",
    "nekobox",
    "hiddify",
    "throne",
    "karing",
    "tun2socks",
    "hev-socks5-tunnel",
    "gost",
    "lantern",
    "lanternd",
    "psiphon",
    "tor",
    "privoxy",
    "mitmproxy",
    "gost-plugin",
    "proxychains",
];

/// Lower-cased substrings that identify a *VPN client* (system-level) process.
pub const VPN_APP_HINTS: &[&str] = &[
    "openvpn",
    "wg-quick",
    "wireguard",
    "wireguard-go",
    "tailscale",
    "tailscaled",
    "zerotier-one",
    "openconnect",
    "vpnc",
    "strongswan",
    "charon",
    "nordvpn",
    "nordlynx",
    "protonvpn",
    "mullvad",
    "warp-svc",
    "warp-desktop",
    "cloudflared",
    "amnezia",
    "bitmask",
    "outline",
    "pppd",
    "ipsec",
];

/// Whether a process name looks like a userspace proxy Aegis could adopt.
#[must_use]
pub fn looks_like_proxy_app(name: &str) -> bool {
    let lowered = name.to_ascii_lowercase();
    PROXY_APP_HINTS.iter().any(|hint| lowered.contains(hint))
}

/// Whether a process name looks like a system-level VPN client.
#[must_use]
pub fn looks_like_vpn_app(name: &str) -> bool {
    let lowered = name.to_ascii_lowercase();
    VPN_APP_HINTS.iter().any(|hint| lowered.contains(hint))
}

/// ARPHRD values reported by `/sys/class/net/<iface>/type` that are **not** a
/// carrier-grade link: point-to-point tunnels and ppp links.
pub const TUNNEL_ARPHRD: &[u32] = &[
    512,   // ARPHRD_PPP
    768,   // ARPHRD_IPIP
    769,   // ARPHRD_TUNNEL (ipip)
    776,   // ARPHRD_SIT
    778,   // ARPHRD_GRE
    780,   // ARPHRD_IP6GRE
    65534, // ARPHRD_NONE — what a TUN device (and WireGuard) reports
];

/// Interface-name prefixes conventionally used by tunnels, for platforms/moments where
/// the kernel type is unreadable.
const TUNNEL_NAME_PREFIXES: &[&str] = &[
    "tun", "tap", "utun", "wg", "ppp", "ipsec", "nordlynx", "mullvad", "aegis", "nm-",
];

/// Physical links, container/bridge plumbing and loopback. These are never tunnels, even
/// if they happen to match a tunnel prefix.
fn is_physical_or_local(lowered: &str) -> bool {
    lowered == "lo"
        || lowered.starts_with("lo:")
        || lowered.starts_with("eth")
        || lowered.starts_with("en")
        || lowered.starts_with("wl")
        || lowered.starts_with("ww")
        || lowered.starts_with("docker")
        || lowered.starts_with("veth")
        || lowered.starts_with("virbr")
        || lowered.starts_with("br-")
        || lowered == "br0"
        || lowered.starts_with("bond")
}

/// Decide whether a network interface is a tunnel.
///
/// `arphrd_type` is the value from `/sys/class/net/<iface>/type` when readable and
/// `is_up` comes from the `IFF_UP` flag. The kernel type is authoritative; the name is
/// only a fallback, because **names are arbitrary** — `arman-vpn` is a TUN device that a
/// name-only check silently misses.
#[must_use]
pub fn is_tunnel_interface(name: &str, arphrd_type: Option<u32>, is_up: bool) -> bool {
    if name.trim().is_empty() || !is_up {
        return false;
    }
    let lowered = name.to_ascii_lowercase();
    if lowered == "lo" || is_physical_or_local(&lowered) {
        return false;
    }
    if let Some(kind) = arphrd_type {
        if kind == 1 || kind == 772 {
            // explicit ethernet / loopback
            return false;
        }
        if TUNNEL_ARPHRD.contains(&kind) {
            return true;
        }
    }
    TUNNEL_NAME_PREFIXES
        .iter()
        .any(|prefix| lowered.starts_with(prefix))
}

/// A loopback endpoint the shell *verified* speaks a proxy protocol, without sending any
/// traffic off the machine (SOCKS5 greeting / loopback CONNECT only).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProbeHit {
    /// `host:port`, e.g. `127.0.0.1:14986`.
    pub endpoint: String,
    /// The endpoint answered a SOCKS5 greeting.
    pub socks5: bool,
    /// The endpoint answered an HTTP CONNECT on loopback.
    pub http: bool,
    /// Owning process name, when the shell could read it.
    pub owner: Option<String>,
    /// Confidence that this endpoint really is a proxy for outbound traffic (0–100).
    #[serde(default)]
    pub score: u32,
}

impl ProbeHit {
    /// Best protocol to adopt this endpoint with.
    #[must_use]
    pub fn protocol(&self) -> &'static str {
        if self.socks5 {
            "socks5"
        } else if self.http {
            "http"
        } else {
            "unknown"
        }
    }

    /// The proxy protocol Aegis should speak to this endpoint.
    #[must_use]
    pub const fn proxy_kind(&self) -> ProxyKindLite {
        if self.socks5 {
            ProxyKindLite::Socks5
        } else {
            ProxyKindLite::Http
        }
    }
}

/// Protocol Aegis should speak to a hit, kept here so adoption never guesses wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ProxyKindLite {
    /// SOCKS5.
    #[default]
    Socks5,
    /// HTTP CONNECT.
    Http,
}

/// Raw facts the shell observed about the host's existing tunnel.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnvSignals {
    /// A local proxy is listening (host:port), if found.
    pub local_proxy: Option<String>,
    /// TUN/TAP interfaces that are **up** (e.g. `tun0`, `wg0`, `arman-vpn`).
    pub tun_ifaces: Vec<String>,
    /// Known VPN client process names that are running.
    pub vpn_apps: Vec<String>,
    /// Known userspace proxy process names that are running (adoptable).
    pub proxy_apps: Vec<String>,
    /// `HTTPS_PROXY`/`ALL_PROXY` environment value, if set.
    pub env_proxy: Option<String>,
    /// A default route currently points into a tunnel interface.
    pub default_route_tunneled: bool,
    /// The interface the IPv4 default route currently uses, when readable. Lets the core
    /// decide whether that interface is a tunnel instead of guessing from its name.
    #[serde(default)]
    pub default_route_iface: Option<String>,
    /// Loopback endpoints the shell verified actually speak a proxy protocol.
    #[serde(default)]
    pub probe_hits: Vec<ProbeHit>,
}

/// One thing found on the machine, with the evidence behind it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Provider {
    /// What kind of provider this is.
    pub kind: VpnKind,
    /// Display name (`arman-vpn`, `lanternd`, `127.0.0.1:10810`).
    pub name: String,
    /// Plain-language evidence, e.g. "TUN interface arman-vpn (up)".
    pub evidence: String,
    /// The endpoint Aegis could adopt, for proxy providers.
    pub endpoint: Option<String>,
    /// Protocol for that endpoint, when known.
    pub protocol: Option<String>,
}

/// A detected provider with the advice that follows from it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Detected {
    /// Kind of provider that wins the "what should Aegis use" question.
    pub kind: VpnKind,
    /// The overall shape of the path.
    #[serde(default)]
    pub mode: EnvironmentMode,
    /// The most useful identifier (proxy endpoint, interface, app name).
    pub target: Option<String>,
    /// Plain-language description of what was found.
    pub summary: String,
    /// Specific gaps Aegis can help close for this provider.
    pub gaps: Vec<String>,
    /// Whether smart mode can adopt the provider automatically.
    pub can_adopt: bool,
    /// Every tunnel interface that is up. Always populated, even when a proxy wins, so
    /// containment can still fail closed on the right interfaces.
    #[serde(default)]
    pub tunnel_ifaces: Vec<String>,
    /// Everything that was found, so the UI can list it all instead of one blurred verdict.
    #[serde(default)]
    pub providers: Vec<Provider>,
}

/// Classify the observed environment. Pure; performs no I/O.
///
/// The *mode* is derived from independent facts and never collapses: a TUN interface plus a
/// verified proxy is `VpnPlusProxy`, and both are reported. `target`/`can_adopt` answer the
/// narrower question "what should Aegis point its probes at", where a verified loopback
/// proxy is the only thing it can drive.
#[must_use]
pub fn detect(signals: &EnvSignals) -> Detected {
    let mut hits = signals.probe_hits.clone();
    hits.sort_by_key(|hit| std::cmp::Reverse(hit.score));
    let best_hit = hits.first().cloned();

    let mut tun_ifaces = signals.tun_ifaces.clone();
    tun_ifaces.retain(|name| !name.trim().is_empty());
    tun_ifaces.sort();
    tun_ifaces.dedup();

    let has_proxy_apps = !signals.proxy_apps.is_empty();
    let has_vpn_apps = !signals.vpn_apps.is_empty();
    let env_proxy = signals
        .env_proxy
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let proxy_endpoint = best_hit
        .as_ref()
        .map(|hit| hit.endpoint.clone())
        .or_else(|| signals.local_proxy.clone());

    // ---- mode: independent facts, no early return ----------------------------------
    let tunnel_present = !tun_ifaces.is_empty() || signals.default_route_tunneled;
    let mode = match (
        tunnel_present,
        proxy_endpoint.is_some(),
        env_proxy.is_some(),
    ) {
        (true, true, _) => EnvironmentMode::VpnPlusProxy,
        (true, false, _) => EnvironmentMode::VpnOnly,
        (false, true, _) => EnvironmentMode::ProxyOnly,
        (false, false, true) => EnvironmentMode::EnvProxyOnly,
        (false, false, false) if has_proxy_apps || has_vpn_apps => EnvironmentMode::Ambiguous,
        (false, false, false) => EnvironmentMode::Direct,
    };

    let tunnel_ifaces: Vec<String> = if !tun_ifaces.is_empty() {
        tun_ifaces.clone()
    } else {
        Vec::new()
    };

    // ---- what was found, itemised ---------------------------------------------------
    let mut providers: Vec<Provider> = Vec::new();
    for iface in &tun_ifaces {
        providers.push(Provider {
            kind: VpnKind::TunVpn,
            name: iface.clone(),
            evidence: format!("TUN interface {iface} is up and carrying traffic"),
            endpoint: None,
            protocol: None,
        });
    }
    for hit in &hits {
        let owner = hit.owner.as_deref().unwrap_or("an unknown process");
        providers.push(Provider {
            kind: VpnKind::LocalProxy,
            name: hit.endpoint.clone(),
            evidence: format!(
                "{} proxy on {} (owned by {owner}); confidence {}",
                hit.protocol().to_uppercase(),
                hit.endpoint,
                hit.score
            ),
            endpoint: Some(hit.endpoint.clone()),
            protocol: Some(hit.protocol().to_owned()),
        });
    }
    if hits.is_empty() {
        if let Some(endpoint) = signals.local_proxy.as_deref().filter(|p| !p.is_empty()) {
            providers.push(Provider {
                kind: VpnKind::LocalProxy,
                name: endpoint.to_owned(),
                evidence: "A listening endpoint matched a proxy port or process, but it did not \
                          answer a proxy handshake"
                    .to_owned(),
                endpoint: Some(endpoint.to_owned()),
                protocol: None,
            });
        }
    }
    for app in &signals.vpn_apps {
        providers.push(Provider {
            kind: VpnKind::VpnApp,
            name: app.clone(),
            evidence: format!("VPN client process running: {app}"),
            endpoint: None,
            protocol: None,
        });
    }
    for app in &signals.proxy_apps {
        let already_hit = hits.iter().any(|hit| {
            hit.owner
                .as_deref()
                .is_some_and(|owner| owner.eq_ignore_ascii_case(app))
        });
        if !already_hit {
            providers.push(Provider {
                kind: VpnKind::LocalProxy,
                name: app.clone(),
                evidence: format!("proxy-capable process running: {app} (no verified port)"),
                endpoint: None,
                protocol: None,
            });
        }
    }
    if let Some(env) = env_proxy {
        providers.push(Provider {
            kind: VpnKind::EnvProxy,
            name: env.to_owned(),
            evidence: format!("proxy environment variables point at {env}"),
            endpoint: Some(env.to_owned()),
            protocol: None,
        });
    }

    // ---- the adoption answer -------------------------------------------------------
    let tunnel_note = if tunnel_ifaces.is_empty() {
        None
    } else {
        Some(format!(
            "A TUN interface is also up ({}); Aegis keeps its fail-closed rules on it.",
            tunnel_ifaces.join(", ")
        ))
    };

    if let Some(hit) = best_hit {
        let owner = hit
            .owner
            .as_deref()
            .map(|name| format!(" (owned by {name})"))
            .unwrap_or_default();
        let mut gaps = Vec::new();
        if let Some(note) = tunnel_note.clone() {
            gaps.push(note);
        }
        gaps.push(
            "Browser WebRTC and DNS can still leak around a loopback proxy — Aegis checks both."
                .to_owned(),
        );
        // Lead with the whole picture: when a system tunnel is also up, say so first, so
        // the user reads "your VPN is on" and not just "a proxy is running" — the shape that
        // made "which VPN is on?" feel unanswered.
        let summary = if tunnel_ifaces.is_empty() {
            format!(
                "A {} proxy is running on {}{owner} — Aegis can adopt it.",
                hit.protocol().to_uppercase(),
                hit.endpoint
            )
        } else {
            format!(
                "Your VPN is on ({}) and it also exposes a {} proxy on {}{owner}; Aegis uses that \
                 endpoint and keeps its fail-closed rules on the tunnel.",
                tunnel_ifaces.join(", "),
                hit.protocol().to_uppercase(),
                hit.endpoint
            )
        };
        return Detected {
            kind: VpnKind::LocalProxy,
            mode,
            target: Some(hit.endpoint.clone()),
            summary,
            gaps,
            can_adopt: true,
            tunnel_ifaces,
            providers,
        };
    }

    if let Some(proxy) = signals.local_proxy.as_deref().filter(|p| !p.is_empty()) {
        let mut gaps = Vec::new();
        if let Some(note) = tunnel_note.clone() {
            gaps.push(note);
        }
        gaps.push(
            "Browser WebRTC and DNS can still leak around a loopback proxy — Aegis checks both."
                .to_owned(),
        );
        return Detected {
            kind: VpnKind::LocalProxy,
            mode,
            target: Some(proxy.to_owned()),
            summary: format!("A local proxy is listening on {proxy}."),
            gaps,
            can_adopt: true,
            tunnel_ifaces,
            providers,
        };
    }

    if !tunnel_ifaces.is_empty() {
        return Detected {
            kind: VpnKind::TunVpn,
            mode,
            target: Some(tunnel_ifaces.join(", ")),
            summary: format!(
                "A TUN tunnel is active on {} — traffic is routed at the system level.",
                tunnel_ifaces.join(", ")
            ),
            gaps: vec![
                "A TUN VPN can leak IPv6 or DNS outside the tunnel if it is not fail-closed."
                    .to_owned(),
                "Aegis verifies the exit and can close the remaining channels, but it does not \
                 change this tunnel's routing."
                    .to_owned(),
            ],
            can_adopt: false,
            tunnel_ifaces,
            providers,
        };
    }

    if has_proxy_apps {
        let names = signals.proxy_apps.join(", ");
        return Detected {
            kind: VpnKind::LocalProxy,
            mode,
            target: None,
            summary: format!(
                "A proxy app is running ({names}), but no local port answered a proxy handshake."
            ),
            gaps: vec![
                "Enter the proxy host/port on the Connection screen, or check that the proxy is \
                 actually listening."
                    .to_owned(),
            ],
            can_adopt: false,
            tunnel_ifaces,
            providers,
        };
    }

    if has_vpn_apps {
        return Detected {
            kind: VpnKind::VpnApp,
            mode,
            target: Some(signals.vpn_apps.join(", ")),
            summary: format!(
                "A VPN application is running ({}) but no tunnel interface is up — it may be \
                 disconnected or split-tunnelled.",
                signals.vpn_apps.join(", ")
            ),
            gaps: vec![
                "A VPN client that is running but not connected leaves your real path exposed."
                    .to_owned(),
                "Point Aegis at the same exit to run an independent leak check.".to_owned(),
            ],
            can_adopt: false,
            tunnel_ifaces,
            providers,
        };
    }

    if let Some(env) = env_proxy {
        return Detected {
            kind: VpnKind::EnvProxy,
            mode,
            target: Some(env.to_owned()),
            summary: format!("Proxy environment variables point at {env}."),
            gaps: vec![
                "Environment proxies only cover apps that honour them; GUI apps usually ignore \
                 them."
                    .to_owned(),
            ],
            can_adopt: true,
            tunnel_ifaces,
            providers,
        };
    }

    let summary = if signals.default_route_tunneled {
        "The default route points at a tunnel interface that was not identified.".to_owned()
    } else {
        "No VPN or proxy was detected on this machine.".to_owned()
    };
    Detected {
        kind: VpnKind::None,
        mode: EnvironmentMode::Direct,
        target: None,
        summary,
        gaps: vec!["Run a leak scan to see exactly what your current path exposes.".to_owned()],
        can_adopt: false,
        tunnel_ifaces,
        providers,
    }
}

/// Turn a detected provider into a proxy endpoint Aegis can adopt, when possible.
///
/// Accepts `host:port` or a full `scheme://host:port`; returns a normalised `host:port`
/// plus the protocol that was actually verified, so adoption never assumes SOCKS5 for an
/// HTTP-only endpoint.
#[must_use]
pub fn adopt_endpoint(detected: &Detected) -> Option<(String, u16, ProxyKindLite)> {
    if !detected.can_adopt {
        return None;
    }
    let raw = detected.target.as_deref()?;
    let without_scheme = raw.rsplit("://").next().unwrap_or(raw);
    let (host, port) = without_scheme.rsplit_once(':')?;
    let port: u16 = port.trim().parse().ok()?;
    if host.trim().is_empty() || port == 0 {
        return None;
    }
    let kind = detected
        .providers
        .iter()
        .find(|provider| provider.endpoint.as_deref() == Some(raw))
        .and_then(|provider| provider.protocol.as_deref())
        .map(|protocol| {
            if protocol.eq_ignore_ascii_case("socks5") {
                ProxyKindLite::Socks5
            } else {
                ProxyKindLite::Http
            }
        })
        .unwrap_or(ProxyKindLite::Socks5);
    Some((host.trim().to_owned(), port, kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(endpoint: &str, socks5: bool, http: bool, score: u32) -> ProbeHit {
        ProbeHit {
            endpoint: endpoint.to_owned(),
            socks5,
            http,
            owner: None,
            score,
        }
    }

    #[test]
    fn empty_environment_is_direct() {
        let detected = detect(&EnvSignals::default());
        assert_eq!(detected.kind, VpnKind::None);
        assert_eq!(detected.mode, EnvironmentMode::Direct);
        assert!(!detected.can_adopt);
        assert!(detected.tunnel_ifaces.is_empty());
    }

    #[test]
    fn verified_proxy_beats_a_tun_and_is_adoptable() {
        // The Lantern shape: a proxy on loopback AND a TUN interface up.
        let detected = detect(&EnvSignals {
            local_proxy: None,
            tun_ifaces: vec!["tun0".to_owned()],
            probe_hits: vec![ProbeHit {
                endpoint: "127.0.0.1:14986".to_owned(),
                socks5: true,
                http: true,
                owner: Some("lantern".to_owned()),
                score: 10,
            }],
            ..Default::default()
        });
        assert_eq!(detected.kind, VpnKind::LocalProxy);
        assert_eq!(detected.mode, EnvironmentMode::VpnPlusProxy);
        assert!(detected.can_adopt);
        let (host, port, kind) = adopt_endpoint(&detected).expect("adoptable");
        assert_eq!(
            (host.as_str(), port, kind),
            ("127.0.0.1", 14986, ProxyKindLite::Socks5)
        );
    }

    #[test]
    fn a_tun_is_never_dropped_when_a_proxy_wins() {
        // Regression: the containment path needs the interface list even when the proxy is
        // the adoptable provider. Losing it silently disabled the fail-closed ruleset.
        let detected = detect(&EnvSignals {
            tun_ifaces: vec!["arman-vpn".to_owned()],
            probe_hits: vec![hit("127.0.0.1:10810", true, false, 10)],
            ..Default::default()
        });
        assert_eq!(detected.kind, VpnKind::LocalProxy);
        assert_eq!(detected.tunnel_ifaces, vec!["arman-vpn".to_owned()]);
        assert_eq!(detected.mode, EnvironmentMode::VpnPlusProxy);
        // Both providers are reported, so the UI can answer "which VPN is on?".
        assert!(detected
            .providers
            .iter()
            .any(|p| p.kind == VpnKind::TunVpn && p.name == "arman-vpn"));
        assert!(detected
            .providers
            .iter()
            .any(|p| p.kind == VpnKind::LocalProxy && p.endpoint.is_some()));
    }

    #[test]
    fn vpn_only_is_not_adoptable_but_reports_its_interface() {
        let detected = detect(&EnvSignals {
            tun_ifaces: vec!["utun3".to_owned(), "wg0".to_owned()],
            ..Default::default()
        });
        assert_eq!(detected.kind, VpnKind::TunVpn);
        assert_eq!(detected.mode, EnvironmentMode::VpnOnly);
        assert_eq!(detected.tunnel_ifaces.len(), 2);
        assert!(!detected.can_adopt);
        assert!(adopt_endpoint(&detected).is_none());
    }

    #[test]
    fn proxy_only_is_distinct_from_vpn_plus_proxy() {
        let detected = detect(&EnvSignals {
            probe_hits: vec![hit("127.0.0.1:10810", true, false, 8)],
            ..Default::default()
        });
        assert_eq!(detected.mode, EnvironmentMode::ProxyOnly);
        assert!(!detected.mode.has_tunnel());
        assert!(detected.mode.has_proxy());
    }

    #[test]
    fn adopting_an_http_only_hit_uses_http() {
        // Regression: adoption used to hard-code SOCKS5, breaking HTTP-only proxies.
        let detected = detect(&EnvSignals {
            probe_hits: vec![hit("127.0.0.1:8123", false, true, 5)],
            ..Default::default()
        });
        let (_, _, kind) = adopt_endpoint(&detected).expect("adoptable");
        assert_eq!(kind, ProxyKindLite::Http);
    }

    #[test]
    fn a_tun_outranks_a_portless_proxy_app() {
        let detected = detect(&EnvSignals {
            proxy_apps: vec!["lantern".to_owned()],
            tun_ifaces: vec!["tun0".to_owned()],
            ..Default::default()
        });
        assert_eq!(detected.kind, VpnKind::TunVpn);
        assert!(!detected.can_adopt);
        assert!(detected.summary.contains("tun0"));
        // The running app is still listed as a provider, so nothing is hidden.
        assert!(detected
            .providers
            .iter()
            .any(|provider| provider.name == "lantern"));
    }

    #[test]
    fn proxy_name_hints_match_common_clients() {
        for name in [
            "lantern",
            "lanternd",
            "xray",
            "v2ray",
            "clash-meta",
            "arman-vpn",
            "hiddify",
        ] {
            assert!(looks_like_proxy_app(name), "{name} should be a proxy app");
        }
        for name in [
            "openvpn",
            "wg-quick",
            "wireguard-go",
            "tailscaled",
            "nordlynx",
        ] {
            assert!(looks_like_vpn_app(name), "{name} should be a VPN app");
        }
    }

    #[test]
    fn local_proxy_is_preferred_and_adoptable() {
        let detected = detect(&EnvSignals {
            local_proxy: Some("127.0.0.1:10810".to_owned()),
            tun_ifaces: vec!["tun0".to_owned()],
            ..Default::default()
        });
        assert_eq!(detected.kind, VpnKind::LocalProxy);
        assert!(detected.can_adopt);
        let (host, port, _) = adopt_endpoint(&detected).expect("adoptable");
        assert_eq!((host.as_str(), port), ("127.0.0.1", 10810));
    }

    #[test]
    fn env_proxy_is_adoptable() {
        let detected = detect(&EnvSignals {
            env_proxy: Some("socks5://127.0.0.1:1080".to_owned()),
            ..Default::default()
        });
        assert_eq!(detected.kind, VpnKind::EnvProxy);
        assert_eq!(detected.mode, EnvironmentMode::EnvProxyOnly);
        let (host, port, _) = adopt_endpoint(&detected).expect("adoptable");
        assert_eq!((host.as_str(), port), ("127.0.0.1", 1080));
    }

    #[test]
    fn vpn_app_running_without_a_tunnel_is_flagged() {
        let detected = detect(&EnvSignals {
            vpn_apps: vec!["openvpn".to_owned()],
            ..Default::default()
        });
        assert_eq!(detected.kind, VpnKind::VpnApp);
        assert_eq!(detected.mode, EnvironmentMode::Ambiguous);
        assert!(!detected.gaps.is_empty());
    }

    #[test]
    fn a_running_app_with_no_endpoint_is_ambiguous_not_direct() {
        let detected = detect(&EnvSignals {
            proxy_apps: vec!["xray".to_owned()],
            ..Default::default()
        });
        assert_eq!(detected.mode, EnvironmentMode::Ambiguous);
        assert_ne!(detected.mode, EnvironmentMode::Direct);
    }

    #[test]
    fn adopt_rejects_bad_endpoints() {
        let detected = Detected {
            kind: VpnKind::LocalProxy,
            mode: EnvironmentMode::ProxyOnly,
            target: Some("127.0.0.1:0".to_owned()),
            summary: String::new(),
            gaps: Vec::new(),
            can_adopt: true,
            tunnel_ifaces: Vec::new(),
            providers: Vec::new(),
        };
        assert!(adopt_endpoint(&detected).is_none());
    }

    #[test]
    fn interface_judgement_uses_the_kernel_type_not_the_name() {
        // The live-host bug: a TUN device called `arman-vpn` has no tunnel prefix.
        assert!(is_tunnel_interface("arman-vpn", Some(65534), true));
        assert!(is_tunnel_interface("tun0", Some(65534), true));
        assert!(is_tunnel_interface("wg0", None, true));
        // Physical and local links are never tunnels.
        assert!(!is_tunnel_interface("wlp2s0", Some(1), true));
        assert!(!is_tunnel_interface("eth0", Some(1), true));
        assert!(!is_tunnel_interface("lo", Some(772), true));
        assert!(!is_tunnel_interface("docker0", Some(1), true));
        assert!(!is_tunnel_interface("veth1234", None, true));
        // A down interface carries nothing.
        assert!(!is_tunnel_interface("arman-vpn", Some(65534), false));
        assert!(!is_tunnel_interface("tun9", Some(65534), false));
        // WireGuard via NetworkManager: the name fallback still catches it.
        assert!(is_tunnel_interface("nm-wg0", None, true));
    }

    #[test]
    fn env_proxy_endpoint_keeps_its_scheme_but_normalises() {
        let detected = detect(&EnvSignals {
            env_proxy: Some("http://127.0.0.1:3128".to_owned()),
            ..Default::default()
        });
        let (host, port, _) = adopt_endpoint(&detected).expect("adoptable");
        assert_eq!((host.as_str(), port), ("127.0.0.1", 3128));
    }
}
