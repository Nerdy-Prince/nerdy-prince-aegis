//! Settings commands. Writes are validated, atomic, and audited.

use aegis_core::{
    audit::{AuditActor, AuditKind, AuditSeverity, NewAuditEvent},
    settings::Settings,
};
use tauri::State;

use crate::{error::AegisError, state::AppState};

/// Read the current settings.
#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<Settings, AegisError> {
    state.settings()
}

/// Validate and persist settings, then audit the change. On audit failure the previous
/// settings are restored so the journal never lies.
#[tauri::command]
pub async fn update_settings(
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, AegisError> {
    let next = settings.validated()?;
    let previous = state.settings()?;
    if next == previous {
        return Ok(next);
    }

    state.persist_settings(&next)?;
    state.set_settings(next.clone())?;

    let audit = state
        .append_audit(NewAuditEvent {
            kind: AuditKind::SettingsUpdated,
            severity: AuditSeverity::Info,
            actor: AuditActor::User,
            message: format!("Exit region set to {}.", next.target_region.to_uppercase()),
            detail: None,
            simulated: false,
        })
        .await;

    if let Err(error) = audit {
        let _ = state.set_settings(previous.clone());
        let _ = state.persist_settings(&previous);
        return Err(error);
    }

    Ok(next)
}
