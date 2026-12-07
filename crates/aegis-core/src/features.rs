//! The feature registry rendered on the dashboard.
//!
//! Cards are data, not markup: replacing `Scaffolded` with `Ready` in a future adapter is
//! enough for the dashboard to change its state, provided the UI keeps honoring the
//! enum values.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Readiness of a feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FeatureState {
    /// Contract and screen placeholder exist; no real engine.
    Scaffolded,
    /// Implemented and safe to enable.
    Ready,
    /// Implemented but temporarily unavailable (platform, permissions).
    Unavailable,
    /// Demo-only preview.
    Preview,
}

/// Blast radius of a feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FeatureScope {
    /// Whole machine.
    System,
    /// One application.
    Application,
    /// Clock, timezone, locale.
    Identity,
    /// The exit path / its classification.
    Network,
}

/// One card in the feature deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FeatureCard {
    /// Stable identifier.
    pub id: String,
    /// Display index, e.g. `01`.
    pub index: String,
    /// Title.
    pub title: String,
    /// One-sentence outcome.
    pub summary: String,
    /// Readiness.
    pub state: FeatureState,
    /// Blast radius.
    pub scope: FeatureScope,
    /// Supported targets.
    pub platforms: Vec<String>,
    /// Planned command entry point.
    pub command: String,
    /// Domain adapter contract name.
    pub contract: String,
}

/// Build the current registry. Order is intentional.
#[must_use]
pub fn registry() -> Vec<FeatureCard> {
    vec![
        FeatureCard {
            id: "split-tunnel".to_owned(),
            index: "01".to_owned(),
            title: "Split Tunnel".to_owned(),
            summary:
                "Keep chosen countries, domains or ranges off the tunnel; preview the decision."
                    .to_owned(),
            state: FeatureState::Ready,
            scope: FeatureScope::System,
            platforms: vec!["Linux".to_owned(), "Windows".to_owned(), "macOS".to_owned()],
            command: "policy_decide".to_owned(),
            contract: "policy::BypassPolicy::decide".to_owned(),
        },
        FeatureCard {
            id: "smart-mode".to_owned(),
            index: "02".to_owned(),
            title: "Smart Mode".to_owned(),
            summary: "Detect a VPN/proxy that is already running and reason about its gaps."
                .to_owned(),
            state: FeatureState::Ready,
            scope: FeatureScope::Network,
            platforms: vec!["Linux".to_owned()],
            command: "env_detect".to_owned(),
            contract: "env::detect".to_owned(),
        },
        FeatureCard {
            id: "exit-quality".to_owned(),
            index: "03".to_owned(),
            title: "Exit Quality".to_owned(),
            summary: "Score the real exit from reputation, registry country and owner.".to_owned(),
            state: FeatureState::Ready,
            scope: FeatureScope::Network,
            platforms: vec!["Linux".to_owned(), "Windows".to_owned(), "macOS".to_owned()],
            command: "leak_scan".to_owned(),
            contract: "exitq::classify".to_owned(),
        },
        FeatureCard {
            id: "identity-sync".to_owned(),
            index: "04".to_owned(),
            title: "Clock & Identity".to_owned(),
            summary: "Align timezone, locale, and measured clock drift with the exit region."
                .to_owned(),
            state: FeatureState::Preview,
            scope: FeatureScope::Identity,
            platforms: vec!["Windows".to_owned(), "Linux".to_owned(), "macOS".to_owned()],
            command: "identity_apply".to_owned(),
            contract: "ShieldFeature::enable(Scope::Identity)".to_owned(),
        },
        FeatureCard {
            id: "app-tunnel".to_owned(),
            index: "05".to_owned(),
            title: "Application Tunnel".to_owned(),
            summary:
                "Launch an app and its whole process family through your proxy, then verify it."
                    .to_owned(),
            state: FeatureState::Preview,
            scope: FeatureScope::Application,
            platforms: vec!["Windows".to_owned(), "Linux".to_owned(), "macOS".to_owned()],
            command: "app_scope_apply".to_owned(),
            contract: "ShieldFeature::enable(Scope::Application)".to_owned(),
        },
        FeatureCard {
            id: "system-tunnel".to_owned(),
            index: "06".to_owned(),
            title: "System Tunnel & Kill Switch".to_owned(),
            summary:
                "Route the whole machine through one exit, with a kill switch that fails closed."
                    .to_owned(),
            state: FeatureState::Scaffolded,
            scope: FeatureScope::System,
            platforms: vec!["Windows".to_owned(), "Linux".to_owned(), "macOS".to_owned()],
            command: "tunnel_connect".to_owned(),
            contract: "ShieldFeature::enable(Scope::System)".to_owned(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_ids_are_unique_and_complete() {
        let cards = registry();
        assert!(cards.len() >= 6);
        // The shipped engine pieces report Ready; the kernel-level kill switch is planned.
        for id in ["split-tunnel", "smart-mode", "exit-quality"] {
            let card = cards.iter().find(|card| card.id == id).unwrap();
            assert_eq!(card.state, FeatureState::Ready, "{id} should be Ready");
        }
        let kill = cards
            .iter()
            .find(|card| card.id == "system-tunnel")
            .unwrap();
        assert_eq!(kill.state, FeatureState::Scaffolded);
        let mut ids: Vec<_> = cards.iter().map(|card| card.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), cards.len());
    }
}
