//! Split-tunnel policy: decide, for a destination, whether traffic should go through the
//! tunnel or leave **directly**.
//!
//! This is the "don't tunnel my own country" feature. It is deliberately pure and
//! deterministic: the shell feeds it a host name (and optionally an IP) and gets back a
//! [`Route`] plus the human reason. No sockets, no DNS, no system calls — so the decision
//! can be audited, unit-tested, and never surprises the user.
//!
//! Rule precedence (first match wins):
//! 1. An explicit `allow` (force tunnel) entry.
//! 2. An explicit `bypass` CIDR for a literal IP.
//! 3. An explicit `bypass` domain suffix (longest suffix wins).
//! 4. A country bypass matching the host's country-code TLD (e.g. `.ir`).
//! 5. Otherwise the default route (tunnel).
//!
//! Loopback and private ranges are always direct: tunnelling them is never correct and
//! would break local services.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::CoreError;

/// Where a destination's traffic should go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Route {
    /// Through the tunnel / proxy.
    Tunnel,
    /// Leave directly, without the tunnel (split-tunnel bypass).
    Direct,
}

impl Route {
    /// Stable label for the UI and logs.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tunnel => "tunnel",
            Self::Direct => "direct",
        }
    }
}

/// Why a [`Route`] was chosen — shown in the UI so nothing is a black box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RouteDecision {
    /// The chosen route.
    pub route: Route,
    /// Short machine reason (`allow_rule`, `bypass_domain`, `country_tld`, `private`, `default`).
    pub reason: String,
    /// The rule or country that matched, if any.
    pub matched: Option<String>,
}

impl RouteDecision {
    fn new(route: Route, reason: &str, matched: Option<String>) -> Self {
        Self {
            route,
            reason: reason.to_owned(),
            matched,
        }
    }
}

/// The user's split-tunnel configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BypassPolicy {
    /// Master switch. When off, **every** destination is tunnelled (nothing bypasses).
    pub enabled: bool,
    /// Countries whose destinations should stay direct, as uppercase ISO codes (`IR`).
    pub countries: Vec<String>,
    /// Domain suffixes that should stay direct (`ir`, `example.ir`).
    pub domains: Vec<String>,
    /// CIDR ranges that should stay direct (`192.168.0.0/16`).
    pub cidrs: Vec<String>,
    /// Domains that must **always** be tunnelled even if a rule above would bypass them.
    pub force_tunnel: Vec<String>,
    /// Keep loopback/private ranges direct even when the switch is off.
    pub always_direct_private: bool,
}

impl Default for BypassPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            countries: Vec::new(),
            domains: Vec::new(),
            cidrs: Vec::new(),
            force_tunnel: Vec::new(),
            always_direct_private: true,
        }
    }
}

/// Maximum entries in a single list; keeps the matcher bounded and the UI honest.
pub const MAX_RULES: usize = 512;

impl BypassPolicy {
    /// Validate every rule. Bad input is rejected rather than silently ignored.
    ///
    /// # Errors
    /// Returns [`CoreError::Validation`] naming the offending rule.
    pub fn validated(self) -> Result<Self, CoreError> {
        if self.countries.len() > MAX_RULES
            || self.domains.len() > MAX_RULES
            || self.cidrs.len() > MAX_RULES
            || self.force_tunnel.len() > MAX_RULES
        {
            return Err(CoreError::validation(format!(
                "A bypass list may hold at most {MAX_RULES} entries."
            )));
        }
        for code in &self.countries {
            let upper = code.trim().to_ascii_uppercase();
            if upper.len() != 2 || !upper.bytes().all(|b| b.is_ascii_alphabetic()) {
                return Err(CoreError::validation(format!(
                    "\"{code}\" is not a two-letter country code."
                )));
            }
        }
        for domain in self.domains.iter().chain(self.force_tunnel.iter()) {
            let cleaned = normalize_domain(domain);
            if cleaned.is_empty()
                || !cleaned
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
            {
                return Err(CoreError::validation(format!(
                    "\"{domain}\" is not a valid domain suffix."
                )));
            }
        }
        for cidr in &self.cidrs {
            if parse_cidr(cidr.trim()).is_none() {
                return Err(CoreError::validation(format!(
                    "\"{cidr}\" is not a valid CIDR range."
                )));
            }
        }
        Ok(self)
    }

    /// Decide the route for a host name (and an optional literal IP).
    #[must_use]
    pub fn decide(&self, host: &str, ip: Option<IpAddr>) -> RouteDecision {
        let host = normalize_domain(host);

        if let Some(ip) = ip {
            if is_private(ip) {
                return if self.always_direct_private {
                    RouteDecision::new(Route::Direct, "private", Some(ip.to_string()))
                } else {
                    RouteDecision::new(Route::Tunnel, "default", None)
                };
            }
        }

        // Force-tunnel always wins, so a user can carve an exception into a country rule.
        if let Some(rule) = longest_suffix_match(&host, &self.force_tunnel) {
            return RouteDecision::new(Route::Tunnel, "allow_rule", Some(rule));
        }

        if !self.enabled {
            return RouteDecision::new(Route::Tunnel, "default", None);
        }

        if let Some(ip) = ip {
            if let Some(cidr) = self
                .cidrs
                .iter()
                .find(|cidr| cidr_contains(cidr.trim(), ip))
                .cloned()
            {
                return RouteDecision::new(Route::Direct, "bypass_cidr", Some(cidr));
            }
        }

        if let Some(rule) = longest_suffix_match(&host, &self.domains) {
            return RouteDecision::new(Route::Direct, "bypass_domain", Some(rule));
        }

        if let Some(code) = tld_country(&host) {
            if self.countries.iter().any(|c| c.eq_ignore_ascii_case(&code)) {
                return RouteDecision::new(Route::Direct, "country_tld", Some(code));
            }
        }

        RouteDecision::new(Route::Tunnel, "default", None)
    }

    /// A human summary such as `IR, CN · 2 domains`.
    #[must_use]
    pub fn summary(&self) -> String {
        if !self.enabled {
            return "off — everything is tunnelled".to_owned();
        }
        let mut parts = Vec::new();
        if !self.countries.is_empty() {
            parts.push(self.countries.join(", "));
        }
        if !self.domains.is_empty() {
            parts.push(format!("{} domain(s)", self.domains.len()));
        }
        if !self.cidrs.is_empty() {
            parts.push(format!("{} range(s)", self.cidrs.len()));
        }
        if parts.is_empty() {
            "on — no bypass rules yet".to_owned()
        } else {
            parts.join(" · ")
        }
    }
}

/// Lowercase a host and strip a scheme, path, port and a leading `www.`/`*.`.
fn normalize_domain(input: &str) -> String {
    let mut host = input.trim().to_ascii_lowercase();
    if let Some(pos) = host.find("://") {
        host = host[pos + 3..].to_owned();
    }
    if let Some(pos) = host.find('/') {
        host.truncate(pos);
    }
    if let Some(pos) = host.rfind(':') {
        // Only strip when it is a port, not an IPv6 separator.
        if host[pos + 1..].bytes().all(|b| b.is_ascii_digit()) && !host[pos + 1..].is_empty() {
            host.truncate(pos);
        }
    }
    host.trim_start_matches("*.")
        .trim_start_matches("www.")
        .trim_end_matches('.')
        .to_owned()
}

/// The longest matching suffix from `rules`, normalised, or `None`.
fn longest_suffix_match(host: &str, rules: &[String]) -> Option<String> {
    if host.is_empty() {
        return None;
    }
    let mut best: Option<String> = None;
    for rule in rules {
        let rule = normalize_domain(rule);
        if rule.is_empty() {
            continue;
        }
        if host == rule || host.ends_with(&format!(".{rule}")) {
            let better = match best.as_ref() {
                Some(current) => rule.len() > current.len(),
                None => true,
            };
            if better {
                best = Some(rule);
            }
        }
    }
    best
}

/// Map a host's country-code TLD to an uppercase ISO code (`example.ir` → `IR`).
#[must_use]
pub fn tld_country(host: &str) -> Option<String> {
    let host = normalize_domain(host);
    let tld = host.rsplit('.').next()?;
    if tld.len() == 2 && tld.bytes().all(|b| b.is_ascii_alphabetic()) {
        Some(tld.to_ascii_uppercase())
    } else {
        None
    }
}

/// Whether an IP is loopback, link-local, private, or otherwise not public.
#[must_use]
pub fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_unspecified()
                || v4.is_documentation()
                || v4.octets()[0] == 100 && (64..128).contains(&v4.octets()[1]) // CGNAT 100.64/10
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || (v6.segments()[0] & 0xfe00) == 0xfc00 // ULA fc00::/7
                || (v6.segments()[0] & 0xffc0) == 0xfe80 // link-local fe80::/10
        }
    }
}

struct Cidr {
    base: IpAddr,
    prefix: u8,
}

fn parse_cidr(text: &str) -> Option<Cidr> {
    let (addr, prefix) = text.split_once('/')?;
    let base: IpAddr = addr.trim().parse().ok()?;
    let prefix: u8 = prefix.trim().parse().ok()?;
    let max = match base {
        IpAddr::V4(_) => 32,
        IpAddr::V6(_) => 128,
    };
    if prefix > max {
        return None;
    }
    Some(Cidr { base, prefix })
}

fn cidr_contains(text: &str, ip: IpAddr) -> bool {
    let Some(cidr) = parse_cidr(text) else {
        return false;
    };
    match (cidr.base, ip) {
        (IpAddr::V4(base), IpAddr::V4(ip)) => v4_contains(base, cidr.prefix, ip),
        (IpAddr::V6(base), IpAddr::V6(ip)) => v6_contains(base, cidr.prefix, ip),
        _ => false,
    }
}

fn v4_contains(base: Ipv4Addr, prefix: u8, ip: Ipv4Addr) -> bool {
    if prefix == 0 {
        return true;
    }
    let mask = u32::MAX << (32 - u32::from(prefix));
    (u32::from(base) & mask) == (u32::from(ip) & mask)
}

fn v6_contains(base: Ipv6Addr, prefix: u8, ip: Ipv6Addr) -> bool {
    if prefix == 0 {
        return true;
    }
    let mask = u128::MAX << (128 - u32::from(prefix));
    (u128::from(base) & mask) == (u128::from(ip) & mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> BypassPolicy {
        BypassPolicy {
            enabled: true,
            countries: vec!["IR".to_owned()],
            domains: vec!["example.ir".to_owned()],
            cidrs: vec!["192.168.0.0/16".to_owned()],
            force_tunnel: vec!["shop.example.ir".to_owned()],
            always_direct_private: true,
        }
    }

    #[test]
    fn disabled_policy_tunnels_everything_public() {
        let mut p = policy();
        p.enabled = false;
        let decision = p.decide("digikala.ir", None);
        assert_eq!(decision.route, Route::Tunnel);
        assert_eq!(decision.reason, "default");
    }

    #[test]
    fn country_tld_is_bypassed() {
        let decision = policy().decide("digikala.ir", None);
        assert_eq!(decision.route, Route::Direct);
        assert_eq!(decision.reason, "country_tld");
        assert_eq!(decision.matched.as_deref(), Some("IR"));
    }

    #[test]
    fn non_matching_country_is_tunnelled() {
        assert_eq!(policy().decide("google.com", None).route, Route::Tunnel);
    }

    #[test]
    fn force_tunnel_beats_a_country_rule() {
        let decision = policy().decide("shop.example.ir", None);
        assert_eq!(decision.route, Route::Tunnel);
        assert_eq!(decision.reason, "allow_rule");
    }

    #[test]
    fn loopback_and_private_are_always_direct() {
        let mut p = policy();
        p.enabled = false;
        let loopback: IpAddr = "127.0.0.1".parse().unwrap();
        assert_eq!(p.decide("localhost", Some(loopback)).route, Route::Direct);
        let lan: IpAddr = "192.168.1.5".parse().unwrap();
        assert_eq!(p.decide("router.lan", Some(lan)).route, Route::Direct);
    }

    #[test]
    fn cidr_matching_works_for_v4_and_v6() {
        assert!(cidr_contains("10.0.0.0/8", "10.5.4.3".parse().unwrap()));
        assert!(!cidr_contains("10.0.0.0/8", "11.5.4.3".parse().unwrap()));
        assert!(cidr_contains(
            "2001:db8::/32",
            "2001:db8::1".parse().unwrap()
        ));
        assert!(!cidr_contains(
            "2001:db8::/32",
            "2001:db9::1".parse().unwrap()
        ));
    }

    #[test]
    fn normalizes_scheme_path_and_port() {
        assert_eq!(
            normalize_domain("https://WWW.Example.IR:8080/x"),
            "example.ir"
        );
        assert_eq!(normalize_domain("*.foo.ir"), "foo.ir");
    }

    #[test]
    fn validation_rejects_bad_rules() {
        let bad_country = BypassPolicy {
            countries: vec!["IRAN".to_owned()],
            ..Default::default()
        };
        assert!(bad_country.validated().is_err());
        let bad_cidr = BypassPolicy {
            cidrs: vec!["300.1.1.1/33".to_owned()],
            ..Default::default()
        };
        assert!(bad_cidr.validated().is_err());
        assert!(policy().validated().is_ok());
    }

    #[test]
    fn longest_suffix_wins() {
        let p = BypassPolicy {
            enabled: true,
            domains: vec!["ir".to_owned(), "news.example.ir".to_owned()],
            ..Default::default()
        };
        assert_eq!(
            p.decide("a.news.example.ir", None).matched.as_deref(),
            Some("news.example.ir")
        );
    }

    #[test]
    fn tld_country_reads_last_label_only() {
        assert_eq!(tld_country("a.b.ir").as_deref(), Some("IR"));
        assert_eq!(tld_country("example.com"), None);
        assert_eq!(tld_country("nodot"), None);
    }
}
