//! One job: the harness and session-choice routes.
//!
//! `GET /api/harnesses` lists the CLIs a conversation can run on; `POST
//! /api/threads/{id}/session` opens a thread's harness session and answers
//! what it offers, after Shadows' policy and the project's allowed modes;
//! `PUT /api/threads/{id}/session/model` and `.../session/effort` change that
//! session's model or effort. Each ends in `core.harness()`.

use axum::Json;
use axum::extract::{Path, Query, State};

use super::aylul_providers::RemoveCommand;
use super::failure::ErrorBody;
use super::transport::Transport;
use super::{AppState, Failure};
use axum::http::StatusCode;
use shadows_core::ThreadId;
use shadows_core::{HarnessInfo, SessionChoices, SignedInAccount};

#[utoipa::path(
    get, path = "/api/harnesses/{kind}/catalog", tag = "harnesses",
    params(("kind" = String, Path, description = "Executor CLI id")),
    responses(
        (status = 200, body = shadows_core::HarnessCatalog),
        (status = 422, description = "HARNESS_UNAVAILABLE or INVALID_COMMAND", body = ErrorBody),
        (status = 502, description = "HARNESS_START_FAILED", body = ErrorBody),
    )
)]
pub(super) async fn catalog(
    State(s): State<AppState>,
    Path(kind): Path<String>,
) -> Result<Json<shadows_core::HarnessCatalog>, Failure> {
    Ok(Json(s.core.harness().catalog(&kind).await?))
}

/// Asks the CLI now which account it is signed in to, for at most 5 seconds, and says whether
/// a turn has shown that sign-in to work. It starts no turn and spends nothing.
#[utoipa::path(
    get, path = "/api/harnesses/{kind}/account", tag = "harnesses",
    params(("kind" = String, Path, description = "CLI id")),
    responses((status = 200, body = SignedInAccount),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody))
)]
pub(super) async fn account(
    State(s): State<AppState>,
    Path(kind): Path<String>,
) -> Result<Json<SignedInAccount>, Failure> {
    Ok(Json(s.core.harness().signed_in_account(&kind).await?))
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct TaskStopped {
    stopped: bool,
}

/// Requests that the adapter stop one background task.
#[utoipa::path(
    post, path = "/api/threads/{id}/session/tasks/{task_id}/stop", tag = "threads",
    params(("id" = ThreadId, Path), ("task_id" = String, Path)),
    responses((status = 200, body = TaskStopped),
        (status = 404, description = "Task or session not found", body = ErrorBody),
        (status = 502, description = "Harness request failed", body = ErrorBody))
)]
pub(super) async fn stop_task(
    State(s): State<AppState>,
    Path((thread, task)): Path<(ThreadId, String)>,
) -> Result<Json<TaskStopped>, Failure> {
    let stopped = s
        .core
        .harness()
        .stop_task(&thread, &task)
        .await?
        .ok_or_else(|| Failure::from(shadows_core::StorageError::NotFound("background task")))?;
    Ok(Json(TaskStopped { stopped }))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct AnswerPermission {
    command_id: String,
    option_id: String,
}

/// Live AYLUL permission requests, oldest first; empty without AYLUL configuration.
#[utoipa::path(
    get, path = "/api/aylul/permissions", tag = "aylul",
    responses((status = 200, body = Vec<shadows_core::WaitingPermission>))
)]
pub(super) async fn waiting_permissions(
    State(s): State<AppState>,
) -> Json<Vec<shadows_core::WaitingPermission>> {
    Json(s.core.harness().waiting_permissions().await)
}

/// Records the person's offered-option answer before settling the adapter request.
#[utoipa::path(
    post, path = "/api/threads/{id}/session/permissions/{request_id}", tag = "threads",
    params(("id" = ThreadId, Path, description = "The request's thread"),
        ("request_id" = String, Path, description = "The waiting request")),
    request_body = AnswerPermission,
    responses((status = 200, body = shadows_core::PermissionAnswer),
        (status = 404, description = "PERMISSION_NOT_FOUND", body = ErrorBody),
        (status = 409, description = "PERMISSION_SETTLED; COMMAND_CONFLICT", body = ErrorBody),
        (status = 422, description = "PERMISSION_OPTION_NOT_OFFERED", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody))
)]
pub(super) async fn answer_permission(
    State(s): State<AppState>,
    Path((thread, request)): Path<(ThreadId, String)>,
    Json(body): Json<AnswerPermission>,
) -> Result<Json<shadows_core::PermissionAnswer>, Failure> {
    let answer = Transport::detached(async move {
        Ok(s.core
            .harness()
            .answer_permission(body.command_id, &thread, &request, &body.option_id)
            .await?)
    })
    .await?;
    Ok(Json(answer))
}

/// Every permission that will not be asked about again: what the person allowed for good in a
/// project's folder or an AYLUL agent's, and what an open session keeps until it closes.
#[utoipa::path(
    get, path = "/api/harnesses/permissions", tag = "harnesses",
    responses((status = 200, body = shadows_core::StandingPermissions),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody))
)]
pub(super) async fn standing_permissions(
    State(s): State<AppState>,
) -> Result<Json<shadows_core::StandingPermissions>, Failure> {
    Ok(Json(s.core.harness().standing_permissions().await?))
}

/// Takes one back, for the person: Claude Code asks about it again.
#[utoipa::path(
    delete, path = "/api/harnesses/permissions/{id}", tag = "harnesses",
    params(("id" = String, Path, description = "The permission's id"), RemoveCommand),
    responses((status = 204),
        (status = 404, description = "PERMISSION_NOT_FOUND", body = ErrorBody),
        (status = 409, description = "COMMAND_CONFLICT", body = ErrorBody),
        (status = 422, description = "SETTING_NOT_OFFERED: its file cannot be changed here",
            body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody))
)]
pub(super) async fn withdraw_permission(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<RemoveCommand>,
) -> Result<StatusCode, Failure> {
    Transport::detached(async move {
        Ok((s.core.harness())
            .withdraw_permission(q.command_id, &id)
            .await?)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct ChangeMode {
    command_id: String,
    mode: String,
}

/// Remembers the conversation's mode. A running turn keeps its current mode.
#[utoipa::path(
    put,
    path = "/api/threads/{id}/session/mode",
    tag = "threads",
    params(("id" = ThreadId, Path, description = "The thread")),
    request_body = ChangeMode,
    responses(
        (status = 200, body = SessionChoices),
        (status = 403, description = "MODE_NOT_ALLOWED", body = ErrorBody),
        (status = 404, description = "INVALID_COMMAND", body = ErrorBody),
        (status = 409, description = "COMMAND_CONFLICT; PATH_NOT_FOUND", body = ErrorBody),
        (status = 422, description = "SETTING_NOT_OFFERED; HARNESS_UNAVAILABLE",
            body = ErrorBody),
        (status = 502, description = "HARNESS_START_FAILED", body = ErrorBody),
    )
)]
pub(super) async fn change_mode(
    State(s): State<AppState>,
    Path(thread): Path<ThreadId>,
    Json(body): Json<ChangeMode>,
) -> Result<Json<SessionChoices>, Failure> {
    let choices = Transport::detached(async move {
        Ok(s.core
            .harness()
            .change_mode(body.command_id, &thread, &body.mode)
            .await?)
    })
    .await?;
    Ok(Json(choices))
}

/// Every harness Shadows knows, runnable or not, with the model and effort
/// last used on it and the account limits it last reported.
#[utoipa::path(
    get,
    path = "/api/harnesses",
    tag = "harnesses",
    responses(
        (status = 200, body = Vec<HarnessInfo>),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn list_harnesses(
    State(s): State<AppState>,
) -> Result<Json<Vec<HarnessInfo>>, Failure> {
    Ok(Json(s.core.harness().list().await?))
}

/// Opens the thread's harness session and answers what it
/// offers. Idempotent: an open session answers what it holds. A client calls
/// it when it shows the conversation, so the menus are ready before the
/// first message. It carries no `command_id` and records no command, entry
/// or operation. An opening that starts an adapter issues the thread's MCP
/// grant: an `mcp_grant` row and a durable `McpGrantIssued`
/// event, after revoking with `McpGrantRevoked` the grant of any closed
/// adapter it replaces; an opening that fails revokes the grant it issued.
/// A session already open writes nothing.
#[utoipa::path(
    post,
    path = "/api/threads/{id}/session",
    tag = "threads",
    params(("id" = ThreadId, Path, description = "The thread")),
    responses(
        (status = 200, body = SessionChoices),
        (status = 404, description = "INVALID_COMMAND: no such thread", body = ErrorBody),
        (
            status = 409,
            description = "PATH_NOT_FOUND: the project's directory is gone or was never set",
            body = ErrorBody,
        ),
        (
            status = 422,
            description = "HARNESS_UNAVAILABLE: the thread's harness is listed but not runnable",
            body = ErrorBody,
        ),
        (
            status = 502,
            description = "HARNESS_START_FAILED: the adapter did not start",
            body = ErrorBody,
        ),
    )
)]
pub(super) async fn open_session(
    State(s): State<AppState>,
    Path(thread): Path<ThreadId>,
) -> Result<Json<SessionChoices>, Failure> {
    Ok(Json(s.core.harness().open_session(&thread).await?))
}

/// The model a person picked.
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct ChangeModel {
    /// One of the session's `models`.
    model: String,
}

/// Sets the thread's session to `model` as soon as a person picks it, opening the session first if
/// it is not open, and answers its
/// choices exactly as `POST .../session` does — the efforts are now the new
/// model's. The change itself writes nothing durable and no `command_id` is
/// carried: setting the same model twice is the same state, and a turn
/// records its model in its own invocation. An opening it causes writes what
/// `POST .../session` writes (the thread's MCP grant and its events). The
/// remembered settings do not move; when the session moves to the
/// model, it is set to that model's remembered effort if still offered.
/// A running turn's session is not changed (`THREAD_BUSY`).
#[utoipa::path(
    put,
    path = "/api/threads/{id}/session/model",
    tag = "threads",
    params(("id" = ThreadId, Path, description = "The thread")),
    request_body = ChangeModel,
    responses(
        (status = 200, body = SessionChoices),
        (status = 404, description = "INVALID_COMMAND: no such thread", body = ErrorBody),
        (
            status = 409,
            description = "THREAD_BUSY: a turn is running; PATH_NOT_FOUND: the project's \
                           directory is gone or was never set",
            body = ErrorBody,
        ),
        (
            status = 422,
            description = "SETTING_NOT_OFFERED: a model the session does not offer, or \
                           one the harness refused (its words in the message); \
                           HARNESS_UNAVAILABLE",
            body = ErrorBody,
        ),
        (
            status = 502,
            description = "HARNESS_START_FAILED: the adapter did not start, or its session closed",
            body = ErrorBody,
        ),
    )
)]
pub(super) async fn change_model(
    State(s): State<AppState>,
    Path(thread): Path<ThreadId>,
    Json(body): Json<ChangeModel>,
) -> Result<Json<SessionChoices>, Failure> {
    let choices = Transport::detached(async move {
        Ok(s.core.harness().change_model(&thread, &body.model).await?)
    })
    .await?;
    Ok(Json(choices))
}

/// The effort a person picked.
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct ChangeEffort {
    /// One of the session's `efforts`, for the model it holds.
    effort: String,
}

/// Sets the thread's session to `effort` as soon as a person picks it, as `PUT .../session/model`
/// sets a model: it opens the session
/// first if it is not open, answers its choices exactly as `POST
/// .../session` does, writes nothing durable and carries no `command_id`.
/// The remembered settings do not move.
/// A running turn's session is not changed (`THREAD_BUSY`).
#[utoipa::path(
    put,
    path = "/api/threads/{id}/session/effort",
    tag = "threads",
    params(("id" = ThreadId, Path, description = "The thread")),
    request_body = ChangeEffort,
    responses(
        (status = 200, body = SessionChoices),
        (status = 404, description = "INVALID_COMMAND: no such thread", body = ErrorBody),
        (
            status = 409,
            description = "THREAD_BUSY: a turn is running; PATH_NOT_FOUND: the project's \
                           directory is gone or was never set",
            body = ErrorBody,
        ),
        (
            status = 422,
            description = "SETTING_NOT_OFFERED: an effort the session's model does not offer, or \
                           one the harness refused (its words in the message); \
                           HARNESS_UNAVAILABLE",
            body = ErrorBody,
        ),
        (
            status = 502,
            description = "HARNESS_START_FAILED: the adapter did not start, or its session closed",
            body = ErrorBody,
        ),
    )
)]
pub(super) async fn change_effort(
    State(s): State<AppState>,
    Path(thread): Path<ThreadId>,
    Json(body): Json<ChangeEffort>,
) -> Result<Json<SessionChoices>, Failure> {
    let choices = Transport::detached(async move {
        Ok(s.core
            .harness()
            .change_effort(&thread, &body.effort)
            .await?)
    })
    .await?;
    Ok(Json(choices))
}

#[utoipa::path(delete, path="/api/aylul/agents/{slug}", tag="aylul",
    params(("slug"=String,Path),RemoveCommand),
    responses((status=204),(status=404,body=ErrorBody),(status=409,body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn delete_agent(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    axum::extract::Query(q): axum::extract::Query<super::aylul_providers::RemoveCommand>,
) -> Result<StatusCode, Failure> {
    s.core.harness().delete_agent(q.command_id, &slug).await?;
    Ok(StatusCode::NO_CONTENT)
}
