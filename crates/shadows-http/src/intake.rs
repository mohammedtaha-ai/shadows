//! One job: the routes of taking in a project whose code Shadows did not build.
use super::transport::Transport;
use super::{AppState, Failure, failure::ErrorBody};
use axum::Json;
use axum::extract::{Path, State};
use shadows_core::{IntakeChoose, IntakeChosen, IntakeStart, IntakeView, ProjectId};

/// A write's body: the command's id beside what it asks.
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct IntakeCommand<T> {
    command_id: String,
    #[serde(flatten)]
    body: T,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct IntakeStep {
    command_id: String,
}

/// Where the project stands on being known: whether it is offered to be read, how far the
/// readers are and what each found, the report, and what was chosen.
#[utoipa::path(get, path = "/api/projects/{id}/intake", tag = "intake",
    operation_id = "project_intake", params(("id" = ProjectId, Path)),
    responses((status = 200, body = IntakeView), (status = 404, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn get(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<IntakeView>, Failure> {
    Ok(Json(s.core.intake().view(&id).await?))
}

/// Starts the reading, or goes on with it: what waits and what failed is read, what was read
/// stays.
#[utoipa::path(post, path = "/api/projects/{id}/intake/start", tag = "intake",
    operation_id = "start_project_intake", params(("id" = ProjectId, Path)),
    request_body = IntakeCommand<IntakeStart>,
    responses((status = 200, body = IntakeView), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
        (status = 422, description = "INVALID_COMMAND: nothing to read, or its files are still \
                                      being listed; SETTING_NOT_OFFERED", body = ErrorBody),
        (status = 500, body = ErrorBody), (status = 502, body = ErrorBody)))]
pub(super) async fn start(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
    Json(command): Json<IntakeCommand<IntakeStart>>,
) -> Result<Json<IntakeView>, Failure> {
    Transport::detached(async move {
        let intake = s.core.intake();
        Ok(Json(
            intake.start(command.command_id, &id, command.body).await?,
        ))
    })
    .await
}

/// Stops the readers. What was read stays, and a start goes on with the rest.
#[utoipa::path(post, path = "/api/projects/{id}/intake/stop", tag = "intake",
    operation_id = "stop_project_intake", params(("id" = ProjectId, Path)),
    request_body = IntakeStep,
    responses((status = 200, body = IntakeView), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn stop(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
    Json(command): Json<IntakeStep>,
) -> Result<Json<IntakeView>, Failure> {
    Transport::detached(
        async move { Ok(Json(s.core.intake().stop(command.command_id, &id).await?)) },
    )
    .await
}

/// The person wants none of it: the project is planned as it stands.
#[utoipa::path(post, path = "/api/projects/{id}/intake/skip", tag = "intake",
    operation_id = "skip_project_intake", params(("id" = ProjectId, Path)),
    request_body = IntakeStep,
    responses((status = 200, body = IntakeView), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn skip(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
    Json(command): Json<IntakeStep>,
) -> Result<Json<IntakeView>, Failure> {
    Transport::detached(
        async move { Ok(Json(s.core.intake().skip(command.command_id, &id).await?)) },
    )
    .await
}

/// What happens with the project's structure. The Planner's conversation hears it; it may
/// change until work begins.
#[utoipa::path(post, path = "/api/projects/{id}/intake/choice", tag = "intake",
    operation_id = "choose_project_intake", params(("id" = ProjectId, Path)),
    request_body = IntakeCommand<IntakeChoose>,
    responses((status = 200, body = IntakeChosen), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn choose(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
    Json(command): Json<IntakeCommand<IntakeChoose>>,
) -> Result<Json<IntakeChosen>, Failure> {
    Transport::detached(async move {
        let intake = s.core.intake();
        Ok(Json(
            intake.choose(command.command_id, &id, command.body).await?,
        ))
    })
    .await
}
