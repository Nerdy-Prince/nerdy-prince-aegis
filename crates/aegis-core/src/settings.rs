//! User settings and the permission envelope.
//!
//! Permissions are derived, not stored. Network access is off until the user grants it
//! with a deliberate hold, and every grant is audited.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    error::CoreError,
    policy::BypassPolicy,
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
/// Default exit-reputation endpoint (proxy/VPN/hosting flags + owner + country).
///
/// The free tier of this endpoint is HTTP-only (its HTTPS endpoint requires a paid
/// key), so Aegis defaults to HTTP for this one, non-sensitive reputation lookup.
pub const DEFAULT_REPUTATION_ECHO: &str = "http://ip-api.com/json/";
/// RDAP bootstrap used to read the registered country of an address.
pub const DEFAULT_RDAP_ECHO: &str = "https://rdap.arin.net/registry/ip/";

fn default_true() -> bool {
    true
}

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
fn default_reputation_echo() -> String {
    DEFAULT_REPUTATION_ECHO.to_owned()
}
fn default_rdap_echo() -> String {
    DEFAULT_RDAP_ECHO.to_owned()
}

/// How often the auto-guard re-runs its check while the app stays open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum GuardInterval {
    /// Only once, at launch.
    Launch,
    /// Every 5 minutes.
    FiveMinutes,
    /// Every 15 minutes.
    #[default]
    FifteenMinutes,
    /// Every hour.
    Hourly,
}

impl GuardInterval {
    /// Seconds between runs; `None` for launch-only.
    #[must_use]
    pub const fn seconds(self) -> Option<u64> {
        match self {
            Self::Launch => None,
            Self::FiveMinutes => Some(300),
            Self::FifteenMinutes => Some(900),
            Self::Hourly => Some(3600),
        }
    }

    /// Human label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Launch => "at launch only",
            Self::FiveMinutes => "every 5 minutes",
            Self::FifteenMinutes => "every 15 minutes",
            Self::Hourly => "every hour",
        }
    }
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
    /// Endpoint that reports reputation flags (proxy/VPN/hosting) and the network owner.
    #[serde(default = "default_reputation_echo")]
    pub reputation_echo_url: String,
    /// RDAP bootstrap used to read an address's registered country.
    #[serde(default = "default_rdap_echo")]
    pub rdap_echo_url: String,
    /// When true, Aegis runs a leak scan on launch, reacts to the live posture, and does
    /// nothing if there is nothing to fix. It never changes system routing on its own.
    #[serde(default)]
    pub auto_guard: bool,
    /// How often the auto-guard repeats while the app is open.
    #[serde(default)]
    pub guard_interval: GuardInterval,
    /// When true, Aegis watches for an already-running VPN/proxy and reacts to it
    /// ("smart mode"). Purely observational unless the user adopts the endpoint.
    #[serde(default = "default_true")]
    pub smart_mode: bool,
    /// Split-tunnel bypass policy (don't tunnel your own country, etc.).
    #[serde(default)]
    pub bypass: BypassPolicy,
    /// Keep the OS proxy in sync with the selected profile while the app runs.
    #[serde(default)]
    pub keep_system_proxy: bool,
    /// Ask for administrator rights at launch so Aegis can close every leak channel it
    /// knows about (IPv6 + a fail-closed ruleset). Without it, only userspace fixes run.
    #[serde(default = "default_true")]
    pub admin_mode: bool,
    /// Install a fail-closed nftables ruleset while connected (requires admin).
    #[serde(default)]
    pub kill_switch: bool,
    /// The tunnel server's own address(es) (the VPN endpoint), as `a.b.c.d/32` or a
    /// `v6/128`. The fail-closed ruleset must let the tunnel's encrypted transport reach
    /// these directly, or a fail-closed IPv4 drop would cut the tunnel itself. Only used
    /// when `kill_switch` is on and a tunnel is present.
    #[serde(default)]
    pub tunnel_endpoints: Vec<String>,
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
            reputation_echo_url: default_reputation_echo(),
            rdap_echo_url: default_rdap_echo(),
            auto_guard: false,
            guard_interval: GuardInterval::FifteenMinutes,
            smart_mode: true,
            bypass: BypassPolicy::default(),
            keep_system_proxy: false,
            admin_mode: true,
            kill_switch: false,
            tunnel_endpoints: Vec::new(),
        }
    }
}

impl Settings {
    /// Validate the selected region, proxy, endpoints and bypass rules.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Validation`] for an unknown region, bad proxy profile, a
    /// non-`http(s)` endpoint, or an invalid bypass rule.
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

        for (field, url) in [
            ("IP echo", &self.ip_echo_url),
            ("IPv6 echo", &self.ipv6_echo_url),
            ("DNS echo", &self.dns_echo_url),
            ("Geolocation", &self.geo_echo_url),
            ("Reputation", &self.reputation_echo_url),
            ("RDAP", &self.rdap_echo_url),
        ] {
            validate_url(url)
                .map_err(|reason| CoreError::validation(format!("{field} endpoint {reason}")))?;
        }
        validate_host(&self.ntp_server)?;

        let bypass = self.bypass.clone().validated()?;
        Ok(Self { bypass, ..self })
    }
}

/// Require an `http(s)://` endpoint with a host and no whitespace/control characters.
fn validate_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("is empty.".to_owned());
    }
    if trimmed.len() > 2048 {
        return Err("is too long.".to_owned());
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("contains whitespace or control characters.".to_owned());
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or_else(|| "must start with http:// or https://.".to_owned())?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() {
        return Err("has no host.".to_owned());
    }
    Ok(())
}

/// A host name or IP with no scheme or path.
fn validate_host(value: &str) -> Result<(), CoreError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(CoreError::validation("The NTP server is empty."));
    }
    if trimmed.len() > 253
        || trimmed
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '/' | '\\' | '@'))
    {
        return Err(CoreError::validation(
            "The NTP server must be a plain host name or IP address.",
        ));
    }
    Ok(())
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

    #[test]
    fn endpoints_must_be_http() {
        assert!(validate_url("https://api.ipify.org").is_ok());
        assert!(validate_url("http://127.0.0.1:8080/x").is_ok());
        assert!(validate_url("file:///etc/passwd").is_err());
        assert!(validate_url("gopher://x").is_err());
        assert!(validate_url("https://").is_err());
        assert!(validate_url("https://a b.com").is_err());
    }

    #[test]
    fn bad_endpoint_rejects_settings() {
        let bad = Settings {
            ip_echo_url: "ftp://nope".to_owned(),
            ..Default::default()
        };
        assert!(bad.validated().is_err());
    }

    #[test]
    fn bypass_rules_are_validated() {
        let bad = Settings {
            bypass: BypassPolicy {
                countries: vec!["IRAN".to_owned()],
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(bad.validated().is_err());
    }

    #[test]
    fn guard_interval_seconds() {
        assert_eq!(GuardInterval::Launch.seconds(), None);
        assert_eq!(GuardInterval::FiveMinutes.seconds(), Some(300));
        assert_eq!(GuardInterval::Hourly.seconds(), Some(3600));
    }
}
