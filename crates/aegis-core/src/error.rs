//! Domain errors with calm, actionable IPC representations.

use serde::Serialize;
use thiserror::Error;

/// Errors raised by the pure domain layer.
#[derive(Debug, Error)]
pub enum CoreError {
    /// User input failed validation.
    #[error("invalid input: {0}")]
    Validation(String),
    /// The audit journal's hash chain is broken; appends must stop.
    #[error("audit chain failed verification: {0}")]
    ChainBroken(String),
    /// A local persistence operation failed.
    #[error("local storage failure: {0}")]
    Storage(String),
}

impl CoreError {
    /// Build a validation error with a user-facing explanation.
    #[must_use]
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation(message.into())
    }

    /// Build a storage error from an underlying I/O failure.
    pub fn storage(context: &str, error: impl std::fmt::Display) -> Self {
        Self::Storage(format!("{context}: {error}"))
    }

    /// Stable machine-readable code for the frontend.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "AEGIS_INPUT_001",
            Self::ChainBroken(_) => "AEGIS_AUDIT_002",
            Self::Storage(_) => "AEGIS_STORE_003",
        }
    }

    /// Broad category used by the UI to pick an icon and tone.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Validation(_) => "validation",
            Self::ChainBroken(_) => "integrity",
            Self::Storage(_) => "storage",
        }
    }

    /// One calm sentence telling the user what to do next.
    #[must_use]
    pub const fn remediation(&self) -> &'static str {
        match self {
            Self::Validation(_) => "Adjust the highlighted detail and try again.",
            Self::ChainBroken(_) => {
                "Open the Audit screen, export the journal, and avoid sensitive actions until it is reviewed."
            }
            Self::Storage(_) => "Check free disk space and permissions, then try again.",
        }
    }

    /// Whether retrying the same operation could reasonably succeed.
    #[must_use]
    pub const fn retryable(&self) -> bool {
        !matches!(self, Self::ChainBroken(_))
    }

    /// Convert this error into the wire format used by Tauri IPC.
    ///
    /// Internal storage details are not included in the user-facing message; they are
    /// logged by the shell with `tracing` instead.
    #[must_use]
    pub fn to_ipc_body(&self) -> IpcErrorBody {
        let message = match self {
            Self::Validation(message) => message.clone(),
            Self::ChainBroken(_) => "The audit journal failed its integrity check.".to_owned(),
            Self::Storage(_) => "The local audit journal could not be written.".to_owned(),
        };

        IpcErrorBody {
            code: self.code().to_owned(),
            kind: self.kind().to_owned(),
            message,
            remediation: self.remediation().to_owned(),
            retryable: self.retryable(),
        }
    }
}

/// Error body serialized to the WebView. Kept stable for the typed IPC client.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcErrorBody {
    /// Stable machine-readable code.
    pub code: String,
    /// Broad category (`validation`, `integrity`, `storage`).
    pub kind: String,
    /// Calm, specific explanation.
    pub message: String,
    /// Concrete next step for the user.
    pub remediation: String,
    /// Whether a retry is meaningful.
    pub retryable: bool,
}
