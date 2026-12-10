//! Exit-node quality: turn raw signals about the tunnel exit into a human verdict.
//!
//! The same idea as the "exit-node quality" panel in AntiSanction Guard v3: a commercial
//! VPN exit is often fine for reading a page but terrible for anything that checks IP
//! reputation. This module scores an exit **purely from measured signals** so the shell
//! never has to invent a reassuring answer.
//!
//! Nothing here is a security guarantee; it is a *risk estimate*, and the notes say so.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Broad category of the exit address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ExitKind {
    /// A home/small-business ISP address — the least suspicious.
    Residential,
    /// A mobile carrier address.
    Mobile,
    /// A hosting / datacenter / cloud address — commonly flagged.
    Datacenter,
    /// A known commercial VPN range.
    Vpn,
    /// A Tor exit.
    Tor,
    /// Nothing useful was measured.
    Unknown,
}

impl ExitKind {
    /// Human label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Residential => "residential",
            Self::Mobile => "mobile",
            Self::Datacenter => "datacenter",
            Self::Vpn => "commercial VPN",
            Self::Tor => "Tor exit",
            Self::Unknown => "unknown",
        }
    }
}

/// Raw, measured signals about an exit address. Every field is what a probe actually saw.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExitSignals {
    /// The reputation endpoint flagged the address as a proxy.
    pub proxy: bool,
    /// The reputation endpoint flagged it as a hosting/datacenter range.
    pub hosting: bool,
    /// The reputation endpoint flagged it as a VPN.
    pub vpn: bool,
    /// The reputation endpoint flagged it as Tor.
    pub tor: bool,
    /// The country in the IP registry (RDAP), uppercase.
    pub registered_country: Option<String>,
    /// The country ordinary geolocation reports, uppercase.
    pub geo_country: Option<String>,
    /// The network/owner name from RDAP or the reputation endpoint.
    pub owner: Option<String>,
}

/// The classified exit quality.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExitQuality {
    /// Broad category.
    pub kind: ExitKind,
    /// 0–100 trust score (higher is better). Not a guarantee.
    pub score: u8,
    /// True when the registry country disagrees with geolocation — a common VPN tell.
    pub registry_mismatch: bool,
    /// Plain-language notes explaining the score.
    pub notes: Vec<String>,
}

/// Classify an exit from measured signals. Pure; performs no I/O.
#[must_use]
pub fn classify(signals: &ExitSignals) -> ExitQuality {
    let mut score: i32 = 70;
    let mut notes = Vec::new();

    let kind = if signals.tor {
        score = 15;
        notes.push("Listed as a Tor exit — many sites refuse these outright.".to_owned());
        ExitKind::Tor
    } else if signals.vpn {
        score -= 30;
        notes.push("Reputation data calls this a commercial VPN exit.".to_owned());
        ExitKind::Vpn
    } else if signals.hosting {
        score -= 25;
        notes.push("Hosting/datacenter range — cloud IPs are often flagged.".to_owned());
        ExitKind::Datacenter
    } else if signals.proxy {
        score -= 20;
        notes.push(
            "Reputation data flags this address as relay/proxy infrastructure — common for a \
             VPN exit, and some sites use it to add friction."
                .to_owned(),
        );
        ExitKind::Datacenter
    } else {
        ExitKind::Unknown
    };

    let mut registry_mismatch = false;
    if let (Some(registered), Some(geo)) = (&signals.registered_country, &signals.geo_country) {
        if !registered.is_empty() && !geo.is_empty() && !registered.eq_ignore_ascii_case(geo) {
            registry_mismatch = true;
            score -= 15;
            notes.push(format!(
                "Registry says {registered} but geolocation says {geo} — a mismatch many IP-leak tests report."
            ));
        }
    }

    if let Some(owner) = signals.owner.as_deref().filter(|o| !o.is_empty()) {
        let lowered = owner.to_ascii_lowercase();
        if lowered.contains("vpn")
            || lowered.contains("proxy")
            || lowered.contains("hosting")
            || lowered.contains("cloud")
            || lowered.contains("datacenter")
            || lowered.contains("server")
        {
            score -= 10;
            notes.push(format!("Network owner reads as infrastructure: {owner}."));
        }
    }
    if notes.is_empty() {
        notes.push("No reputation flags were observed for this exit.".to_owned());
    }
    notes.push("This is a risk estimate from measured signals, not a guarantee.".to_owned());

    ExitQuality {
        kind,
        score: score.clamp(0, 100) as u8,
        registry_mismatch,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_residential_scores_high() {
        let quality = classify(&ExitSignals {
            geo_country: Some("DE".to_owned()),
            registered_country: Some("DE".to_owned()),
            owner: Some("Deutsche Telekom".to_owned()),
            ..Default::default()
        });
        assert!(quality.score >= 60);
        assert!(!quality.registry_mismatch);
    }

    #[test]
    fn commercial_vpn_is_penalised() {
        let quality = classify(&ExitSignals {
            vpn: true,
            proxy: true,
            owner: Some("Mozilla Firefox VPN".to_owned()),
            ..Default::default()
        });
        assert_eq!(quality.kind, ExitKind::Vpn);
        assert!(quality.score < 60);
    }

    #[test]
    fn registry_mismatch_lowers_the_score_and_is_reported() {
        let quality = classify(&ExitSignals {
            registered_country: Some("US".to_owned()),
            geo_country: Some("DE".to_owned()),
            ..Default::default()
        });
        assert!(quality.registry_mismatch);
        assert!(quality.notes.iter().any(|n| n.contains("mismatch")));
    }

    #[test]
    fn tor_is_the_lowest() {
        let quality = classify(&ExitSignals {
            tor: true,
            ..Default::default()
        });
        assert_eq!(quality.kind, ExitKind::Tor);
        assert!(quality.score <= 20);
    }

    #[test]
    fn score_is_always_in_range() {
        let worst = classify(&ExitSignals {
            tor: true,
            vpn: true,
            hosting: true,
            proxy: true,
            registered_country: Some("US".to_owned()),
            geo_country: Some("DE".to_owned()),
            owner: Some("cloud hosting vpn proxy server".to_owned()),
        });
        assert!(worst.score <= 100);
    }
}
