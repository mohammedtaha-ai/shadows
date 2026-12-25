//! The refusals speech returns.
use core_db::StorageError;

#[derive(Debug, thiserror::Error)]
pub enum SpeechError {
    #[error("{0}")]
    Invalid(String),
    #[error("No speech provider is set up. Add one in Settings, under Voice.")]
    NotConfigured,
    #[error("Talking live needs a Gemini key. Add one in Settings, under Voice.")]
    LiveNotConfigured,
    /// What the provider or the network did, in words safe to show.
    #[error("{0}")]
    Provider(String),
    #[error(transparent)]
    Secrets(#[from] core_secrets::SecretsError),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

impl From<sqlx::Error> for SpeechError {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(error.into())
    }
}
