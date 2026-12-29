//! Refusals owned by usage reporting.
use core_db::StorageError;

#[derive(Debug, thiserror::Error)]
pub enum UsageError {
    #[error("invalid profile: invalid usage period")]
    InvalidPeriod,
    #[error("invalid profile: unknown time zone")]
    UnknownTimeZone,
    #[error(transparent)]
    Storage(#[from] StorageError),
}
