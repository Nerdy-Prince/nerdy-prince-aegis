//! Typed IPC errors for the Tauri command boundary.

use aegis_core::{CoreError, IpcErrorBody};
use serde::Serialize;
use thiserror::Error;

/// Everything a command can fail with. Serialized to the WebView using calm copy.
#[derive(Debug, Error)]
pub enum AegisError {
    /// A domain-level failure.
    #[error(transparent)]
    Core(#[from] CoreError),
    /// A blocking task panicked or was cancelled.
    #[error("background task failed: {0}")]
    Join(String),
    /// A shared state lock was poisoned.
    #[error("state lock unavailable")]
    Lock,
    /// Settings could not be persisted.
    #[error("settings persistence failed: {0}")]
    Storage(String),
    /// Unexpected internal condition.
    #[error("internal error: {0}")]
    Internal(String),
}

impl AegisError {
    /// Build an internal error; details are logged, not shown verbatim.
    pub fn internal(context: impl Into<String>) -> Self {
        Self::Internal(context.into())
    }

    fn body(&self) -> IpcErrorBody {
        match self {
            Self::Core(error) => error.to_ipc_body(),
            Self::Join(_) => body(
                "AEGIS_TASK_010",
                "internal",
                "That operation did not complete.",
                "Try again. If it persists, restart Aegis.",
                true,
            ),
            Self::Lock => body(
                "AEGIS_STATE_011",
                "busy",
                "Aegis is busy with another action.",
                "Wait a moment, then retry.",
                true,
            ),
            Self::Storage(_) => body(
                "AEGIS_STORE_003",
                "storage",
                "Settings could not be saved.",
                "Check free disk space and file permissions, then retry.",
                true,
            ),
            Self::Internal(_) => body(
                "AEGIS_INTERNAL_012",
                "internal",
                "Aegis hit an unexpected condition.",
                "Restart the app. The audit journal was not modified.",
                false,
            ),
        }
    }
}

fn body(code: &str, kind: &str, message: &str, remediation: &str, retryable: bool) -> IpcErrorBody {
    IpcErrorBody {
        code: code.to_owned(),
        kind: kind.to_owned(),
        message: message.to_owned(),
        remediation: remediation.to_owned(),
        retryable,
    }
}

impl Serialize for AegisError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.body().serialize(serializer)
    }
}

impl From<std::io::Error> for AegisError {
    fn from(error: std::io::Error) -> Self {
        Self::Storage(error.to_string())
    }
}
