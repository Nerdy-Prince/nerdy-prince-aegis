//! Network posture: from signals a scan can actually observe, decide whether the
//! user's traffic is really tunnelled — and where it still leaks.
//!
//! This is deliberately pure: no sockets, no system calls. The shell measures the
//! signals and hands them here, so the classification stays unit-testable and the
//! UI can never invent a "safe" result the network did not show.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Classified state of the live network path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TunnelState {
    /// No proxy is configured, so traffic leaves directly.
    Direct,
    /// A proxy is configured, but the observed exit did not change — it is leaking.
    Leaking,
    /// The exit changed, but at least one channel (IPv6/timezone) still escapes.
    Partial,
    /// The exit changed and no measured channel leaks.
    Contained,
    /// Not enough evidence to classify.
    Unknown,
}

/// A recommended next step, and whether Aegis can take it without a privileged helper.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PostureAction {
    /// Stable id.
    pub id: String,
    /// Short title.
    pub title: String,
    /// Plain-language detail.
    pub detail: String,
    /// True when Aegis can do it without root / administrator rights.
    pub safe_auto: bool,
}

/// Raw, honest signals a scan can observe. Every field is measured, never assumed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PostureSignals {
    /// A proxy profile is set (host is not empty).
    pub proxy_configured: bool,
    /// The public IP seen on the direct path, if it was measured.
    pub direct_ip: Option<String>,
    /// The public IP seen through the proxy, if it was measured.
    pub exit_ip: Option<String>,
    /// A directly reachable IPv6 address exists (IPv6 can bypass an IPv4 tunnel).
    pub ipv6_leak: bool,
    /// The system timezone disagrees with the chosen exit region.
    pub timezone_mismatch: bool,
    /// The DNS resolver seen through the tunnel equals the direct resolver (DNS is not tunnelled).
    pub dns_leak: bool,
}

/// The classified posture, with the signals and recommended actions behind it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Posture {
    /// Classified state.
    pub state: TunnelState,
    /// One-line summary of what was observed.
    pub summary: String,
    /// The direct-path public IP, if known.
    pub direct_ip: Option<String>,
    /// The tunnel exit public IP, if known.
    pub exit_ip: Option<String>,
    /// Human labels for the channels that still leak.
    pub leaks: Vec<String>,
    /// Recommended next steps, safest first.
    pub actions: Vec<PostureAction>,
}

/// Classify the posture from observed signals. Pure; performs no I/O.
#[must_use]
pub fn assess(signals: &PostureSignals) -> Posture {
    let direct = signals.direct_ip.clone();
    let exit = signals.exit_ip.clone();

    if !signals.proxy_configured {
        return Posture {
            state: TunnelState::Direct,
            summary: "No proxy is set — traffic is leaving directly.".to_owned(),
            direct_ip: direct,
            exit_ip: exit,
            leaks: vec!["whole path".to_owned()],
            actions: vec![PostureAction {
                id: "set_proxy".to_owned(),
                title: "Set a proxy profile".to_owned(),
                detail: "Open Tunnel and point Aegis at the SOCKS5/HTTP proxy you trust."
                    .to_owned(),
                safe_auto: false,
            }],
        };
    }

    let exit_missing = match &exit {
        Some(value) => value.is_empty(),
        None => true,
    };
    if exit_missing {
        return Posture {
            state: TunnelState::Unknown,
            summary: "A proxy is set, but its exit IP was not measured.".to_owned(),
            direct_ip: direct,
            exit_ip: exit,
            leaks: Vec::new(),
            actions: vec![PostureAction {
                id: "test_proxy".to_owned(),
                title: "Test the proxy".to_owned(),
                detail: "Run a reachability or leak scan while the proxy is up.".to_owned(),
                safe_auto: true,
            }],
        };
    }

    let same_as_direct = match (&direct, &exit) {
        (Some(d), Some(e)) => !d.is_empty() && d == e,
        _ => false,
    };
    if same_as_direct {
        return Posture {
            state: TunnelState::Leaking,
            summary: "The proxy is not changing your public IP — traffic is leaking.".to_owned(),
            direct_ip: direct,
            exit_ip: exit,
            leaks: vec!["public IP".to_owned()],
            actions: vec![PostureAction {
                id: "check_proxy".to_owned(),
                title: "Check the proxy endpoint".to_owned(),
                detail:
                    "The exit matches the direct IP. Verify host, port, protocol and credentials."
                        .to_owned(),
                safe_auto: false,
            }],
        };
    }

    let mut leaks = Vec::new();
    if signals.ipv6_leak {
        leaks.push("IPv6".to_owned());
    }
    if signals.dns_leak {
        leaks.push("DNS".to_owned());
    }
    if signals.timezone_mismatch {
        leaks.push("timezone".to_owned());
    }

    if leaks.is_empty() {
        Posture {
            state: TunnelState::Contained,
            summary: "The exit changed and no measured channel leaks.".to_owned(),
            direct_ip: direct,
            exit_ip: exit,
            leaks,
            actions: Vec::new(),
        }
    } else {
        let mut actions = Vec::new();
        if signals.dns_leak {
            actions.push(PostureAction {
                id: "fix_dns".to_owned(),
                title: "Tunnel DNS".to_owned(),
                detail: "The resolver is the same with and without the tunnel — queries leak."
                    .to_owned(),
                safe_auto: false,
            });
        }
        if signals.ipv6_leak {
            actions.push(PostureAction {
                id: "fix_ipv6".to_owned(),
                title: "Close the IPv6 path".to_owned(),
                detail: "IPv6 is reachable directly; route it through the tunnel or disable it."
                    .to_owned(),
                safe_auto: false,
            });
        }
        if signals.timezone_mismatch {
            actions.push(PostureAction {
                id: "fix_timezone".to_owned(),
                title: "Align the timezone".to_owned(),
                detail: "The clock's UTC offset disagrees with your exit region.".to_owned(),
                safe_auto: true,
            });
        }
        Posture {
            state: TunnelState::Partial,
            summary: format!("Exit changed, but {} still leaks.", leaks.join(" and ")),
            direct_ip: direct,
            exit_ip: exit,
            leaks,
            actions,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signals() -> PostureSignals {
        PostureSignals {
            proxy_configured: true,
            direct_ip: Some("203.0.113.10".to_owned()),
            exit_ip: Some("198.51.100.20".to_owned()),
            ipv6_leak: false,
            timezone_mismatch: false,
            dns_leak: false,
        }
    }

    #[test]
    fn no_proxy_is_direct() {
        let posture = assess(&PostureSignals {
            proxy_configured: false,
            ..signals()
        });
        assert_eq!(posture.state, TunnelState::Direct);
        assert_eq!(posture.actions[0].id, "set_proxy");
    }

    #[test]
    fn matching_exit_is_leaking() {
        let posture = assess(&PostureSignals {
            exit_ip: Some("203.0.113.10".to_owned()),
            ..signals()
        });
        assert_eq!(posture.state, TunnelState::Leaking);
        assert!(posture.leaks.iter().any(|l| l == "public IP"));
    }

    #[test]
    fn missing_exit_is_unknown() {
        let posture = assess(&PostureSignals {
            exit_ip: None,
            ..signals()
        });
        assert_eq!(posture.state, TunnelState::Unknown);
    }

    #[test]
    fn clean_exit_change_is_contained_with_no_actions() {
        let posture = assess(&signals());
        assert_eq!(posture.state, TunnelState::Contained);
        assert!(posture.actions.is_empty());
        assert!(posture.leaks.is_empty());
    }

    #[test]
    fn ipv6_and_timezone_make_it_partial() {
        let posture = assess(&PostureSignals {
            ipv6_leak: true,
            timezone_mismatch: true,
            ..signals()
        });
        assert_eq!(posture.state, TunnelState::Partial);
        assert_eq!(posture.leaks.len(), 2);
        assert_eq!(posture.actions.len(), 2);
    }

    #[test]
    fn dns_leak_is_reported_and_ordered_first() {
        let posture = assess(&PostureSignals {
            dns_leak: true,
            ..signals()
        });
        assert_eq!(posture.state, TunnelState::Partial);
        assert_eq!(posture.leaks, vec!["DNS".to_owned()]);
        assert_eq!(posture.actions[0].id, "fix_dns");
    }
}
