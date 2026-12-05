//! Audit journal commands.

use aegis_core::{audit::NewAuditEvent, AuditEntry};
use tauri::State;

use crate::{error::AegisError, state::AppState};

/// Read the newest entries (newest first).
#[tauri::command]
pub async fn get_audit_log(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<AuditEntry>, AegisError> {
    let limit = usize::try_from(limit.unwrap_or(60))
        .unwrap_or(60)
        .clamp(1, 500);
    state.recent_audit(limit).await
}

/// Append a validated, hash-chained event.
///
/// The shell exposes this for future feature adapters and explicitly approved UI actions.
/// Input is validated in `aegis-core`; a broken chain refuses the write.
#[tauri::command]
pub async fn append_audit_event(
    state: State<'_, AppState>,
    event: NewAuditEvent,
) -> Result<AuditEntry, AegisError> {
    state.append_audit(event).await
}
