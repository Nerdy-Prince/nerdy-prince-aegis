//! User settings and the locked permission envelope.
//!
//! Permissions are derived, not stored: a demo build cannot be tricked into claiming an
//! egress capability it does not have.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    error::CoreError,
    regions::{self, DEFAULT_REGION},
};

/// Persisted, non-sensitive settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Settings {
    /// Selected exit region code.
    pub target_region: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            target_region: DEFAULT_REGION.to_owned(),
        }
    }
}

impl Settings {
    /// Validate that the selected region exists.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Validation`] for an unknown region code.
    pub fn validated(self) -> Result<Self, CoreError> {
        if regions::find(&self.target_region).is_none() {
            return Err(CoreError::validation(format!(
                "Unknown exit region: {}",
                self.target_region
            )));
        }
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

/// The current, build-derived permission envelope.
#[must_use]
pub fn permissions() -> Vec<PermissionState> {
    vec![
        PermissionState {
            id: "local_only".to_owned(),
            label: "Local-only mode".to_owned(),
            description:
                "All state stays on this device until a network feature is explicitly enabled."
                    .to_owned(),
            enabled: true,
            locked: true,
            reason: Some("Hard-locked in this build: no network stack is linked.".to_owned()),
            risk: RiskLevel::Low,
        },
        PermissionState {
            id: "egress".to_owned(),
            label: "Network egress".to_owned(),
            description: "Allow a tunnel adapter to carry traffic off this device.".to_owned(),
            enabled: false,
            locked: true,
            reason: Some(
                "Requires Feature 1 (System Tunnel) and an explicit consent flow.".to_owned(),
            ),
            risk: RiskLevel::Critical,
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
            target_region: "xx".to_owned()
        }
        .validated()
        .is_err());
    }

    #[test]
    fn critical_capabilities_are_locked_off() {
        let envelope = permissions();
        let egress = envelope
            .iter()
            .find(|item| item.id == "egress")
            .expect("egress row");
        assert!(egress.locked);
        assert!(!egress.enabled);
        assert_eq!(egress.risk, RiskLevel::Critical);

        let telemetry = envelope
            .iter()
            .find(|item| item.id == "telemetry")
            .expect("telemetry row");
        assert!(telemetry.locked);
        assert!(!telemetry.enabled);
    }
}
