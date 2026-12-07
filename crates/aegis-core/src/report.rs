//! Leak-check report types and the explicitly simulated demo preview.

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::env::Detected;
use crate::exitq::ExitQuality;
use crate::posture::Posture;
use crate::regions::{format_offset, RegionProfile};

/// State of a single verification check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CheckState {
    /// A real probe confirmed the expected outcome.
    Verified,
    /// Not checked yet, or the check failed to run.
    Unverified,
    /// A probe found something that needs the user's attention (e.g. an IP leak).
    Attention,
    /// Cannot be enforced or measured on this platform/scope.
    Unsupported,
    /// Preview data generated without touching the network.
    Simulated,
}

/// Overall report verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Verdict {
    /// No live verification has been performed.
    Incomplete,
    /// Demo-only preview, clearly not proof of safety.
    SimulatedPreview,
    /// Every required check passed.
    Verified,
    /// At least one check failed and needs action.
    Attention,
}

/// One row in the proof matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LeakCheck {
    /// Stable identifier.
    pub id: String,
    /// Human label.
    pub label: String,
    /// Current observed or preview value.
    pub value: String,
    /// Verification state.
    pub state: CheckState,
    /// Explanation, including limitations.
    pub detail: String,
}

/// A dedicated home-country exposure: the user's own country was still visible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HomeCountryFinding {
    /// ISO 3166-1 alpha-2 code, uppercase.
    pub code: String,
    /// Country name.
    pub name: String,
    /// Flag emoji.
    pub flag: String,
    /// The signals that exposed it (for example "direct IP", "exit IP", "IPv6").
    pub seen_in: Vec<String>,
}

/// A timestamped set of checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LeakReport {
    /// RFC 3339 UTC timestamp.
    pub generated_at: String,
    /// True when no live probe was performed.
    pub simulated: bool,
    /// Aggregate verdict.
    pub verdict: Verdict,
    /// Check rows.
    pub checks: Vec<LeakCheck>,
    /// Present only when a probe or signal still exposed the user's home country.
    pub home_country: Option<HomeCountryFinding>,
    /// Classified network posture from the same scan. `None` for a simulated preview.
    pub posture: Option<Posture>,
    /// Classified quality of the tunnel exit, when an exit was measured.
    pub exit_quality: Option<ExitQuality>,
    /// Any pre-existing VPN/proxy detected on the host around scan time.
    pub detected: Option<Detected>,
}

/// Build the demo preview. No sockets are opened, no system settings change.
#[must_use]
pub fn simulated_preview(region: &RegionProfile, armed: bool) -> LeakReport {
    let checks = vec![
        LeakCheck {
            id: "egress".to_owned(),
            label: "Egress route".to_owned(),
            value: if armed {
                "No route (simulated)".to_owned()
            } else {
                "Not routed".to_owned()
            },
            state: CheckState::Unverified,
            detail: "No tunnel engine is installed in this build.".to_owned(),
        },
        LeakCheck {
            id: "dns".to_owned(),
            label: "DNS resolver".to_owned(),
            value: "System default".to_owned(),
            state: CheckState::Unverified,
            detail: "DNS takeover and leak probes arrive with Feature 1.".to_owned(),
        },
        LeakCheck {
            id: "ipv6".to_owned(),
            label: "IPv6 exposure".to_owned(),
            value: "Unknown".to_owned(),
            state: CheckState::Unsupported,
            detail: "Requires tunnel-level probes that do not exist yet.".to_owned(),
        },
        LeakCheck {
            id: "timezone".to_owned(),
            label: "Timezone target".to_owned(),
            value: format!(
                "{} · {}",
                region.timezone,
                format_offset(region.utc_offset_minutes)
            ),
            state: CheckState::Simulated,
            detail: "Preview only — this build never changes system settings.".to_owned(),
        },
        LeakCheck {
            id: "clock".to_owned(),
            label: "Clock drift".to_owned(),
            value: "Not measured".to_owned(),
            state: CheckState::Unsupported,
            detail: "An NTP probe is required; it ships with Feature 2.".to_owned(),
        },
    ];

    LeakReport {
        generated_at: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
        simulated: true,
        verdict: if armed {
            Verdict::SimulatedPreview
        } else {
            Verdict::Incomplete
        },
        checks,
        home_country: None,
        posture: None,
        exit_quality: None,
        detected: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_is_always_labeled_simulated() {
        let region = crate::regions::find(crate::regions::DEFAULT_REGION).expect("region");
        let report = simulated_preview(&region, true);
        assert!(report.simulated);
        assert_eq!(report.verdict, Verdict::SimulatedPreview);
        assert!(report
            .checks
            .iter()
            .all(|check| check.state != CheckState::Verified));
    }
}
