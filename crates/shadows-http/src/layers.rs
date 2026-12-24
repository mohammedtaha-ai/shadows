//! A project's code against its structure: violations, exceptions and the survey.
use super::{AppState, Failure, failure::ErrorBody};
use axum::{
    Json,
    extract::{Path, State},
};
use shadows_core::{ExceptionInput, ProjectId, StructureException, Survey, Violation};

#[utoipa::path(get, path = "/api/projects/{id}/structure/violations", tag = "structures",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = Vec<Violation>),
    (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn violations(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<Vec<Violation>>, Failure> {
    let found = s.core.code_record().violations(&project).await?;
    Ok(Json(found.found))
}

#[utoipa::path(get, path = "/api/projects/{id}/structure/survey", tag = "structures",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = Survey),
    (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn survey(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<Survey>, Failure> {
    Ok(Json(s.core.codebase().survey(&project).await?))
}

#[utoipa::path(get, path = "/api/projects/{id}/structure/exceptions", tag = "structures",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = Vec<StructureException>),
    (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn exceptions(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<Vec<StructureException>>, Failure> {
    Ok(Json(s.core.standards().exceptions(&project).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct ExceptionAllow {
    command_id: String,
    /// A file, or a folder with everything under it.
    path: String,
    /// `kind.layer`, as a violation's `to` names it.
    to_layer: String,
    reason: String,
}

/// The person's own exception: granted at once.
#[utoipa::path(post, path = "/api/projects/{id}/structure/exceptions", tag = "structures",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = ExceptionAllow,
    responses((status = 200, body = StructureException),
    (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
    (status = 422, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn allow(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(body): Json<ExceptionAllow>,
) -> Result<Json<StructureException>, Failure> {
    let input = ExceptionInput {
        path: body.path,
        to_layer: body.to_layer,
        reason: body.reason,
    };
    let standards = s.core.standards();
    Ok(Json(
        standards
            .allow_exception(body.command_id, &project, input)
            .await?,
    ))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct ExceptionAnswer {
    command_id: String,
    grant: bool,
}

/// The person's answer to an exception an agent asked for.
#[utoipa::path(post, path = "/api/projects/{id}/structure/exceptions/{x}/answer",
    tag = "structures",
    params(("id" = ProjectId, Path, description = "The project"),
           ("x" = String, Path, description = "The exception")),
    request_body = ExceptionAnswer,
    responses((status = 200, body = StructureException),
    (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
    (status = 422, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn answer(
    State(s): State<AppState>,
    Path((project, id)): Path<(ProjectId, String)>,
    Json(body): Json<ExceptionAnswer>,
) -> Result<Json<StructureException>, Failure> {
    let standards = s.core.standards();
    Ok(Json(
        standards
            .answer_exception(body.command_id, &project, &id, body.grant)
            .await?,
    ))
}

/// Takes an exception back; one already taken back answers as it is.
#[utoipa::path(delete, path = "/api/projects/{id}/structure/exceptions/{x}",
    tag = "structures",
    params(("id" = ProjectId, Path, description = "The project"),
           ("x" = String, Path, description = "The exception")),
    responses((status = 200, body = StructureException),
    (status = 404, body = ErrorBody), (status = 422, body = ErrorBody),
    (status = 500, body = ErrorBody)))]
pub(super) async fn withdraw(
    State(s): State<AppState>,
    Path((project, id)): Path<(ProjectId, String)>,
) -> Result<Json<StructureException>, Failure> {
    let standards = s.core.standards();
    Ok(Json(standards.withdraw_exception(&project, &id).await?))
}
