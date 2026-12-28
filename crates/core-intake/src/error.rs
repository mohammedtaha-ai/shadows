//! One job: why an intake is not changed.

#[derive(Debug, thiserror::Error)]
pub enum IntakeError {
    /// The project's code must be known, or the person say it need not be, first.
    #[error("{0}")]
    NotYet(String),
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Storage(#[from] core_db::StorageError),
}

impl From<sqlx::Error> for IntakeError {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(error.into())
    }
}

impl From<serde_json::Error> for IntakeError {
    fn from(error: serde_json::Error) -> Self {
        Self::Storage(error.into())
    }
}
