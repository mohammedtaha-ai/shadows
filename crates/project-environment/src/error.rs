//! What a caller hears when the environment refuses.
use core_db::StorageError;
use core_secrets::SecretsError;

#[derive(Debug, thiserror::Error)]
pub enum EnvironmentError {
    /// The request broke a rule; the text says which.
    #[error("{0}")]
    Invalid(String),
    #[error("the environment changed; read it again at revision {current}")]
    Stale { current: i64 },
    #[error("this project has no command `{0}`")]
    NoCommand(String),
    /// The program could not be started; the text is about the person's own command.
    #[error("{0}")]
    NotStarted(String),
    #[error("the daemon is stopping")]
    Stopping,
    #[error("this project has no directory")]
    NoDirectory,
    #[error(transparent)]
    Grants(#[from] core_grants::GrantsError),
    #[error(transparent)]
    Secrets(#[from] SecretsError),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

impl From<sqlx::Error> for EnvironmentError {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(error.into())
    }
}
