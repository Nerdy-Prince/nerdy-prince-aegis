//! Environment detection: recognise a VPN/proxy that is **already** running on the machine
//! and reason about how it interacts with Aegis.
//!
//! The shell does the observing (reading `/proc`, env vars, listening sockets) and hands the
//! raw facts here. All judgement — is this a VPN? is it leaking? should Aegis adopt it? — is
//! pure and unit-testable, so "smart mode" is explainable rather than magic.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What kind of tunnel provider was detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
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
        matches!(self, Self::LocalProxy)
    }
}

/// Raw facts the shell observed about the host's existing tunnel.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EnvSignals {
    /// A local proxy is listening (host:port), if found.
    pub local_proxy: Option<String>,
    /// TUN/TAP interfaces are up (e.g. `tun0`, `wg0`).
    pub tun_ifaces: Vec<String>,
    /// Known VPN client process names that are running.
    pub vpn_apps: Vec<String>,
    /// `HTTPS_PROXY`/`ALL_PROXY` environment value, if set.
    pub env_proxy: Option<String>,
    /// A default route currently points into a tunnel interface.
    pub default_route_tunneled: bool,
}

/// A detected provider with the advice that follows from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Detected {
    /// Kind of provider.
    pub kind: VpnKind,
    /// The most useful identifier (proxy endpoint, interface, app name).
    pub target: Option<String>,
    /// Plain-language description of what was found.
    pub summary: String,
    /// Specific gaps Aegis can help close for this provider.
    pub gaps: Vec<String>,
    /// Whether smart mode can adopt the provider automatically.
    pub can_adopt: bool,
}

/// Classify the observed environment into one provider (the most actionable wins).
#[must_use]
pub fn detect(signals: &EnvSignals) -> Detected {
    if let Some(proxy) = signals.local_proxy.as_deref().filter(|p| !p.is_empty()) {
        let mut gaps = Vec::new();
        if !signals.tun_ifaces.is_empty() {
            gaps.push(
                "A TUN interface is also up; make sure the proxy and the TUN do not fight over the default route."
                    .to_owned(),
            );
        }
        gaps.push(
            "Browser WebRTC and DNS can still leak around a loopback proxy — Aegis checks both."
                .to_owned(),
        );
        return Detected {
            kind: VpnKind::LocalProxy,
            target: Some(proxy.to_owned()),
            summary: format!("A local proxy is listening on {proxy}."),
            gaps,
            can_adopt: true,
        };
    }

    if !signals.tun_ifaces.is_empty() {
        return Detected {
            kind: VpnKind::TunVpn,
            target: Some(signals.tun_ifaces.join(", ")),
            summary: format!(
                "A TUN/TAP tunnel is active ({}). Traffic is routed at the system level.",
                signals.tun_ifaces.join(", ")
            ),
            gaps: vec![
                "A TUN VPN can leak IPv6 or DNS outside the tunnel if it is not fail-closed."
                    .to_owned(),
                "Aegis can verify the exit and timezone but cannot adopt a TUN it does not own."
                    .to_owned(),
            ],
            can_adopt: false,
        };
    }

    if !signals.vpn_apps.is_empty() {
        return Detected {
            kind: VpnKind::VpnApp,
            target: Some(signals.vpn_apps.join(", ")),
            summary: format!(
                "A VPN application is running: {}.",
                signals.vpn_apps.join(", ")
            ),
            gaps: vec![
                "App-level VPNs frequently leak via other apps or split-tunnelling rules."
                    .to_owned(),
                "Point Aegis at the same exit to run an independent leak check.".to_owned(),
            ],
            can_adopt: false,
        };
    }

    if let Some(env) = signals.env_proxy.as_deref().filter(|p| !p.is_empty()) {
        return Detected {
            kind: VpnKind::EnvProxy,
            target: Some(env.to_owned()),
            summary: format!("Proxy environment variables point at {env}."),
            gaps: vec![
                "Environment proxies only cover apps that honour them; GUI apps usually ignore them."
                    .to_owned(),
            ],
            can_adopt: true,
        };
    }

    let mut summary = String::from("No VPN or proxy was detected on this machine.");
    if signals.default_route_tunneled {
        summary =
            "The default route points at a tunnel interface that was not identified.".to_owned();
    }
    Detected {
        kind: VpnKind::None,
        target: None,
        summary,
        gaps: vec!["Run a leak scan to see exactly what your current path exposes.".to_owned()],
        can_adopt: false,
    }
}

/// Turn a detected provider into a proxy endpoint Aegis can adopt, when possible.
///
/// Accepts `host:port` or a full `scheme://host:port`; returns a normalised `host:port`.
#[must_use]
pub fn adopt_endpoint(detected: &Detected) -> Option<(String, u16)> {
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
    Some((host.trim().to_owned(), port))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_environment_is_none() {
        let detected = detect(&EnvSignals::default());
        assert_eq!(detected.kind, VpnKind::None);
        assert!(!detected.can_adopt);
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
        assert_eq!(
            adopt_endpoint(&detected),
            Some(("127.0.0.1".to_owned(), 10810))
        );
    }

    #[test]
    fn tun_vpn_is_not_adoptable() {
        let detected = detect(&EnvSignals {
            tun_ifaces: vec!["utun3".to_owned()],
            ..Default::default()
        });
        assert_eq!(detected.kind, VpnKind::TunVpn);
        assert!(!detected.can_adopt);
        assert!(adopt_endpoint(&detected).is_none());
    }

    #[test]
    fn env_proxy_is_adoptable() {
        let detected = detect(&EnvSignals {
            env_proxy: Some("socks5://127.0.0.1:1080".to_owned()),
            ..Default::default()
        });
        assert_eq!(detected.kind, VpnKind::EnvProxy);
        assert_eq!(
            adopt_endpoint(&detected),
            Some(("127.0.0.1".to_owned(), 1080))
        );
    }

    #[test]
    fn vpn_app_is_reported() {
        let detected = detect(&EnvSignals {
            vpn_apps: vec!["openvpn".to_owned()],
            ..Default::default()
        });
        assert_eq!(detected.kind, VpnKind::VpnApp);
        assert!(!detected.gaps.is_empty());
    }

    #[test]
    fn adopt_rejects_bad_endpoints() {
        let detected = Detected {
            kind: VpnKind::LocalProxy,
            target: Some("127.0.0.1:0".to_owned()),
            summary: String::new(),
            gaps: Vec::new(),
            can_adopt: true,
        };
        assert!(adopt_endpoint(&detected).is_none());
    }
}
