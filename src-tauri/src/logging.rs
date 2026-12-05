//! Structured logging: readable stdout plus JSON lines on disk.
//!
//! No secrets are ever logged. DTO design keeps free-form traffic data out of the shell.

use std::path::Path;

use anyhow::Context;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Initialise tracing. Safe to call once during app setup.
pub fn init(log_dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(log_dir).context("create log directory")?;

    let appender = tracing_appender::rolling::daily(log_dir, "aegis.log");
    let (file_writer, guard) = tracing_appender::non_blocking(appender);
    // The guard must outlive the subscriber for the lifetime of the process.
    Box::leak(Box::new(guard));

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("aegis=info,aegis_lib=info,tauri=warn"));

    tracing_subscriber::registry()
        .with(filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_target(false)
                .with_ansi(true),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .json()
                .with_ansi(false)
                .with_writer(file_writer),
        )
        .try_init()
        .context("initialise tracing subscriber")?;

    Ok(())
}
