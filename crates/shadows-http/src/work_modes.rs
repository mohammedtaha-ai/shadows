//! One job: the person's routes over where a project's agents write: the modes, the policy, the
//! copied files, and the permissions to write in the person's own folder.
//!
//! Only the person has these: no tool of an agent sets a mode or gives a permission.

use axum::Json;
use axum::extract::{Path, Query, State};

use super::AppState;
use super::failure::{ErrorBody, WorkFailure, WorkRefusal};
use shadows_core::ProjectId;
use shadows_core::workspaces::{
    AgentRole, DirectGrant, DirectRequest, GrantId, Mode, ModeScope, Policy, WorkModes, WorkOwner,
};

/// Where the project's agents write now, where that comes from, and everything the person set.
#[utoipa::path(
    get, path = "/api/projects/{id}/work-modes", tag = "works", operation_id = "work_modes",
    params(("id" = ProjectId, Path, description = "The project")),
    responses(
        (status = 200, body = WorkModes),
        (status = 404, description = "no such project", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn modes(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<WorkModes>, WorkFailure> {
    Ok(Json(s.core.workspaces().modes(&project).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SetWorkMode {
    /// The idempotency key.
    command_id: String,
    /// Null sets it for the whole project.
    #[schema(required)]
    role: Option<AgentRole>,
    /// Null takes the setting away, so that the next wider one counts.
    #[schema(required)]
    mode: Option<Mode>,
}

/// Sets the mode the next works start in. A work that is running keeps its own.
#[utoipa::path(
    put, path = "/api/projects/{id}/work-modes", tag = "works", operation_id = "set_work_mode",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = SetWorkMode,
    responses(
        (status = 200, body = WorkModes),
        (status = 404, description = "no such project", body = ErrorBody),
        (status = 409, description = "direct_is_per_work; an `ErrorBody` when it is \
                                      COMMAND_CONFLICT", body = WorkRefusal),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn set_mode(
    State(s): State<AppState>,
    Path(project_id): Path<ProjectId>,
    Json(body): Json<SetWorkMode>,
) -> Result<Json<WorkModes>, WorkFailure> {
    let (works, project) = (s.core.workspaces(), project_id.clone());
    let scope = match body.role {
        Some(role) => ModeScope::Role { project_id, role },
        None => ModeScope::Project { project_id },
    };
    works.set_mode(body.command_id, scope, body.mode).await?;
    Ok(Json(works.modes(&project).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SetWorkPolicy {
    /// The idempotency key.
    command_id: String,
    /// Null takes the policy away.
    #[schema(required)]
    policy: Option<Policy>,
}

/// Saves what may enter the person's branch without them.
#[utoipa::path(
    put, path = "/api/projects/{id}/work-policy", tag = "works", operation_id = "set_work_policy",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = SetWorkPolicy,
    responses(
        (status = 200, body = WorkModes),
        (status = 404, description = "no such project", body = ErrorBody),
        (status = 409, description = "COMMAND_CONFLICT", body = ErrorBody),
        (
            status = 422,
            description = "INVALID_COMMAND: a pattern that cannot be read",
            body = ErrorBody,
        ),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn set_policy(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(body): Json<SetWorkPolicy>,
) -> Result<Json<WorkModes>, WorkFailure> {
    let works = s.core.workspaces();
    let set = works.set_policy(body.command_id, &project, body.policy);
    set.await?;
    Ok(Json(works.modes(&project).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SetWorkCopies {
    /// The idempotency key.
    command_id: String,
    /// The whole list: files and folders Git ignores, such as `.env`, by path in the project.
    copies: Vec<String>,
}

/// Saves which ignored files a new work gets a copy of.
#[utoipa::path(
    put, path = "/api/projects/{id}/work-copies", tag = "works", operation_id = "set_work_copies",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = SetWorkCopies,
    responses(
        (status = 200, body = WorkModes),
        (status = 404, description = "no such project", body = ErrorBody),
        (status = 409, description = "COMMAND_CONFLICT", body = ErrorBody),
        (
            status = 422,
            description = "INVALID_COMMAND: a path outside the project",
            body = ErrorBody,
        ),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn set_copies(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(body): Json<SetWorkCopies>,
) -> Result<Json<WorkModes>, WorkFailure> {
    let works = s.core.workspaces();
    let set = works.set_carry(body.command_id, &project, body.copies);
    set.await?;
    Ok(Json(works.modes(&project).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct GrantDirect {
    /// The idempotency key.
    command_id: String,
    /// The one task or conversation it is for.
    owner: WorkOwner,
    /// The agent, as the person sees it named.
    agent: String,
    /// Patterns from the project's folder: `*` stops at `/`, `**` crosses it.
    paths: Vec<String>,
    /// RFC 3339; null ends it with the work.
    #[schema(required)]
    ends_at: Option<String>,
}

/// The person lets one agent write in their own folder, in one work, from its next start.
#[utoipa::path(
    post, path = "/api/projects/{id}/direct-grants", tag = "works", operation_id = "grant_direct",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = GrantDirect,
    responses(
        (status = 200, body = DirectGrant),
        (status = 404, description = "no such project", body = ErrorBody),
        (status = 409, description = "COMMAND_CONFLICT", body = ErrorBody),
        (
            status = 422,
            description = "INVALID_COMMAND: no agent or paths, or already over",
            body = ErrorBody,
        ),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn grant_direct(
    State(s): State<AppState>,
    Path(project_id): Path<ProjectId>,
    Json(body): Json<GrantDirect>,
) -> Result<Json<DirectGrant>, WorkFailure> {
    let request = DirectRequest {
        project_id,
        owner: body.owner,
        agent: body.agent,
        paths: body.paths,
        ends_at: body.ends_at,
    };
    let granted = s.core.workspaces().grant_direct(body.command_id, request);
    Ok(Json(granted.await?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct Withdraw {
    /// The idempotency key.
    command_id: String,
}

/// Ends the permission now.
#[utoipa::path(
    delete, path = "/api/direct-grants/{grant}", tag = "works", operation_id = "withdraw_direct",
    params(("grant" = GrantId, Path, description = "The permission"), Withdraw),
    responses(
        (status = 200, description = "The permission, with when it ended", body = DirectGrant),
        (status = 404, description = "no such permission", body = ErrorBody),
        (status = 409, description = "COMMAND_CONFLICT", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn withdraw(
    State(s): State<AppState>,
    Path(grant): Path<GrantId>,
    Query(q): Query<Withdraw>,
) -> Result<Json<DirectGrant>, WorkFailure> {
    let withdrawn = s.core.workspaces().withdraw(q.command_id, &grant);
    Ok(Json(withdrawn.await?))
}
