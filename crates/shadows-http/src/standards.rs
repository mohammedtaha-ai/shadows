//! Standards service HTTP translation, with the project's structure as Design reads it beside
//! the map.
use super::{AppState, Failure, failure::ErrorBody};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use shadows_core::{
    EffectiveStandards, ExceptionEnd, ExceptionGrant, ProjectId, ProjectStructure,
    StandardsAdditions, StandardsAdditionsVersion, Structure, StructureEntry, StructureOption,
};

#[utoipa::path(get, path = "/api/structures", tag = "projects",
    responses((status = 200, body = Vec<StructureEntry>), (status = 500, body = ErrorBody)))]
pub(super) async fn list_structures(
    State(s): State<AppState>,
) -> Result<Json<Vec<StructureEntry>>, Failure> {
    Ok(Json(s.core.standards().structures().await?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct StructureQuery {
    /// The version to open; the newest when absent.
    number: Option<i64>,
}

#[utoipa::path(get, path = "/api/structures/{id}", tag = "projects",
    params(("id" = String, Path, description = "The structure"), StructureQuery),
    responses((status = 200, body = Structure),
    (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn get_structure(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<StructureQuery>,
) -> Result<Json<Structure>, Failure> {
    Ok(Json(s.core.standards().structure(&id, query.number).await?))
}

#[utoipa::path(get, path = "/api/projects/{id}/structure", tag = "projects",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = ProjectStructure),
    (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn project_structure(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<ProjectStructure>, Failure> {
    Ok(Json(s.core.design().project_structure(&project).await?))
}

#[utoipa::path(get, path = "/api/projects/{id}/structures", tag = "projects",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = Vec<StructureOption>,
        description = "Every structure, with what of this project would not fit it"),
    (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn structure_options(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<Vec<StructureOption>>, Failure> {
    Ok(Json(s.core.design().structure_options(&project).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct StructureChoose {
    command_id: String,
    structure_id: String,
    /// The version of the structure to use.
    number: i64,
}

#[utoipa::path(put, path = "/api/projects/{id}/structure", tag = "projects",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = StructureChoose,
    responses((status = 200, body = ProjectStructure,
        description = "The structure now used, and what of the map does not fit it"),
    (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
    (status = 422, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn choose_structure(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(body): Json<StructureChoose>,
) -> Result<Json<ProjectStructure>, Failure> {
    s.core
        .standards()
        .choose_structure(body.command_id, &project, body.structure_id, body.number)
        .await?;
    Ok(Json(s.core.design().project_structure(&project).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct GrantException {
    command_id: String,
    /// A file or a folder of the project, from the project's folder.
    path: String,
    /// The layer it may use, as the structure writes it: `part.layer`.
    to_layer: String,
    reason: String,
    /// The last day it holds, or what has to happen first; neither when absent.
    ends: Option<ExceptionEnd>,
}

#[utoipa::path(post, path = "/api/projects/{id}/structure/exceptions", tag = "projects",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = GrantException,
    responses((status = 200, body = ProjectStructure),
    (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
    (status = 422, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn grant_exception(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(body): Json<GrantException>,
) -> Result<Json<ProjectStructure>, Failure> {
    let grant = ExceptionGrant {
        path: body.path,
        to_layer: body.to_layer,
        reason: body.reason,
        ends: body.ends,
    };
    s.core
        .standards()
        .grant_exception(body.command_id, &project, grant)
        .await?;
    Ok(Json(s.core.design().project_structure(&project).await?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct WithdrawException {
    command_id: String,
}

#[utoipa::path(delete, path = "/api/projects/{id}/structure/exceptions/{exception}",
    tag = "projects",
    params(("id" = ProjectId, Path, description = "The project"),
        ("exception" = String, Path, description = "The exception"), WithdrawException),
    responses((status = 200, body = ProjectStructure),
    (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
    (status = 500, body = ErrorBody)))]
pub(super) async fn withdraw_exception(
    State(s): State<AppState>,
    Path((project, exception)): Path<(ProjectId, String)>,
    Query(query): Query<WithdrawException>,
) -> Result<Json<ProjectStructure>, Failure> {
    s.core
        .standards()
        .withdraw_exception(query.command_id, &project, &exception)
        .await?;
    Ok(Json(s.core.design().project_structure(&project).await?))
}

#[utoipa::path(get, path = "/api/projects/{id}/standards", tag = "projects",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = EffectiveStandards),
    (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn get_standards(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<EffectiveStandards>, Failure> {
    Ok(Json(s.core.standards().standards(&project).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct StandardsAdditionsSave {
    command_id: String,
    content: StandardsAdditions,
}

#[utoipa::path(put, path = "/api/projects/{id}/standards/additions", tag = "projects",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = StandardsAdditionsSave,
    responses((status = 200, body = StandardsAdditionsVersion),
    (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
    (status = 422, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn save_standards_additions(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(body): Json<StandardsAdditionsSave>,
) -> Result<Json<StandardsAdditionsVersion>, Failure> {
    Ok(Json(
        s.core
            .standards()
            .save_standards_additions(body.command_id, &project, body.content)
            .await?,
    ))
}
