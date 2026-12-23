pub mod audit;
pub mod credentials;
pub mod inventory;
pub mod keys;
pub mod remote;
pub mod runner;
pub mod scheduler;
pub mod sftp;
pub mod snippets;
pub mod ssh;
pub mod ssh_config;
pub mod sudo;
pub mod users;

use serde::Serialize;

use sashimi_core::CoreError;

/// Serializable error returned to the frontend by IPC commands.
#[derive(Debug, Serialize)]
pub struct CommandError {
    pub message: String,
}

impl CommandError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl From<CoreError> for CommandError {
    fn from(err: CoreError) -> Self {
        Self::new(err.to_string())
    }
}

impl From<std::io::Error> for CommandError {
    fn from(err: std::io::Error) -> Self {
        Self::new(err.to_string())
    }
}

impl From<tauri::Error> for CommandError {
    fn from(err: tauri::Error) -> Self {
        Self::new(err.to_string())
    }
}
