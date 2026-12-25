//! One job: the routes of a project's environment and of its running commands.
use super::failure::ErrorBody;
use super::transport::EnvJson;
use super::{AppState, Failure};
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use shadows_core::{
    EnvEntry, EnvironmentContent, EnvironmentEvent, EnvironmentSuggestion, EnvironmentView,
    ProjectId, RunOutput, RunView, Writer,
};
use std::time::Duration;

/// What the project needs to run: variables, secret names, setup, commands, and what runs.
/// No secret's value is ever answered.
#[utoipa::path(get, path = "/api/projects/{id}/environment", tag = "environment",
    operation_id = "project_environment", params(("id" = ProjectId, Path)),
    responses((status = 200, body = EnvironmentView), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn get(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<EnvironmentView>, Failure> {
    Ok(Json(s.core.environment().view(&id).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SaveEnvironment {
    command_id: String,
    /// The revision this was edited from; 0 before the first save.
    expected_revision: i64,
    content: EnvironmentContent,
}

/// Replaces the environment's content whole.
#[utoipa::path(put, path = "/api/projects/{id}/environment", tag = "environment",
    operation_id = "save_project_environment", params(("id" = ProjectId, Path)),
    request_body = SaveEnvironment,
    responses((status = 200, body = EnvironmentView), (status = 400, body = ErrorBody),
        (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn save(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
    EnvJson(body): EnvJson<SaveEnvironment>,
) -> Result<Json<EnvironmentView>, Failure> {
    let saved = s.core.environment().save(
        body.command_id,
        &id,
        &Writer::Person,
        body.expected_revision,
        body.content,
    );
    Ok(Json(saved.await?))
}

/// What the project's own files suggest; nothing is saved.
#[utoipa::path(get, path = "/api/projects/{id}/environment/suggestion", tag = "environment",
    operation_id = "suggest_project_environment", params(("id" = ProjectId, Path)),
    responses((status = 200, body = EnvironmentSuggestion), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn suggestion(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<EnvironmentSuggestion>, Failure> {
    Ok(Json(s.core.environment().suggestion(&id).await?))
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct EnvironmentFile {
    /// Relative to the project.
    path: String,
}

/// Writes the content to `.shadows/environment.json` for the repository to carry, without
/// any secret's value.
#[utoipa::path(post, path = "/api/projects/{id}/environment/file", tag = "environment",
    operation_id = "write_project_environment_file", params(("id" = ProjectId, Path)),
    responses((status = 200, body = EnvironmentFile), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn write_file(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<EnvironmentFile>, Failure> {
    let path = s.core.environment().write_file(&id).await?;
    Ok(Json(EnvironmentFile { path }))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SetSecret {
    command_id: String,
    value: String,
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct RemoveSecret {
    command_id: String,
}

/// Sets a secret. Its value is never answered again.
#[utoipa::path(put, path = "/api/projects/{id}/environment/secrets/{name}", tag = "environment",
    operation_id = "set_project_secret",
    params(("id" = ProjectId, Path), ("name" = String, Path)), request_body = SetSecret,
    responses((status = 200, body = EnvEntry), (status = 400, body = ErrorBody),
        (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
        (status = 503, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn set_secret(
    State(s): State<AppState>,
    Path((id, name)): Path<(ProjectId, String)>,
    EnvJson(body): EnvJson<SetSecret>,
) -> Result<Json<EnvEntry>, Failure> {
    let set = s
        .core
        .environment()
        .set_secret(body.command_id, &id, &name, &body.value);
    Ok(Json(set.await?))
}

#[utoipa::path(delete, path = "/api/projects/{id}/environment/secrets/{name}",
    tag = "environment", operation_id = "remove_project_secret",
    params(("id" = ProjectId, Path), ("name" = String, Path), RemoveSecret),
    responses((status = 204), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn remove_secret(
    State(s): State<AppState>,
    Path((id, name)): Path<(ProjectId, String)>,
    Query(query): Query<RemoveSecret>,
) -> Result<StatusCode, Failure> {
    s.core
        .environment()
        .remove_secret(query.command_id, &id, &name)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct StartRun {
    /// Stops a running one first; without it a running one is left alone and answered.
    #[serde(default)]
    restart: bool,
    /// The `digest` of the waiting setup script that was shown; another one is not run.
    #[serde(default)]
    setup_digest: Option<String>,
}

/// Starts a command, or the setup script as `setup`, with the project's variables and
/// secrets. Follow it on the `environment` stream. Running a setup script an agent wrote is the
/// person's consent to it: from then on it runs before a task. One that waits is run only when
/// `setup_digest` names it, and 409 says it is another one by now.
#[utoipa::path(post, path = "/api/projects/{id}/environment/runs/{command}",
    tag = "environment", operation_id = "start_project_command",
    params(("id" = ProjectId, Path), ("command" = String, Path)), request_body = StartRun,
    responses((status = 200, body = RunView), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 503, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn start(
    State(s): State<AppState>,
    Path((id, command)): Path<(ProjectId, String)>,
    EnvJson(body): EnvJson<StartRun>,
) -> Result<Json<RunView>, Failure> {
    let environment = s.core.environment();
    let read = body.setup_digest.as_deref();
    let run = environment.run_for_person(&id, &command, body.restart, read);
    Ok(Json(run.await?))
}

/// Stops a command and everything it started.
#[utoipa::path(post, path = "/api/projects/{id}/environment/runs/{command}/stop",
    tag = "environment", operation_id = "stop_project_command",
    params(("id" = ProjectId, Path), ("command" = String, Path)),
    responses((status = 200, body = RunView), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn stop(
    State(s): State<AppState>,
    Path((id, command)): Path<(ProjectId, String)>,
) -> Result<Json<RunView>, Failure> {
    Ok(Json(s.core.environment().stop(&id, &command).await?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct OutputQuery {
    /// How many of the last lines, up to 2000; 500 when left out.
    lines: Option<usize>,
}

/// The last lines a command printed in its latest run.
#[utoipa::path(get, path = "/api/projects/{id}/environment/runs/{command}/output",
    tag = "environment", operation_id = "project_command_output",
    params(("id" = ProjectId, Path), ("command" = String, Path), OutputQuery),
    responses((status = 200, body = RunOutput), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn output(
    State(s): State<AppState>,
    Path((id, command)): Path<(ProjectId, String)>,
    Query(query): Query<OutputQuery>,
) -> Result<Json<RunOutput>, Failure> {
    let lines = query.lines.unwrap_or(500);
    let output = s
        .core
        .environment()
        .output(&id, &command, lines, Duration::ZERO);
    Ok(Json(output.await?))
}

/// One frame of the `environment` stream: its name is the event's `type`.
pub(super) fn frame(event: EnvironmentEvent) -> super::sse::WireFrame {
    let name = match &event {
        EnvironmentEvent::Changed { .. } => "changed",
        EnvironmentEvent::Run { .. } => "run",
        EnvironmentEvent::Lines { .. } => "lines",
        EnvironmentEvent::Lagged => "lagged",
    };
    super::sse::WireFrame::default()
        .event(name)
        .data(serde_json::to_string(&event).expect("an event serializes"))
}
