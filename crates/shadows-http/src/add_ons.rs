//! One job: the routes of a project's ready add-ons.
use super::failure::ErrorBody;
use super::transport::EnvJson;
use super::{AppState, Failure};
use axum::Json;
use axum::extract::{Path, State};
use shadows_core::{AddOn, AddOnChoice, ProjectAddOns, ProjectId};

/// The add-ons Shadows ships, each with the roles of this project that have it and what this
/// machine lacks to run it.
#[utoipa::path(get, path = "/api/projects/{id}/add-ons", tag = "environment",
    operation_id = "project_add_ons", params(("id" = ProjectId, Path)),
    responses((status = 200, body = ProjectAddOns), (status = 404, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn list(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<ProjectAddOns>, Failure> {
    Ok(Json(s.core.extensions().add_ons(&id).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SetAddOn {
    command_id: String,
    #[serde(flatten)]
    choice: AddOnChoice,
}

/// Chooses the roles that have an add-on, and its settings. No role turns it off.
#[utoipa::path(put, path = "/api/projects/{id}/add-ons/{add_on}", tag = "environment",
    operation_id = "set_project_add_on",
    params(("id" = ProjectId, Path), ("add_on" = String, Path)), request_body = SetAddOn,
    responses((status = 200, body = AddOn), (status = 400, body = ErrorBody),
        (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn set(
    State(s): State<AppState>,
    Path((id, add_on)): Path<(ProjectId, String)>,
    EnvJson(body): EnvJson<SetAddOn>,
) -> Result<Json<AddOn>, Failure> {
    let set = s
        .core
        .extensions()
        .set_add_on(body.command_id, &id, &add_on, body.choice);
    Ok(Json(set.await?))
}
