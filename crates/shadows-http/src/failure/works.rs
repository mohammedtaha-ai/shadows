//! One job: how a work's refusal becomes a status code.
//!
//! What the state of the work, the repository or the disk does not allow is 409 with the
//! service's own opaque code, the reason to show, and the works and files it names. A request
//! that cannot be meant, names nothing or repeats another command's id is an `ErrorBody`.

use axum::Json;
use axum::http::StatusCode;

use shadows_core::workspaces::{WorkspaceId, WorkspacesError};
use shadows_core::{ErrorCode, RunsError};

use super::{Failure, RunFailure};

/// A command on a work that was refused, with nothing changed.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct WorkRefusal {
    /// The service's opaque id, such as `stood_on`, `not_kept` or `prepare_again`.
    pub code: String,
    /// The text to show.
    pub reason: String,
    /// The works it names: what stands on this one, or what has no result yet.
    pub works: Vec<WorkspaceId>,
    /// The files it names, by path from the top of the repository.
    pub files: Vec<String>,
}

/// What a work's route answers when it does not answer its value.
pub enum WorkFailure {
    Refused(WorkRefusal),
    Other(Failure),
}

impl From<WorkspacesError> for WorkFailure {
    fn from(error: WorkspacesError) -> Self {
        match error {
            WorkspacesError::Storage(error) => Self::Other(error.into()),
            WorkspacesError::Invalid(message) => {
                Self::Other(Failure::refused(ErrorCode::InvalidCommand, message))
            }
            other => Self::Refused(WorkRefusal {
                code: other.code().to_string(),
                reason: other.to_string(),
                works: other.works().to_vec(),
                files: other.files().to_vec(),
            }),
        }
    }
}

/// A run's own refusal names no work and no file.
impl From<RunsError> for WorkFailure {
    fn from(error: RunsError) -> Self {
        if let RunsError::Workspace(error) = error {
            return error.into();
        }
        match error.into() {
            RunFailure::Other(failure) => Self::Other(failure),
            RunFailure::Refused(refusal) => Self::Refused(WorkRefusal {
                code: refusal.code,
                reason: refusal.reason,
                works: Vec::new(),
                files: Vec::new(),
            }),
        }
    }
}

impl axum::response::IntoResponse for WorkFailure {
    fn into_response(self) -> axum::response::Response {
        match self {
            Self::Refused(refusal) => (StatusCode::CONFLICT, Json(refusal)).into_response(),
            Self::Other(failure) => failure.into_response(),
        }
    }
}
