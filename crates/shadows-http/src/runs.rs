//! One job: the routes over a task's attempts — the task's run state,
//! Start, Stop, an attempt's brief, its contract conflict, its diff, a file at
//! its commit, the person's done mark, the project recheck the person asks for,
//! the project's last recheck batch, and a batch's rows and live output.
//!
//! Each handler reads the request, calls one `Runs` method and shapes the
//! answer. A refused Start is 409 with Runs' own `code` and `reason`.
//! Every handler here is `pub(super)`, named only by the route table.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, Sse};
use std::convert::Infallible;
use tokio_stream::wrappers::ReceiverStream;

use super::AppState;
use super::failure::{ErrorBody, RunFailure, RunRefusal};
use super::transport::Transport;
use shadows_core::{
    Attempt, AttemptBrief, AttemptChanges, AttemptFile, AttemptId, FileDiff, PlanUsage,
    ProjectExecution, ProjectId, RecheckOutput, TaskConflict, TaskProgress, TaskRun, WorkflowId,
};

/// A task of a plan version: `/api/workflows/{workflow}/versions/{version}/tasks/{task}`.
type TaskPath = Path<(WorkflowId, i64, u32)>;

/// What Start takes.
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct StartAttempt {
    /// The idempotency key: the same key and body answer the first attempt.
    command_id: String,
    /// Start on the folder as it is, leaving aside the files an earlier attempt left: the
    /// person's answer to `saved_clash`.
    #[serde(default)]
    without_saved: bool,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SetExecutor {
    command_id: String,
    #[serde(flatten)]
    executor: shadows_core::ExecutorInput,
}

/// Saves the executor choice for this task on the newest version.
#[utoipa::path(
    put, path = "/api/workflows/{workflow}/versions/{version}/tasks/{task}/executor",
    tag = "runs",
    params(("workflow" = WorkflowId, Path), ("version" = i64, Path), ("task" = u32, Path)),
    request_body = SetExecutor,
    responses(
        (status = 200, body = shadows_core::ExecutorChoice),
        (status = 404, description = "no such plan version or task", body = ErrorBody),
        (status = 409, description = "executor choice refused", body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn set_executor(
    State(s): State<AppState>,
    Path((workflow, version, task)): TaskPath,
    Json(body): Json<SetExecutor>,
) -> Result<Json<shadows_core::ExecutorChoice>, RunFailure> {
    let saved = Transport::detached_as(async move {
        s.core
            .runs()
            .set_executor(body.command_id, &workflow, version, task, body.executor)
            .await
            .map_err(RunFailure::from)
    })
    .await?;
    Ok(Json(saved))
}

/// What a done mark takes.
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct MarkDone {
    /// The idempotency key, scoped to done marks.
    command_id: String,
    done: bool,
    #[serde(default)]
    reason: Option<String>,
}

/// One attempt's check rows and where Shadows' confirmation of it stands.
#[utoipa::path(
    get, path = "/api/attempts/{id}/checks", tag = "runs",
    params(("id" = AttemptId, Path, description = "The attempt")),
    responses(
        (status = 200, body = shadows_core::AttemptChecks),
        (status = 404, description = "no such attempt", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn checks(
    State(s): State<AppState>,
    Path(attempt): Path<AttemptId>,
) -> Result<Json<shadows_core::AttemptChecks>, RunFailure> {
    Ok(Json(s.core.runs().attempt_checks(&attempt).await?))
}

/// The task as its page reads it: whether it was marked done, its latest
/// attempt, the tasks it needs, whether Start may run now and why not, and
/// the model to offer first.
#[utoipa::path(
    get,
    path = "/api/workflows/{workflow}/versions/{version}/tasks/{task}",
    tag = "runs",
    params(
        ("workflow" = WorkflowId, Path, description = "The plan version"),
        ("version" = i64, Path, description = "Its version number"),
        ("task" = u32, Path, description = "The task's number"),
    ),
    responses(
        (status = 200, body = TaskRun),
        (status = 404, description = "no such plan version or task", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn task(
    State(s): State<AppState>,
    Path((workflow, version, task)): TaskPath,
) -> Result<Json<TaskRun>, RunFailure> {
    Ok(Json(s.core.runs().task(&workflow, version, task).await?))
}

/// What stands behind each acceptance item of the task now: the newest result of each check,
/// compared with the files as they stand. It runs no check.
#[utoipa::path(
    get,
    path = "/api/workflows/{workflow}/versions/{version}/tasks/{task}/proof",
    tag = "runs",
    params(
        ("workflow" = WorkflowId, Path, description = "The plan version"),
        ("version" = i64, Path, description = "Its version number"),
        ("task" = u32, Path, description = "The task's number"),
    ),
    responses(
        (status = 200, body = shadows_core::TaskProof),
        (status = 404, description = "no such plan version or task", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn proof(
    State(s): State<AppState>,
    Path((workflow, version, task)): TaskPath,
) -> Result<Json<shadows_core::TaskProof>, RunFailure> {
    Ok(Json(s.core.runs().proof(&workflow, version, task).await?))
}

/// How much care the task asks for with what its work changed so far. It runs nothing.
#[utoipa::path(
    get,
    path = "/api/workflows/{workflow}/versions/{version}/tasks/{task}/care",
    tag = "runs",
    params(
        ("workflow" = WorkflowId, Path, description = "The plan version"),
        ("version" = i64, Path, description = "Its version number"),
        ("task" = u32, Path, description = "The task's number"),
    ),
    responses(
        (status = 200, body = shadows_core::WorkCare),
        (status = 404, description = "no such plan version or task", body = ErrorBody),
        (status = 409, description = "what the task changed cannot be read: not_git, or \
                                      git_programs_waiting until the person accepts them",
         body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE, or its files could not be read", body = ErrorBody),
    )
)]
pub(super) async fn care(
    State(s): State<AppState>,
    Path((workflow, version, task)): TaskPath,
) -> Result<Json<shadows_core::WorkCare>, RunFailure> {
    Ok(Json(s.core.runs().care(&workflow, version, task).await?))
}

/// Every task of a plan version in task order: its done mark and the state
/// of its latest attempt.
#[utoipa::path(
    get,
    path = "/api/workflows/{workflow}/versions/{version}/progress",
    tag = "runs",
    params(
        ("workflow" = WorkflowId, Path, description = "The plan version"),
        ("version" = i64, Path, description = "Its version number"),
    ),
    responses(
        (status = 200, body = Vec<TaskProgress>),
        (status = 404, description = "no such plan version", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn progress(
    State(s): State<AppState>,
    Path((workflow, version)): Path<(WorkflowId, i64)>,
) -> Result<Json<Vec<TaskProgress>>, RunFailure> {
    Ok(Json(s.core.runs().progress(&workflow, version).await?))
}

/// Transcript usage for each attempt of this plan version.
#[utoipa::path(
    get,
    path = "/api/workflows/{workflow}/versions/{version}/usage",
    tag = "runs",
    params(
        ("workflow" = WorkflowId, Path, description = "The plan version"),
        ("version" = i64, Path, description = "Its version number"),
    ),
    responses(
        (status = 200, body = PlanUsage),
        (status = 404, description = "no such plan version", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn plan_usage(
    State(s): State<AppState>,
    Path((workflow, version)): Path<(WorkflowId, i64)>,
) -> Result<Json<PlanUsage>, RunFailure> {
    Ok(Json(s.core.runs().plan_usage(&workflow, version).await?))
}

/// The project's running and recently ended attempts.
#[utoipa::path(
    get,
    path = "/api/projects/{id}/executions",
    tag = "runs",
    params(("id" = ProjectId, Path, description = "The project")),
    responses(
        (status = 200, body = Vec<ProjectExecution>),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn project_executions(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<Vec<ProjectExecution>>, RunFailure> {
    Ok(Json(s.core.runs().project_executions(&project).await?))
}

/// The task's attempts, newest first.
#[utoipa::path(
    get,
    path = "/api/workflows/{workflow}/versions/{version}/tasks/{task}/attempts",
    tag = "runs",
    params(
        ("workflow" = WorkflowId, Path, description = "The plan version"),
        ("version" = i64, Path, description = "Its version number"),
        ("task" = u32, Path, description = "The task's number"),
    ),
    responses(
        (status = 200, body = Vec<Attempt>),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn attempts(
    State(s): State<AppState>,
    Path((workflow, version, task)): TaskPath,
) -> Result<Json<Vec<Attempt>>, RunFailure> {
    Ok(Json(
        s.core.runs().attempts(&workflow, version, task).await?,
    ))
}

/// Starts an attempt on the task's saved executor choice. An
/// attempt whose session or first turn could not start is answered `failed`
/// with its reason. A replay of the same `command_id` and body answers the
/// first attempt.
#[utoipa::path(
    post,
    path = "/api/workflows/{workflow}/versions/{version}/tasks/{task}/attempts",
    tag = "runs",
    params(
        ("workflow" = WorkflowId, Path, description = "The plan version"),
        ("version" = i64, Path, description = "Its version number"),
        ("task" = u32, Path, description = "The task's number"),
    ),
    request_body = StartAttempt,
    responses(
        (status = 201, body = Attempt),
        (status = 404, description = "no such plan version or task", body = ErrorBody),
        (
            status = 409,
            description = "Start refused, with the code a task's `start` answers: waiting, \
                           task_busy, overlap, not_git, dirty_scope, saved_clash, missing_input, \
                           input_unavailable, not_frozen, superseded, archived, bad_scope; \
                           no_executor_choice or command_conflict",
            body = RunRefusal,
        ),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn start(
    State(s): State<AppState>,
    Path((workflow, version, task)): TaskPath,
    Json(body): Json<StartAttempt>,
) -> Result<(StatusCode, Json<Attempt>), RunFailure> {
    let core = s.core.clone();
    let attempt = Transport::detached_as(async move {
        let (runs, command) = (core.runs(), body.command_id);
        let started = if body.without_saved {
            runs.start_without_saved(command, &workflow, version, task)
                .await
        } else {
            runs.start(command, &workflow, version, task).await
        };
        started.map_err(RunFailure::from)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(attempt)))
}

/// Marks the task done or not done; the tasks that need it wait for this.
#[utoipa::path(
    put,
    path = "/api/workflows/{workflow}/versions/{version}/tasks/{task}/done",
    tag = "runs",
    params(
        ("workflow" = WorkflowId, Path, description = "The plan version"),
        ("version" = i64, Path, description = "Its version number"),
        ("task" = u32, Path, description = "The task's number"),
    ),
    request_body = MarkDone,
    responses(
        (status = 200, body = TaskRun),
        (status = 404, description = "no such plan version or task", body = ErrorBody),
        (status = 409, description = "command_conflict, checks_not_passed (a check failed), \
                                      checks_not_confirmed (Shadows has not checked it yet) \
                                      or checks_proved_nothing (a check passed and shows \
                                      nothing of the work)",
         body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn mark_done(
    State(s): State<AppState>,
    Path((workflow, version, task)): TaskPath,
    Json(body): Json<MarkDone>,
) -> Result<Json<TaskRun>, RunFailure> {
    Ok(Json(
        s.core
            .runs()
            .mark_done(
                body.command_id,
                &workflow,
                version,
                task,
                body.done,
                body.reason,
            )
            .await?,
    ))
}

/// What a project recheck takes.
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct AskRecheck {
    /// The idempotency key: the same key and plan answer the first batch.
    command_id: String,
}

/// Reruns the checks of the project's done tasks, in the background. The plan's Planner is
/// told of the checks that now fail.
#[utoipa::path(
    post,
    path = "/api/workflows/{workflow}/recheck",
    tag = "runs",
    params(("workflow" = WorkflowId, Path, description = "A plan version of the project")),
    request_body = AskRecheck,
    responses(
        (status = 202, body = shadows_core::ProjectRecheck),
        (status = 404, description = "no such plan version", body = ErrorBody),
        (status = 409, description = "command_conflict", body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn recheck(
    State(s): State<AppState>,
    Path(workflow): Path<WorkflowId>,
    Json(body): Json<AskRecheck>,
) -> Result<(StatusCode, Json<shadows_core::ProjectRecheck>), RunFailure> {
    let started = s
        .core
        .runs()
        .recheck_project(body.command_id, &workflow, None)
        .await?;
    Ok((StatusCode::ACCEPTED, Json(started)))
}

/// The project's newest recheck batch: what began it, its times and its rows counted by
/// outcome; null when the project has had no recheck.
#[utoipa::path(
    get,
    path = "/api/workflows/{workflow}/recheck",
    tag = "runs",
    params(("workflow" = WorkflowId, Path, description = "A plan version of the project")),
    responses(
        (status = 200, body = Option<shadows_core::LastRecheck>),
        (status = 404, description = "no such plan version", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn last_recheck(
    State(s): State<AppState>,
    Path(workflow): Path<WorkflowId>,
) -> Result<Json<Option<shadows_core::LastRecheck>>, RunFailure> {
    Ok(Json(s.core.runs().last_recheck(&workflow).await?))
}

/// A recheck batch's rows in plan version, task and check order, each with its command,
/// outcome, times and stored output (none until the row finishes).
#[utoipa::path(
    get,
    path = "/api/rechecks/{recheck}",
    tag = "runs",
    params(("recheck" = String, Path, description = "The recheck batch")),
    responses(
        (status = 200, body = Vec<shadows_core::RecheckRow>),
        (status = 404, description = "no such recheck batch", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn recheck_rows(
    State(s): State<AppState>,
    Path(recheck): Path<String>,
) -> Result<Json<Vec<shadows_core::RecheckRow>>, RunFailure> {
    Ok(Json(s.core.runs().recheck_rows(&recheck).await?))
}

/// OpenAPI cannot type the frames of an event stream, so the document describes them here.
const RECHECK_OUTPUT_DESCRIPTION: &str = "Server-sent events of one recheck batch, live only: \
nothing is replayed after a reconnect but the running row's output so far. Each frame's `data:` \
is JSON.\n\n\
- `started` — `{task, attempt_id, check_id}`: a row began; its output starts empty.\n\
- `chunk` — `{task, attempt_id, check_id, text}`: text the row's check printed. On connect, \
the running row's `started` and its output so far come first.\n\
- `finished` — `{task, attempt_id, check_id, outcome}`: the row finished; read its stored \
output from GET /api/rechecks/{recheck}.\n\
- `lagged` — empty: this client fell behind and missed output.\n\
- `end` — `{}`: the batch finished, and the stream ends. A finished batch sends it at once.";

/// A recheck batch's output as its checks print it.
#[utoipa::path(
    get,
    path = "/api/rechecks/{recheck}/output",
    tag = "stream",
    params(("recheck" = String, Path, description = "The recheck batch")),
    responses(
        (status = 200, content_type = "text/event-stream", body = String,
         description = RECHECK_OUTPUT_DESCRIPTION),
        (status = 404, description = "no such recheck batch", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn recheck_output(
    State(s): State<AppState>,
    Path(recheck): Path<String>,
) -> Result<Sse<ReceiverStream<Result<Event, Infallible>>>, RunFailure> {
    let mut watch = s.core.runs().watch_recheck(&recheck).await?;
    let (tx, rx) = tokio::sync::mpsc::channel(1024);
    let mut shutdown = s.shutdown.clone();
    tokio::spawn(async move {
        loop {
            let output = tokio::select! {
                biased;
                _ = shutdown.wait_for(|stopping| *stopping) => return,
                output = watch.next() => output,
            };
            let Some(output) = output else { return };
            if tx.send(Ok(check_frame(output).legacy())).await.is_err() {
                return;
            }
        }
    });
    Ok(Sse::new(ReceiverStream::new(rx)))
}

pub(super) fn check_frame(output: RecheckOutput) -> crate::sse::WireFrame {
    match output {
        RecheckOutput::Started {
            task,
            attempt_id,
            check_id,
        } => crate::sse::WireFrame::default().event("started").data(
            serde_json::json!({
                "task": task, "attempt_id": attempt_id, "check_id": check_id
            })
            .to_string(),
        ),
        RecheckOutput::Chunk {
            task,
            attempt_id,
            check_id,
            text,
        } => crate::sse::WireFrame::default().event("chunk").data(
            serde_json::json!({
                "task": task, "attempt_id": attempt_id, "check_id": check_id, "text": text
            })
            .to_string(),
        ),
        RecheckOutput::Finished {
            task,
            attempt_id,
            check_id,
            outcome,
        } => crate::sse::WireFrame::default().event("finished").data(
            serde_json::json!({
                "task": task, "attempt_id": attempt_id, "check_id": check_id,
                "outcome": outcome
            })
            .to_string(),
        ),
        RecheckOutput::Lagged => crate::sse::WireFrame::default().event("lagged").data(""),
        RecheckOutput::End => crate::sse::WireFrame::default().event("end").data("{}"),
    }
}

/// Stops the attempt and answers once its turn's end is confirmed. An
/// attempt that already ended keeps its state.
#[utoipa::path(
    post,
    path = "/api/attempts/{id}/stop",
    tag = "runs",
    params(("id" = AttemptId, Path, description = "The attempt")),
    responses(
        (status = 200, body = Attempt),
        (status = 404, description = "no such attempt", body = ErrorBody),
        (status = 500, description = "the session could not be terminated", body = ErrorBody),
    )
)]
pub(super) async fn stop(
    State(s): State<AppState>,
    Path(attempt): Path<AttemptId>,
) -> Result<Json<Attempt>, RunFailure> {
    let core = s.core.clone();
    let attempt = Transport::detached_as(async move {
        core.runs().stop(&attempt).await.map_err(RunFailure::from)
    })
    .await?;
    Ok(Json(attempt))
}

/// Puts the files set aside from the attempt back in the project's folder, all of them or none.
/// Asked again once they are back, it answers the same.
#[utoipa::path(
    post,
    path = "/api/attempts/{id}/put-back",
    tag = "runs",
    params(("id" = AttemptId, Path, description = "The attempt that left the files")),
    responses(
        (status = 200, body = Attempt),
        (status = 404, description = "no such attempt", body = ErrorBody),
        (status = 409, description = "a file changed since (saved_clash), an attempt may write them \
                                      now (task_busy, overlap), or none lies aside (nothing_aside)",
         body = RunRefusal),
        (status = 500, description = "the files could not be put back", body = ErrorBody),
    )
)]
pub(super) async fn put_back(
    State(s): State<AppState>,
    Path(attempt): Path<AttemptId>,
) -> Result<Json<Attempt>, RunFailure> {
    let core = s.core.clone();
    let attempt = Transport::detached_as(async move {
        let back = core.runs().put_back_saved(&attempt).await;
        back.map_err(RunFailure::from)
    })
    .await?;
    Ok(Json(attempt))
}

/// Each file of the attempt's commit with its counts and patch; none before
/// it commits. A patch longer than 2,000 lines is cut with a marker.
#[utoipa::path(
    get,
    path = "/api/attempts/{id}/diff",
    tag = "runs",
    params(("id" = AttemptId, Path, description = "The attempt")),
    responses(
        (status = 200, body = Vec<FileDiff>),
        (status = 404, description = "no such attempt", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn diff(
    State(s): State<AppState>,
    Path(attempt): Path<AttemptId>,
) -> Result<Json<Vec<FileDiff>>, RunFailure> {
    Ok(Json(s.core.runs().diff(&attempt).await?))
}

/// Which file of an attempt's commit to read.
#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct FilePath {
    /// A path inside the task's writes, as the diff names it.
    path: String,
}

/// One file of the task as the attempt's commit holds it, changed by it or
/// not; text is null for a deleted or binary file, and cut is true when a
/// long file was shortened.
#[utoipa::path(
    get,
    path = "/api/attempts/{id}/files",
    tag = "runs",
    params(("id" = AttemptId, Path, description = "The attempt"), FilePath),
    responses(
        (status = 200, body = AttemptFile),
        (
            status = 404,
            description = "no such attempt, no commit yet, or no such file at its commit",
            body = ErrorBody,
        ),
        (status = 409, description = "outside_writes", body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn file(
    State(s): State<AppState>,
    Path(attempt): Path<AttemptId>,
    Query(query): Query<FilePath>,
) -> Result<Json<AttemptFile>, RunFailure> {
    Ok(Json(s.core.runs().file(&attempt, &query.path).await?))
}

/// The brief the attempt was given: the attempt and the task context saved
/// when it was admitted, unchanged by any later map or standards. An attempt
/// begun before briefs were saved is 409 `context_not_recorded`.
#[utoipa::path(
    get,
    path = "/api/attempts/{id}/brief",
    tag = "runs",
    params(("id" = AttemptId, Path, description = "The attempt")),
    responses(
        (status = 200, body = AttemptBrief),
        (status = 404, description = "no such attempt", body = ErrorBody),
        (status = 409, description = "context_not_recorded", body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn brief(
    State(s): State<AppState>,
    Path(attempt): Path<AttemptId>,
) -> Result<Json<AttemptBrief>, RunFailure> {
    Ok(Json(s.core.runs().brief(&attempt).await?))
}

/// The contract conflict the attempt's executor reported, with the attempt's
/// current state, whether it still holds its scope and whether the Planner's
/// notice was queued; null when it reported none.
#[utoipa::path(
    get,
    path = "/api/attempts/{id}/conflict",
    tag = "runs",
    params(("id" = AttemptId, Path, description = "The attempt")),
    responses(
        (status = 200, body = Option<TaskConflict>),
        (status = 404, description = "no such attempt", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn conflict(
    State(s): State<AppState>,
    Path(attempt): Path<AttemptId>,
) -> Result<Json<Option<TaskConflict>>, RunFailure> {
    Ok(Json(s.core.runs().conflict(&attempt).await?))
}

/// Files of one attempt, including its declared work and the source of each change.
#[utoipa::path(
    get,
    path = "/api/attempts/{id}/changes",
    tag = "runs",
    params(("id" = AttemptId, Path, description = "The attempt")),
    responses(
        (status = 200, body = AttemptChanges),
        (status = 404, description = "no such attempt", body = ErrorBody),
        (status = 409, description = "not_git", body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn changes(
    State(s): State<AppState>,
    Path(attempt): Path<AttemptId>,
) -> Result<Json<AttemptChanges>, RunFailure> {
    Ok(Json(s.core.runs().changes(&attempt).await?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct SplitCount {
    /// How many parts to propose; as many as fit when left out, at most the rule's `most`.
    count: Option<u32>,
}

/// How the task would divide by rule, for the person to adjust. It writes nothing.
#[utoipa::path(
    get, path = "/api/workflows/{workflow}/versions/{version}/tasks/{task}/split",
    tag = "runs",
    params(("workflow" = WorkflowId, Path), ("version" = i64, Path), ("task" = u32, Path),
        SplitCount),
    responses(
        (status = 200, body = shadows_core::SplitProposal),
        (status = 404, description = "no such plan version or task", body = ErrorBody),
        (status = 409, description = "split_refused", body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn propose_split(
    State(s): State<AppState>,
    Path((workflow, version, task)): TaskPath,
    Query(query): Query<SplitCount>,
) -> Result<Json<shadows_core::SplitProposal>, RunFailure> {
    let runs = s.core.runs();
    Ok(Json(
        runs.propose_split(&workflow, version, task, query.count)
            .await?,
    ))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SplitTask {
    command_id: String,
    parts: Vec<shadows_core::SplitPart>,
}

/// Divides the parts off a task of the approved version that nothing has begun. The task keeps
/// its number and what no part took, and closes after them.
#[utoipa::path(
    post, path = "/api/workflows/{workflow}/versions/{version}/tasks/{task}/split",
    tag = "runs",
    params(("workflow" = WorkflowId, Path), ("version" = i64, Path), ("task" = u32, Path)),
    request_body = SplitTask,
    responses(
        (status = 200, body = shadows_core::Plan),
        (status = 404, description = "no such plan version or task", body = ErrorBody),
        (status = 409, description = "split_refused, superseded or command_conflict",
         body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn split(
    State(s): State<AppState>,
    Path((workflow, version, task)): TaskPath,
    Json(body): Json<SplitTask>,
) -> Result<Json<shadows_core::Plan>, RunFailure> {
    let runs = s.core.runs();
    Ok(Json(
        runs.split_task(body.command_id, &workflow, version, task, body.parts)
            .await?,
    ))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SplitCommand {
    command_id: String,
}

/// Puts a divided task back together while none of its parts has begun.
#[utoipa::path(
    post, path = "/api/workflows/{workflow}/versions/{version}/tasks/{task}/split/undo",
    tag = "runs",
    params(("workflow" = WorkflowId, Path), ("version" = i64, Path), ("task" = u32, Path)),
    request_body = SplitCommand,
    responses(
        (status = 200, body = shadows_core::Plan),
        (status = 404, description = "no such plan version or task", body = ErrorBody),
        (status = 409, description = "split_refused, superseded or command_conflict",
         body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn unsplit(
    State(s): State<AppState>,
    Path((workflow, version, task)): TaskPath,
    Json(body): Json<SplitCommand>,
) -> Result<Json<shadows_core::Plan>, RunFailure> {
    let runs = s.core.runs();
    Ok(Json(
        runs.unsplit_task(body.command_id, &workflow, version, task)
            .await?,
    ))
}

/// Runs the checks a divided task kept again, once its parts are done. Asking while they run
/// or after the task is done changes nothing.
#[utoipa::path(
    post, path = "/api/workflows/{workflow}/versions/{version}/tasks/{task}/split/close",
    tag = "runs",
    params(("workflow" = WorkflowId, Path), ("version" = i64, Path), ("task" = u32, Path)),
    responses(
        (status = 200, body = TaskRun),
        (status = 404, description = "no such plan version or task", body = ErrorBody),
        (status = 409, description = "split_refused", body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn close_split(
    State(s): State<AppState>,
    Path((workflow, version, task)): TaskPath,
) -> Result<Json<TaskRun>, RunFailure> {
    let runs = s.core.runs();
    Ok(Json(runs.close_split(&workflow, version, task).await?))
}
