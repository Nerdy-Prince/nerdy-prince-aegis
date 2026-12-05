//! Aggregate system status returned to the dashboard.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    audit::AuditSummary, clock::ClockAlignment, features::FeatureCard, regions::RegionProfile,
    settings::PermissionState,
};

/// Shield state. `Unknown` is intentionally representable for the real engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ShieldState {
    /// No protection requested.
    Standby,
    /// Protection requested (demo-only until P6).
    Armed,
    /// Engine changing state.
    Transitioning,
    /// Fail-closed state when the real engine cannot confirm health.
    Unknown,
}

/// Identity of the shield as shown in the status strip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShieldStatus {
    /// Current state.
    pub state: ShieldState,
    /// True when the state reflects a simulation rather than a live tunnel.
    pub simulated: bool,
    /// RFC 3339 timestamp when the state last changed.
    pub since: Option<String>,
}

/// Local vault provisioning state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum VaultState {
    /// No keychain entry or passphrase exists yet.
    NotProvisioned,
    /// A vault exists and is locked.
    Sealed,
    /// A vault exists and is unlocked for this session.
    Unlocked,
}

/// Last action the user can treat as verified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VerifiedMoment {
    /// RFC 3339 timestamp.
    pub at: String,
    /// What was verified, e.g. `boot` or `demo preview`.
    pub label: String,
}

/// Host facts shown in the app (OS, memory, cores).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HostInfo {
    /// Operating system (`linux`, `macos`, `windows`).
    pub os: String,
    /// CPU architecture.
    pub arch: String,
    /// Total physical memory in megabytes (`0` when unknown).
    pub total_memory_mb: u32,
    /// Logical CPU cores.
    pub cpu_cores: u32,
}

/// Complete dashboard snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemStatus {
    /// App version from the workspace.
    pub app_version: String,
    /// `dev` or `release`.
    pub channel: String,
    /// True for the placeholder build.
    pub demo_build: bool,
    /// True while the build has no network capability.
    pub local_only: bool,
    /// Vault provisioning state.
    pub vault: VaultState,
    /// Audit journal summary.
    pub audit: AuditSummary,
    /// Shield status.
    pub shield: ShieldStatus,
    /// Selected exit region.
    pub target: RegionProfile,
    /// Offset comparison with the target region.
    pub clock: ClockAlignment,
    /// Most recent verified action.
    pub last_verified: Option<VerifiedMoment>,
    /// Process uptime in whole seconds.
    pub uptime_seconds: u32,
    /// Locked/available permission rows.
    pub permissions: Vec<PermissionState>,
    /// Feature cards for the deck.
    pub features: Vec<FeatureCard>,
    /// Host facts.
    pub host: HostInfo,
}
