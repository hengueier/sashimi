use std::sync::PoisonError;

/// Errors raised by the domain layer.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("command failed: {0}")]
    Command(String),

    #[error("sftp error: {0}")]
    Sftp(String),

    #[error("invalid input: {0}")]
    Validation(String),

    #[error("host not found: {0}")]
    NotFound(String),

    #[error("ssh error: {0}")]
    Ssh(String),

    #[error("authentication failed for {user}@{host}")]
    AuthenticationFailed { user: String, host: String },

    #[error("host key mismatch for {host}: expected {expected}, got {actual}")]
    HostKeyMismatch {
        host: String,
        expected: String,
        actual: String,
    },

    #[error("internal lock poisoned")]
    LockPoisoned,
}

impl<T> From<PoisonError<T>> for CoreError {
    fn from(_: PoisonError<T>) -> Self {
        CoreError::LockPoisoned
    }
}

pub type Result<T> = std::result::Result<T, CoreError>;
