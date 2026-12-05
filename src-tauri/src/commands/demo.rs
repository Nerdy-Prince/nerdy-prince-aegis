//! Demo-only shield commands. Every mutation is audited and reversible.

use aegis_core::{
    audit::{AuditActor, AuditKind, AuditSeverity, NewAuditEvent},
    report::LeakReport,
    status::{ShieldState, ShieldStatus},
};
use tauri::State;

use crate::{error::AegisError, state::AppState};

/// Arm or disarm the demo shield. The dashboard labels this `SIMULATED` at all times.
#[tauri::command]
pub async fn demo_set_shield(
    state: State<'_, AppState>,
    armed: bool,
) -> Result<ShieldStatus, AegisError> {
    let target = if armed {
        ShieldState::Armed
    } else {
        ShieldState::Standby
    };
    let current = state.shield_status()?;
    if current.state == target {
        return Ok(current);
    }

    // Audit before mutating so a frozen journal cannot leave an unlogged change.
    state
        .append_audit(NewAuditEvent {
            kind: if armed {
                AuditKind::ShieldArmed
            } else {
                AuditKind::ShieldDisarmed
            },
            severity: AuditSeverity::Notice,
            actor: AuditActor::Demo,
            message: if armed {
                "Demo shield armed. No tunnel was established.".to_owned()
            } else {
                "Demo shield returned to standby.".to_owned()
            },
            detail: Some("Visual simulation only — Feature 1 provides the real engine.".to_owned()),
            simulated: true,
        })
        .await?;

    state.set_shield(target)
}

/// Re-run the simulated preview and record that a verification was requested.
#[tauri::command]
pub async fn run_leak_check(state: State<'_, AppState>) -> Result<LeakReport, AegisError> {
    let armed = state.shield_status()?.state == ShieldState::Armed;
    let report = state.leak_report(armed)?;

    state
        .append_audit(NewAuditEvent {
            kind: AuditKind::VerificationRun,
            severity: AuditSeverity::Notice,
            actor: AuditActor::User,
            message: "Verification preview generated (simulated).".to_owned(),
            detail: Some(format!(
                "{} checks · verdict {:?} · no sockets opened",
                report.checks.len(),
                report.verdict
            )),
            simulated: true,
        })
        .await?;

    state.mark_verified("simulated preview")?;
    Ok(report)
}
