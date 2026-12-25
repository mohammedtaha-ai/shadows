//! One job: the person's routes over a work's own folder: what it changed, and its way into
//! their branch and back out of it.
//!
//! Only the person has these: no tool of an agent accepts, rejects, undoes or deletes a work.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;

use super::AppState;
use super::failure::{ErrorBody, WorkFailure, WorkRefusal};
use shadows_core::workspaces::{
    Deleted, PreparedId, Preparing, UndoOutcome, Workspace, WorkspaceChanges, WorkspaceId,
};
use shadows_core::{FileDifference, ProjectId};

/// Every work of the project that had a folder of its own, in the order they were made.
#[utoipa::path(
    get, path = "/api/projects/{id}/works", tag = "works", operation_id = "project_works",
    params(("id" = ProjectId, Path, description = "The project")),
    responses(
        (status = 200, body = Vec<Workspace>),
        (status = 404, description = "no such project", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn list(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<Vec<Workspace>>, WorkFailure> {
    Ok(Json(s.core.workspaces().list(&project).await?))
}

#[utoipa::path(
    get, path = "/api/works/{work}", tag = "works", operation_id = "work",
    params(("work" = WorkspaceId, Path, description = "The work")),
    responses(
        (status = 200, body = Workspace),
        (status = 404, description = "no such work", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn get(
    State(s): State<AppState>,
    Path(work): Path<WorkspaceId>,
) -> Result<Json<Workspace>, WorkFailure> {
    Ok(Json(s.core.workspaces().get(&work).await?))
}

/// What the work changed since it began, who wrote it, and what a delete would lose.
#[utoipa::path(
    get, path = "/api/works/{work}/changes", tag = "works", operation_id = "work_changes",
    params(("work" = WorkspaceId, Path, description = "The work")),
    responses(
        (status = 200, body = WorkspaceChanges),
        (status = 404, description = "no such work", body = ErrorBody),
        (status = 409, description = "Git did not answer", body = WorkRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn changes(
    State(s): State<AppState>,
    Path(work): Path<WorkspaceId>,
) -> Result<Json<WorkspaceChanges>, WorkFailure> {
    Ok(Json(s.core.workspaces().changes(&work).await?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct FileQuery {
    /// As the work's changes name it: from the top of the repository, with '/'.
    path: String,
}

/// How one file of the work differs from the commit it began at.
#[utoipa::path(
    get, path = "/api/works/{work}/difference", tag = "works", operation_id = "work_difference",
    params(("work" = WorkspaceId, Path, description = "The work"), FileQuery),
    responses(
        (status = 200, body = FileDifference),
        (status = 404, description = "no such work", body = ErrorBody),
        (status = 409, description = "Git did not answer", body = WorkRefusal),
        (
            status = 422,
            description = "INVALID_COMMAND: not a file of the project",
            body = ErrorBody,
        ),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn difference(
    State(s): State<AppState>,
    Path(work): Path<WorkspaceId>,
    Query(q): Query<FileQuery>,
) -> Result<Json<FileDifference>, WorkFailure> {
    let difference = s.core.workspaces().difference(&work, &q.path).await?;
    Ok(Json(difference))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct PrepareWorks {
    works: Vec<WorkspaceId>,
}

/// Combines the works' results with the person's branch, aside: nothing of the person's moves.
/// The answer names every work that comes with them, for the person to see before they accept.
#[utoipa::path(
    post, path = "/api/projects/{id}/works/prepare", tag = "works",
    operation_id = "prepare_works",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = PrepareWorks,
    responses(
        (status = 200, body = Preparing),
        (status = 404, description = "no such project or work", body = ErrorBody),
        (status = 409, description = "nothing to combine, or nowhere to", body = WorkRefusal),
        (
            status = 422,
            description = "INVALID_COMMAND: no works named, or another project's",
            body = ErrorBody,
        ),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn prepare(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(body): Json<PrepareWorks>,
) -> Result<Json<Preparing>, WorkFailure> {
    let works = s.core.workspaces();
    Ok(Json(works.prepare(&project, &body.works).await?))
}

/// The person closed the dialog: what was combined for it goes.
#[utoipa::path(
    delete, path = "/api/works/prepared/{prepared}", tag = "works",
    operation_id = "discard_prepared_works",
    params(("prepared" = PreparedId, Path, description = "What `prepare` answered")),
    responses(
        (status = 204, description = "It is gone"),
        (status = 404, description = "no such prepared result", body = ErrorBody),
        (status = 409, description = "its folder could not be removed", body = WorkRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn discard(
    State(s): State<AppState>,
    Path(prepared): Path<PreparedId>,
) -> Result<StatusCode, WorkFailure> {
    s.core.workspaces().discard(&prepared).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct WorkCommand {
    /// The idempotency key.
    command_id: String,
}

/// Takes an applied work out of the person's branch again, with one commit.
#[utoipa::path(
    post, path = "/api/works/{work}/undo", tag = "works", operation_id = "undo_work",
    params(("work" = WorkspaceId, Path, description = "The work")),
    request_body = WorkCommand,
    responses(
        (status = 200, body = UndoOutcome),
        (status = 404, description = "no such work", body = ErrorBody),
        (status = 409, description = "refused, with nothing changed; an `ErrorBody` when it is \
                                      COMMAND_CONFLICT", body = WorkRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn undo(
    State(s): State<AppState>,
    Path(work): Path<WorkspaceId>,
    Json(body): Json<WorkCommand>,
) -> Result<Json<UndoOutcome>, WorkFailure> {
    let works = s.core.workspaces();
    Ok(Json(works.undo(body.command_id, &work).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct RejectWork {
    /// The idempotency key.
    command_id: String,
    /// Reject the works that stand on this one too; without it they are named and nothing is
    /// rejected.
    #[serde(default)]
    include_dependents: bool,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct RejectedWorks {
    works: Vec<WorkspaceId>,
}

/// The person's no. It deletes nothing.
#[utoipa::path(
    post, path = "/api/works/{work}/reject", tag = "works", operation_id = "reject_work",
    params(("work" = WorkspaceId, Path, description = "The work")),
    request_body = RejectWork,
    responses(
        (status = 200, description = "Every work that was rejected", body = RejectedWorks),
        (status = 404, description = "no such work", body = ErrorBody),
        (status = 409, description = "refused, with nothing changed; an `ErrorBody` when it is \
                                      COMMAND_CONFLICT", body = WorkRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn reject(
    State(s): State<AppState>,
    Path(work): Path<WorkspaceId>,
    Json(body): Json<RejectWork>,
) -> Result<Json<RejectedWorks>, WorkFailure> {
    let service = s.core.workspaces();
    let works = service.reject(body.command_id, &work, body.include_dependents);
    let works = works.await?;
    Ok(Json(RejectedWorks { works }))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct DeleteWork {
    /// The idempotency key.
    command_id: String,
    /// The person saw the files that Git does not keep, and lets them go.
    #[serde(default)]
    accept_not_kept: bool,
}

/// Removes the work's folder and branch. What was nowhere else is kept under a reference of
/// the repository, which the answer names.
#[utoipa::path(
    delete, path = "/api/works/{work}", tag = "works", operation_id = "delete_work",
    params(("work" = WorkspaceId, Path, description = "The work"), DeleteWork),
    responses(
        (status = 200, body = Deleted),
        (status = 404, description = "no such work", body = ErrorBody),
        (status = 409, description = "refused, with nothing changed; an `ErrorBody` when it is \
                                      COMMAND_CONFLICT", body = WorkRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn delete(
    State(s): State<AppState>,
    Path(work): Path<WorkspaceId>,
    Query(q): Query<DeleteWork>,
) -> Result<Json<Deleted>, WorkFailure> {
    let works = s.core.workspaces();
    let deleted = works.delete(q.command_id, &work, q.accept_not_kept);
    Ok(Json(deleted.await?))
}
