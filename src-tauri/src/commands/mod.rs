pub mod inventory;

use serde::Serialize;

use cluster_buddy_core::CoreError;

/// Serializable error returned to the frontend by IPC commands.
#[derive(Debug, Serialize)]
pub struct CommandError {
    pub message: String,
}

impl From<CoreError> for CommandError {
    fn from(err: CoreError) -> Self {
        Self {
            message: err.to_string(),
        }
    }
}
