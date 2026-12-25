//! One job: the routes over a project's lessons — reading them, and the person's correcting and
//! removing one.
//!
//! Each handler calls one `Runs` method. Agents have no such route: a lesson is told to one only
//! where a draft of its own project starts.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;

use super::AppState;
use super::failure::{ErrorBody, RunFailure, RunRefusal};
use shadows_core::{Lesson, ProjectId, TaskId};

/// What the project's stopped tasks taught it, the newest first and at most fifty: one for a task
/// in all versions of its plan, with its files that a commit changed since. It asks git, so it
/// may take two seconds.
#[utoipa::path(get, path = "/api/projects/{id}/lessons", tag = "runs",
    params(("id" = ProjectId, Path, description = "The project")),
    responses((status = 200, body = Vec<Lesson>),
        (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn lessons(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<Vec<Lesson>>, RunFailure> {
    Ok(Json(s.core.runs().lessons(&project).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct CorrectLesson {
    command_id: String,
    /// The person's own words, at most 2,000 characters.
    words: String,
}

/// The person's words over a lesson, in place of the Planner's, for every version of its plan.
#[utoipa::path(put, path = "/api/projects/{id}/lessons/{task}", tag = "runs",
    params(("id" = ProjectId, Path, description = "The project"),
        ("task" = TaskId, Path, description = "The lesson's `task_id`")),
    request_body = CorrectLesson,
    responses((status = 200, body = Lesson),
        (status = 404, description = "no such lesson here", body = ErrorBody),
        (status = 409, description = "no words, too many, a secret that cannot be read, or \
            another request under this command id", body = RunRefusal),
        (status = 500, body = ErrorBody)))]
pub(super) async fn correct_lesson(
    State(s): State<AppState>,
    Path((project, task)): Path<(ProjectId, TaskId)>,
    Json(body): Json<CorrectLesson>,
) -> Result<Json<Lesson>, RunFailure> {
    let runs = s.core.runs();
    let lesson = runs.correct_lesson(body.command_id, &project, &task, body.words);
    Ok(Json(lesson.await?))
}

/// A `DELETE` has no body, so its idempotency key rides in the query.
#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct RemoveLesson {
    command_id: String,
}

/// Removes a lesson for good: no later stop of its task, in any version of its plan, leaves one.
#[utoipa::path(delete, path = "/api/projects/{id}/lessons/{task}", tag = "runs",
    params(("id" = ProjectId, Path, description = "The project"),
        ("task" = TaskId, Path, description = "The lesson's `task_id`"),
        RemoveLesson),
    responses((status = 204, description = "Removed, or the replay of the same command"),
        (status = 404, description = "no such lesson here", body = ErrorBody),
        (status = 409, description = "another request under this command id", body = RunRefusal),
        (status = 500, body = ErrorBody)))]
pub(super) async fn remove_lesson(
    State(s): State<AppState>,
    Path((project, task)): Path<(ProjectId, TaskId)>,
    Query(q): Query<RemoveLesson>,
) -> Result<StatusCode, RunFailure> {
    let runs = s.core.runs();
    runs.remove_lesson(q.command_id, &project, &task).await?;
    Ok(StatusCode::NO_CONTENT)
}
