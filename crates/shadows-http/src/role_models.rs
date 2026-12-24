//! One job: who runs on what — the model each role starts on, in general and in one project.
use axum::Json;
use axum::extract::{Path, Query, State};
use shadows_core::{ProjectId, Role, RoleModel, RoleModels};

use super::failure::ErrorBody;
use super::transport::Transport;
use super::{AppState, Failure};

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct OfProject {
    project_id: Option<ProjectId>,
}

/// What was chosen for every project, and for the one asked about. A project's choice wins.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct RoleModelsAnswer {
    general: RoleModels,
    #[schema(required)]
    project: Option<RoleModels>,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SetRoleModel {
    command_id: String,
    /// Absent or null for every project.
    project_id: Option<ProjectId>,
    /// Null clears the choice.
    #[schema(required)]
    choice: Option<RoleModel>,
}

async fn read(s: &AppState, project: Option<&ProjectId>) -> Result<RoleModelsAnswer, Failure> {
    let harness = s.core.harness();
    Ok(RoleModelsAnswer {
        general: harness.role_models(None).await?,
        project: match project {
            Some(project) => Some(harness.role_models(Some(project)).await?),
            None => None,
        },
    })
}

/// The model new Planner and designer conversations and tasks without a choice start on.
#[utoipa::path(get, path = "/api/role-models", tag = "harnesses", params(OfProject),
    responses((status = 200, body = RoleModelsAnswer),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody)))]
pub(super) async fn role_models(
    State(s): State<AppState>,
    Query(q): Query<OfProject>,
) -> Result<Json<RoleModelsAnswer>, Failure> {
    Ok(Json(read(&s, q.project_id.as_ref()).await?))
}

/// Saves or clears one role's model. What is already open or running keeps its own.
#[utoipa::path(put, path = "/api/role-models/{role}", tag = "harnesses",
    params(("role" = Role, Path)), request_body = SetRoleModel,
    responses((status = 200, body = RoleModelsAnswer),
        (status = 404, description = "INVALID_COMMAND: no such project", body = ErrorBody),
        (status = 409, description = "COMMAND_CONFLICT", body = ErrorBody),
        (status = 422, description = "SETTING_NOT_OFFERED: not in the CLI's catalog; \
                                      HARNESS_UNAVAILABLE", body = ErrorBody),
        (status = 502, description = "HARNESS_START_FAILED", body = ErrorBody)))]
pub(super) async fn set_role_model(
    State(s): State<AppState>,
    Path(role): Path<Role>,
    Json(body): Json<SetRoleModel>,
) -> Result<Json<RoleModelsAnswer>, Failure> {
    let answer = Transport::detached(async move {
        let project = body.project_id;
        s.core
            .harness()
            .set_role_model(body.command_id, project.clone(), role, body.choice)
            .await?;
        read(&s, project.as_ref()).await
    })
    .await?;
    Ok(Json(answer))
}
