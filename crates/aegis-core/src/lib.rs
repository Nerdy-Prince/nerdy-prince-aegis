//! Pure, UI-agnostic domain logic for **Nerdy Prince Aegis**.
//!
//! This crate deliberately has no Tauri, filesystem-policy, or platform-specific
//! dependencies beyond `std`. That keeps the security-relevant logic unit-testable and
//! lets the shell stay a thin validation adapter.
//!
//! Modules:
//! - [`audit`] — append-only, hash-chained audit journal.
//! - [`clock`] — DST-aware timezone offset alignment.
//! - [`contain`] — pure, reviewable nftables rulesets for fail-closed leak containment.
//! - [`countries`] — selectable home countries for exposure alarms.
//! - [`env`] — detect an existing VPN/proxy and reason about its gaps ("smart mode").
//! - [`error`] — domain error values with user-facing remediation.
//! - [`exitq`] — classify exit-node quality from measured reputation signals.
//! - [`features`] — the scaffolded feature registry shown on the dashboard.
//! - [`policy`] — split-tunnel decision: tunnel vs direct per destination.
//! - [`posture`] — classify the live network posture (tunnelled / leaking) from signals.
//! - [`regions`] — supported exit-region profiles.
//! - [`report`] — leak-check report types and the honest demo preview.
//! - [`settings`] — settings and the locked permission envelope.
//! - [`status`] — the aggregate system status DTO.
//! - [`tunnel`] — a pure, reviewable planner for the TUN + kill-switch a helper would run.

#![deny(missing_docs)]

pub mod audit;
pub mod clock;
pub mod contain;
pub mod countries;
pub mod env;
pub mod error;
pub mod exitq;
pub mod features;
pub mod policy;
pub mod posture;
pub mod proxy;
pub mod regions;
pub mod report;
pub mod settings;
pub mod status;
pub mod tunnel;

pub use audit::{
    AuditActor, AuditEntry, AuditKind, AuditSeverity, AuditStore, AuditSummary, NewAuditEvent,
};
pub use clock::ClockAlignment;
pub use contain::{Containment, ContainmentMode};
pub use countries::CountryProfile;
pub use env::{Detected, EnvSignals, EnvironmentMode, ProbeHit, Provider, ProxyKindLite, VpnKind};
pub use error::{CoreError, IpcErrorBody};
pub use exitq::{ExitKind, ExitQuality, ExitSignals};
pub use features::{FeatureCard, FeatureScope, FeatureState};
pub use policy::{BypassPolicy, Route, RouteDecision};
pub use posture::{Posture, PostureAction, PostureSignals, TunnelState};
pub use proxy::{ProxyKind, ProxyProfile};
pub use regions::{RegionProfile, DEFAULT_REGION};
pub use report::{CheckState, HomeCountryFinding, LeakCheck, LeakReport, Verdict};
pub use settings::{PermissionState, RiskLevel, Settings};
pub use status::{HostInfo, ShieldState, ShieldStatus, SystemStatus, VaultState, VerifiedMoment};
pub use tunnel::{Command, PinnedEndpoint, TunnelPlan};

/// Display name shown in diagnostics and exported reports.
pub const APP_NAME: &str = "Nerdy Prince Aegis";

/// Version of the domain contract; the shell reports the same workspace version.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Aegis only claims what a real probe showed; this is always `false` in the shipping
/// build and exists only so downstream code can keep a single honest switch.
pub const DEMO_BUILD: bool = false;
