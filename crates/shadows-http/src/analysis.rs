//! HTTP translation for the project's analysis, its approvals and its identity.
use super::{AppState, Failure, failure::ErrorBody};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
};
use shadows_core::{
    Analysis, ApprovalItem, ApprovalOutcome, Identity, IdentityInput, IdentityView, ProjectId,
};

#[utoipa::path(get, path = "/api/projects/{id}/analysis", tag = "design",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = Analysis),
        (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn analysis(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<Analysis>, Failure> {
    Ok(Json(s.core.design().analysis(&project).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct ApproveMany {
    command_id: String,
    /// 1 to 600 items, as the analysis lists them in `pending`.
    items: Vec<ApprovalItem>,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct ApprovalResults {
    /// One for each item, in order; a refused item stops no other.
    results: Vec<ApprovalOutcome>,
}

#[utoipa::path(post, path = "/api/projects/{id}/approvals", tag = "design",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = ApproveMany,
    responses((status = 200, body = ApprovalResults),
        (status = 404, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn approve(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(body): Json<ApproveMany>,
) -> Result<Json<ApprovalResults>, Failure> {
    let results = s
        .core
        .design()
        .approve_many(body.command_id, &project, body.items)
        .await?;
    Ok(Json(ApprovalResults { results }))
}

#[utoipa::path(get, path = "/api/projects/{id}/identity", tag = "design",
    operation_id = "get_identity",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = IdentityView),
        (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn identity(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<IdentityView>, Failure> {
    Ok(Json(s.core.design().identity(&project).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SaveIdentity {
    command_id: String,
    #[serde(flatten)]
    input: IdentityInput,
}

#[utoipa::path(post, path = "/api/projects/{id}/identity", tag = "design",
    operation_id = "save_identity",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = SaveIdentity,
    responses((status = 200, body = Identity, description = "The new version"),
        (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn save_identity(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(body): Json<SaveIdentity>,
) -> Result<Json<Identity>, Failure> {
    Ok(Json(
        s.core
            .design()
            .put_identity(&project, body.command_id, body.input)
            .await?,
    ))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct ThemeQuery {
    /// A version of the identity; the current one when left out.
    version: Option<i64>,
}

#[utoipa::path(get, path = "/api/projects/{id}/identity/theme.css", tag = "design",
    operation_id = "get_theme_css",
    params(("id" = ProjectId, Path, description = "The project"), ThemeQuery),
    responses((status = 200, body = String, content_type = "text/css",
            description = "CSS variables; a neutral theme while the project has no identity"),
        (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn theme_css(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Query(query): Query<ThemeQuery>,
) -> Result<Response, Failure> {
    let css = s.core.design().theme_css(&project, query.version).await?;
    let headers = [
        (header::CONTENT_TYPE, "text/css; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    Ok((headers, css).into_response())
}
