//! CodeRecord service HTTP translation.
use super::{AppState, Failure, failure::ErrorBody};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use shadows_core::{CodeOutline, CodeSymbols, CoreError, ProjectId, SymbolQuery, WhereAnswer};

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct WhereQuery {
    /// A topic, a path, a symbol, or an element id or name: 1 to 200 characters.
    topic: String,
}

#[utoipa::path(get, path = "/api/projects/{id}/code-where", tag = "design",
    params(("id" = ProjectId, Path, description = "The project"), WhereQuery),
    responses((status = 200, body = WhereAnswer),
        (status = 404, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn code_where(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Query(q): Query<WhereQuery>,
) -> Result<Json<WhereAnswer>, Failure> {
    let answer = s.core.code_record().code_where(&project, &q.topic).await;
    Ok(Json(answer.map_err(CoreError::from)?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct SymbolsQuery {
    /// Words, a symbol or a path; none for every symbol under `prefix`, in path order.
    query: Option<String>,
    /// Only files at or under this path of the project.
    prefix: Option<String>,
    /// 1 to 200; 50 when absent.
    limit: Option<u16>,
}

/// What the project's files define, from Shadows' index: best match first. A symbol of
/// kind `file` is the file itself.
#[utoipa::path(get, path = "/api/projects/{id}/code/symbols", tag = "code",
    params(("id" = ProjectId, Path, description = "The project"), SymbolsQuery),
    responses((status = 200, body = CodeSymbols),
        (status = 404, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn symbols(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Query(q): Query<SymbolsQuery>,
) -> Result<Json<CodeSymbols>, Failure> {
    let query = SymbolQuery {
        query: q.query.unwrap_or_default(),
        prefix: q.prefix.unwrap_or_default(),
        limit: q.limit.unwrap_or(50),
    };
    let answer = s.core.code_record().code_symbols(&project, query).await;
    Ok(Json(answer.map_err(CoreError::from)?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct OutlineQuery {
    /// A file or a folder; none for the whole project.
    path: Option<String>,
}

/// What one file or folder holds, without a body: every symbol of a file, what each file
/// of a folder shares, and a count for each folder of a big one.
#[utoipa::path(get, path = "/api/projects/{id}/code/outline", tag = "code",
    params(("id" = ProjectId, Path, description = "The project"), OutlineQuery),
    responses((status = 200, body = CodeOutline),
        (status = 404, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn outline(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Query(q): Query<OutlineQuery>,
) -> Result<Json<CodeOutline>, Failure> {
    let path = q.path.unwrap_or_default();
    let answer = s
        .core
        .code_record()
        .code_outline(&project, &path, None)
        .await;
    Ok(Json(answer.map_err(CoreError::from)?))
}
