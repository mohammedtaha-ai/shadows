//! ProjectState service HTTP translation.
use super::{AppState, Failure, failure::ErrorBody};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use shadows_core::{
    CoreError, ElementView, Galaxy, OutcomeId, PartId, ProjectBoard, ProjectId, ProjectStateView,
    Recent, Since, Standing,
};

/// How every project stands now: what waits for the person, what is working, what stopped and
/// why, and what ended without settling. What could not be read is named under `unread`.
#[utoipa::path(get, path = "/api/standing", tag = "projects",
    responses((status = 200, body = Standing), (status = 500, body = ErrorBody)))]
pub(super) async fn standing(State(s): State<AppState>) -> Result<Json<Standing>, Failure> {
    let standing = s.core.project_state().standing().await;
    Ok(Json(standing.map_err(CoreError::from)?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct RecentQuery {
    /// The projects to answer `changes` for, each as `<project id>@<upto of the answer the
    /// person last saw>`, with commas between them. One that is gone is left out.
    #[serde(default, deserialize_with = "looks")]
    #[param(value_type = Option<String>)]
    since: Vec<Since>,
}

fn looks<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<Since>, D::Error> {
    let text: String = serde::Deserialize::deserialize(from)?;
    let look = |part: &str| {
        let (project, after) = part.split_once('@')?;
        Some(Since {
            project_id: ProjectId::from_recorded(project.to_owned()),
            after: after.parse().ok().filter(|after| *after >= 0)?,
        })
    };
    let looks: Option<Vec<Since>> = text.split(',').map(look).collect();
    looks.ok_or_else(|| serde::de::Error::custom("each since is <project id>@<number>"))
}

/// How far each project has come, when somebody last worked there and, for each project `since`
/// names, what came after that look and is still so. What could not be read is named under
/// `unread`.
#[utoipa::path(get, path = "/api/recent", tag = "projects", params(RecentQuery),
    responses((status = 200, body = Recent), (status = 400, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn recent(
    State(s): State<AppState>,
    Query(q): Query<RecentQuery>,
) -> Result<Json<Recent>, Failure> {
    let recent = s.core.project_state().recent(&q.since).await;
    Ok(Json(recent.map_err(CoreError::from)?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct StateQuery {
    /// One part of the map, answered in full under `part`.
    part_id: Option<PartId>,
    /// One outcome, answered in full under `outcome`; never with `part_id`.
    outcome_id: Option<OutcomeId>,
}

#[utoipa::path(get, path = "/api/projects/{id}/state", tag = "design",
    params(("id" = ProjectId, Path, description = "The project"), StateQuery),
    responses((status = 200, body = ProjectStateView),
        (status = 404, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn state(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Query(q): Query<StateQuery>,
) -> Result<Json<ProjectStateView>, Failure> {
    let view = s
        .core
        .project_state()
        .state_for(&project, q.part_id.as_ref(), q.outcome_id.as_ref())
        .await;
    Ok(Json(view.map_err(CoreError::from)?))
}

#[utoipa::path(get, path = "/api/projects/{id}/elements", tag = "design",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = Vec<ElementView>),
        (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn elements(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<Vec<ElementView>>, Failure> {
    let elements = s.core.project_state().elements(&project).await;
    Ok(Json(elements.map_err(CoreError::from)?))
}

/// What stands between the project and its goal: the worst thing in the way, the done tasks that no
/// longer hold or were never proved, and how many outcomes of its roadmap stand where. What could
/// not be read is named under `unread`, and is no good news. It compares files, so it may take two
/// seconds more than the state.
#[utoipa::path(get, path = "/api/projects/{id}/board", tag = "design",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = ProjectBoard),
        (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn board(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<ProjectBoard>, Failure> {
    let board = s.core.project_state().board(&project).await;
    Ok(Json(board.map_err(CoreError::from)?))
}

/// The whole project as nodes and links, in one consistent read.
#[utoipa::path(get, path = "/api/projects/{id}/galaxy", tag = "design",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = Galaxy),
        (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn galaxy(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<Galaxy>, Failure> {
    let galaxy = s.core.project_state().galaxy(&project).await;
    Ok(Json(galaxy.map_err(CoreError::from)?))
}
