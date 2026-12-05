//! Read-only system commands.

use aegis_core::{
    features::FeatureCard, regions::RegionProfile, settings::PermissionState, SystemStatus,
};
use tauri::State;

use crate::{error::AegisError, state::AppState};

/// Return the full dashboard snapshot.
#[tauri::command]
pub fn get_system_status(state: State<'_, AppState>) -> Result<SystemStatus, AegisError> {
    state.snapshot()
}

/// Return the scaffolded feature registry.
#[tauri::command]
pub fn get_feature_cards(state: State<'_, AppState>) -> Vec<FeatureCard> {
    state.feature_cards()
}

/// Return the locked permission envelope.
#[tauri::command]
pub fn get_permissions(state: State<'_, AppState>) -> Vec<PermissionState> {
    state.permissions()
}

/// Return supported exit regions with current offsets.
#[tauri::command]
pub fn get_regions(state: State<'_, AppState>) -> Vec<RegionProfile> {
    state.region_profiles()
}
