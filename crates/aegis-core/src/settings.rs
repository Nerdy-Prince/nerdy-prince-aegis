//! User settings and the permission envelope.
//!
//! Permissions are derived, not stored. Network access is off until the user grants it
//! with a deliberate hold, and every grant is audited.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    error::CoreError,
    proxy::ProxyProfile,
    regions::{self, DEFAULT_REGION},
};

/// Default IP-echo endpoint used for leak probes.
pub const DEFAULT_IP_ECHO: &str = "https://api.ipify.org";
/// Default IPv6 echo endpoint.
pub const DEFAULT_IPV6_ECHO: &str = "https://api6.ipify.org";
/// Default DNS-leak indicator endpoint.
pub const DEFAULT_DNS_ECHO: &str = "https://edns.ip-api.com/json";
/// Default NTP server for clock-drift measurement.
pub const DEFAULT_NTP: &str = "time.cloudflare.com";
/// Default geolocation endpoint used for home-country awareness.
pub const DEFAULT_GEO_ECHO: &str = "https://ipwho.is/";

fn default_ip_echo() -> String {
    DEFAULT_IP_ECHO.to_owned()
}
fn default_ipv6_echo() -> String {
    DEFAULT_IPV6_ECHO.to_owned()
}
fn default_dns_echo() -> String {
    DEFAULT_DNS_ECHO.to_owned()
}
fn default_ntp() -> String {
    DEFAULT_NTP.to_owned()
}
fn default_geo_echo() -> String {
    DEFAULT_GEO_ECHO.to_owned()
}

/// Persisted settings. Unknown/new fields default so older files keep loading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Settings {
    /// Selected exit region code.
    pub target_region: String,
    /// Whether the user has granted outbound-network permission.
    #[serde(default)]
    pub allow_network: bool,
    /// Proxy the user wants to route through.
    #[serde(default)]
    pub proxy: ProxyProfile,
    /// Endpoint used to discover the public IP.
    #[serde(default = "default_ip_echo")]
    pub ip_echo_url: String,
    /// Endpoint used for the IPv6 leak probe.
    #[serde(default = "default_ipv6_echo")]
    pub ipv6_echo_url: String,
    /// Endpoint that reports the resolver that served the query.
    #[serde(default = "default_dns_echo")]
    pub dns_echo_url: String,
    /// NTP server for clock-drift measurement.
    #[serde(default = "default_ntp")]
    pub ntp_server: String,
    /// The country the user is physically in. When set, any probe that still points back
    /// at it raises a dedicated alarm, separate from the ordinary leak checks.
    #[serde(default)]
    pub home_country: Option<String>,
    /// Endpoint that resolves the country of an IP, used for home-country awareness.
    #[serde(default = "default_geo_echo")]
    pub geo_echo_url: String,
    /// When true, Aegis runs a leak scan on launch, reacts to the live posture, and does
    /// nothing if there is nothing to fix. It never changes system routing on its own.
    #[serde(default)]
    pub auto_guard: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            target_region: DEFAULT_REGION.to_owned(),
            allow_network: false,
            proxy: ProxyProfile::default(),
            ip_echo_url: default_ip_echo(),
            ipv6_echo_url: default_ipv6_echo(),
            dns_echo_url: default_dns_echo(),
            ntp_server: default_ntp(),
            home_country: None,
            geo_echo_url: default_geo_echo(),
            auto_guard: false,
        }
    }
}

impl Settings {
    /// Validate the selected region and proxy.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Validation`] for an unknown region or bad proxy profile.
    pub fn validated(self) -> Result<Self, CoreError> {
        if regions::find(&self.target_region).is_none() {
            return Err(CoreError::validation(format!(
                "Unknown exit region: {}",
                self.target_region
            )));
        }
        if let Some(code) = &self.home_country {
            if !code.trim().is_empty() && crate::countries::find(code).is_none() {
                return Err(CoreError::validation(format!(
                    "Unknown home country: {code}"
                )));
            }
        }
        self.proxy.validated()?;
        Ok(self)
    }
}

/// How much damage an incorrect permission toggle could cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RiskLevel {
    /// No external effect.
    Low,
    /// Changes visible identity or timing.
    Elevated,
    /// Can expose real traffic.
    Critical,
}

/// A permission row in the consent envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionState {
    /// Stable identifier.
    pub id: String,
    /// Short label.
    pub label: String,
    /// What the permission would do.
    pub description: String,
    /// Current state.
    pub enabled: bool,
    /// Locked permissions cannot be toggled in this build.
    pub locked: bool,
    /// Why it is locked, in plain language.
    pub reason: Option<String>,
    /// Risk classification.
    pub risk: RiskLevel,
}

/// The current permission envelope, reflecting the user's network consent.
#[must_use]
pub fn permissions(allow_network: bool) -> Vec<PermissionState> {
    vec![
        PermissionState {
            id: "local_only".to_owned(),
            label: "Local-only mode".to_owned(),
            description: "All state stays on this device until you explicitly open the network."
                .to_owned(),
            enabled: !allow_network,
            locked: true,
            reason: Some("Toggle it off by granting Network egress below.".to_owned()),
            risk: RiskLevel::Low,
        },
        PermissionState {
            id: "egress".to_owned(),
            label: "Network egress".to_owned(),
            description:
                "Allow Aegis to open TCP/UDP connections for reachability and leak probes."
                    .to_owned(),
            enabled: allow_network,
            locked: false,
            reason: None,
            risk: RiskLevel::Critical,
        },
        PermissionState {
            id: "system_proxy".to_owned(),
            label: "Apply system proxy".to_owned(),
            description: "Write your proxy into the OS network settings so other apps use it too."
                .to_owned(),
            enabled: false,
            locked: false,
            reason: Some(
                "Restricted to this app only until you export it to the system.".to_owned(),
            ),
            risk: RiskLevel::Elevated,
        },
        PermissionState {
            id: "telemetry".to_owned(),
            label: "Telemetry".to_owned(),
            description: "Send anonymous usage data to a remote service.".to_owned(),
            enabled: false,
            locked: true,
            reason: Some(
                "Aegis has no telemetry by design. This switch will never exist.".to_owned(),
            ),
            risk: RiskLevel::Low,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_are_valid() {
        assert!(Settings::default().validated().is_ok());
        assert!(Settings {
            target_region: "xx".to_owned(),
            ..Default::default()
        }
        .validated()
        .is_err());
    }

    #[test]
    fn home_country_must_be_known() {
        let ok = Settings {
            home_country: Some("ir".to_owned()),
            ..Default::default()
        };
        assert!(ok.validated().is_ok());
        let bad = Settings {
            home_country: Some("zz".to_owned()),
            ..Default::default()
        };
        assert!(bad.validated().is_err());
    }

    #[test]
    fn network_starts_closed() {
        let defaults = Settings::default();
        assert!(!defaults.allow_network);
        let envelope = permissions(false);
        let egress = envelope
            .iter()
            .find(|item| item.id == "egress")
            .expect("egress row");
        assert!(!egress.enabled);
        assert_eq!(egress.risk, RiskLevel::Critical);

        let opened = permissions(true);
        let egress = opened
            .iter()
            .find(|item| item.id == "egress")
            .expect("egress row");
        assert!(egress.enabled);
    }
}
