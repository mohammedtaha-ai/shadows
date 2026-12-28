//! Refusals owned by project standards.
#[derive(Debug, thiserror::Error)]
pub enum StandardsError {
    #[error("{0}")]
    InvalidAdditions(String),
    /// A structure, a file or a choice that cannot be taken, and what to change.
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Grants(#[from] core_grants::GrantsError),
    #[error("{0}")]
    InvalidException(String),
    #[error(transparent)]
    Storage(#[from] core_db::StorageError),
}

impl From<sqlx::Error> for StandardsError {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(error.into())
    }
}

impl From<serde_json::Error> for StandardsError {
    fn from(error: serde_json::Error) -> Self {
        Self::Storage(error.into())
    }
}
