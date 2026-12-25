//! One job: the routes over the branch a plan works on — what it holds, what the person can
//! do with it, and what a project does with its plans' branches. A refusal is 409 with Runs'
//! own `code` and `reason`.

use axum::Json;
use axum::extract::{Path, State};

use super::AppState;
use super::failure::{ErrorBody, RunFailure, RunRefusal};
use super::transport::Transport;
use shadows_core::{
    BranchAct, PlanBranch, PlanChoices, ProjectBranches, ProjectBranching, ProjectId, WorkflowId,
};

/// The plan's branch: where its work is or will be, what it changed, and what the person can do
/// now. Follow `PlanBranchChanged` on the project's events.
#[utoipa::path(
    get, path = "/api/workflows/{workflow}/branch", tag = "runs",
    params(("workflow" = WorkflowId, Path, description = "A version of the plan")),
    responses(
        (status = 200, body = PlanBranch),
        (status = 404, description = "no such plan version", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn plan_branch(
    State(s): State<AppState>,
    Path(workflow): Path<WorkflowId>,
) -> Result<Json<PlanBranch>, RunFailure> {
    Ok(Json(s.core.runs().plan_branch(&workflow).await?))
}

/// Saves what was chosen for the plan's branch, whole.
#[utoipa::path(
    put, path = "/api/workflows/{workflow}/branch", tag = "runs",
    operation_id = "choose_plan_branch",
    params(("workflow" = WorkflowId, Path, description = "A version of the plan")),
    request_body = PlanChoices,
    responses(
        (status = 200, body = PlanBranch),
        (status = 404, description = "no such plan version", body = ErrorBody),
        (status = 409, description = "branch_refused", body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn choose(
    State(s): State<AppState>,
    Path(workflow): Path<WorkflowId>,
    Json(body): Json<PlanChoices>,
) -> Result<Json<PlanBranch>, RunFailure> {
    Ok(Json(
        s.core.runs().set_plan_branching(&workflow, body).await?,
    ))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct ActOnBranch {
    /// The idempotency key: the same key and body answer the branch as it stands.
    command_id: String,
    act: BranchAct,
    /// The task whose own branch is meant; without it the plan's.
    #[serde(default)]
    task: Option<u32>,
}

/// Merges the branch, brings its base in, or sets it aside. A merge goes on in the background:
/// the answer's state is `merging` until it ends.
#[utoipa::path(
    post, path = "/api/workflows/{workflow}/branch/act", tag = "runs",
    operation_id = "act_on_plan_branch",
    params(("workflow" = WorkflowId, Path, description = "A version of the plan")),
    request_body = ActOnBranch,
    responses(
        (status = 200, body = PlanBranch),
        (status = 404, description = "no such plan version", body = ErrorBody),
        (status = 409, description = "branch_refused, command_conflict", body = RunRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn act(
    State(s): State<AppState>,
    Path(workflow): Path<WorkflowId>,
    Json(body): Json<ActOnBranch>,
) -> Result<Json<PlanBranch>, RunFailure> {
    let answered = Transport::detached_as(async move {
        s.core
            .runs()
            .act_on_branch(body.command_id, &workflow, body.task, body.act)
            .await
            .map_err(RunFailure::from)
    });
    Ok(Json(answered.await?))
}

/// What the project does with its plans' work, and the branches they have open.
#[utoipa::path(
    get, path = "/api/projects/{id}/branches", tag = "runs",
    params(("id" = ProjectId, Path)),
    responses(
        (status = 200, body = ProjectBranches),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn project_branches(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<ProjectBranches>, RunFailure> {
    Ok(Json(s.core.runs().project_branches(&project).await?))
}

/// Saves what the project does with its plans' work. Plans that began keep their way.
#[utoipa::path(
    put, path = "/api/projects/{id}/branches", tag = "runs",
    operation_id = "set_project_branches",
    params(("id" = ProjectId, Path)),
    request_body = ProjectBranching,
    responses(
        (status = 200, body = ProjectBranches),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn set_project(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(body): Json<ProjectBranching>,
) -> Result<Json<ProjectBranches>, RunFailure> {
    Ok(Json(
        s.core.runs().set_project_branching(&project, body).await?,
    ))
}
