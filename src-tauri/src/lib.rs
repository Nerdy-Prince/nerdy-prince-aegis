//! Nerdy Prince Aegis shell: builder, state bootstrapping, command registry.

#![deny(missing_docs)]

mod commands;
mod error;
mod logging;
mod state;

use tauri::Manager;

/// Start the desktop shell.
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let log_dir = app.path().app_log_dir()?;
            logging::init(&log_dir)
                .map_err(|error| -> Box<dyn std::error::Error> { error.to_string().into() })?;

            let data_dir = app.path().app_data_dir()?;
            let state = state::AppState::bootstrap(data_dir)
                .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) })?;

            tracing::info!(
                target: "aegis",
                version = aegis_core::APP_VERSION,
                "shell ready"
            );
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::get_system_status,
            commands::system::get_feature_cards,
            commands::system::get_permissions,
            commands::system::get_regions,
            commands::audit::get_audit_log,
            commands::audit::append_audit_event,
            commands::demo::demo_set_shield,
            commands::demo::run_leak_check,
            commands::settings::get_settings,
            commands::settings::update_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Nerdy Prince Aegis");
}
