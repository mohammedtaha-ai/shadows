//! One job: the routes that read one tool call's input and output from its CLI transcript.

use axum::Json;
use axum::extract::{Path, State};

use super::failure::{ErrorBody, RunFailure};
use super::{AppState, Failure};
use shadows_core::{AttemptId, ThreadId};

/// What the tool call ran and what it returned. `available` is false when the
/// CLI's transcript, its session or the call cannot be found; the other fields
/// are then null and false. A field longer than 256 KiB is cut and flagged.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct ToolCallRead {
    available: bool,
    #[schema(required)]
    input: Option<String>,
    #[schema(required)]
    output: Option<String>,
    input_truncated: bool,
    output_truncated: bool,
}

impl From<Option<shadows_core::ToolCallDetail>> for ToolCallRead {
    fn from(detail: Option<shadows_core::ToolCallDetail>) -> Self {
        match detail {
            Some(detail) => Self {
                available: true,
                input: detail.input,
                output: detail.output,
                input_truncated: detail.input_truncated,
                output_truncated: detail.output_truncated,
            },
            None => Self {
                available: false,
                input: None,
                output: None,
                input_truncated: false,
                output_truncated: false,
            },
        }
    }
}

/// A planning thread's tool call, read from its session's transcript.
#[utoipa::path(
    get,
    path = "/api/threads/{id}/tools/{call}",
    tag = "threads",
    params(
        ("id" = ThreadId, Path, description = "The thread"),
        ("call" = String, Path, description = "The tool call card's id"),
    ),
    responses(
        (status = 200, body = ToolCallRead),
        (status = 404, description = "no such thread", body = ErrorBody),
    )
)]
pub(super) async fn thread_tool_call(
    State(s): State<AppState>,
    Path((thread, call)): Path<(ThreadId, String)>,
) -> Result<Json<ToolCallRead>, Failure> {
    Ok(Json(
        s.core.harness().tool_call(&thread, &call).await?.into(),
    ))
}

/// An attempt's tool call, read from its executor's transcript.
#[utoipa::path(
    get,
    path = "/api/attempts/{id}/tools/{call}",
    tag = "runs",
    params(
        ("id" = AttemptId, Path, description = "The attempt"),
        ("call" = String, Path, description = "The tool call card's id"),
    ),
    responses(
        (status = 200, body = ToolCallRead),
        (status = 404, description = "no such attempt", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn attempt_tool_call(
    State(s): State<AppState>,
    Path((attempt, call)): Path<(AttemptId, String)>,
) -> Result<Json<ToolCallRead>, RunFailure> {
    Ok(Json(s.core.runs().tool_call(&attempt, &call).await?.into()))
}
