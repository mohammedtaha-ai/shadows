//! One job: the person's routes to what an AYLUL agent may read and what it remembers.
//!
//! No agent has a way here: what an agent reads of the projects it asks through `/mcp`.
use super::{AppState, Failure, failure::ErrorBody};
use axum::{
    Json,
    extract::{Path, State},
};
use shadows_core::{AgentMemory, AssistantTold, NoteOutcome, ProjectId, ReadableProjects};

/// The projects the agent may read; none until the person names one.
#[utoipa::path(get, path="/api/aylul/agents/{slug}/projects", tag="aylul",
    operation_id="agent_projects", params(("slug"=String,Path)),
    responses((status=200,body=ReadableProjects),(status=404,body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn projects(
    State(s): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<ReadableProjects>, Failure> {
    Ok(Json(s.core.agents().readable_projects(&slug).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct ReadableChoice {
    /// The idempotency key.
    command_id: String,
    /// The `revision` the choice was made over.
    expected_revision: i64,
    /// Every project it may read from now on.
    project_ids: Vec<ProjectId>,
}

/// Replaces the projects the agent may read. One taken away is gone from its next reading, in
/// an open conversation too.
#[utoipa::path(put, path="/api/aylul/agents/{slug}/projects", tag="aylul",
    operation_id="choose_agent_projects", params(("slug"=String,Path)),
    request_body=ReadableChoice,
    responses((status=200,body=ReadableProjects),
        (status=400,description="a project that is not there",body=ErrorBody),
        (status=404,description="no such agent",body=ErrorBody),
        (status=409,description="REVISION_CONFLICT or COMMAND_CONFLICT",body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn choose_projects(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    Json(b): Json<ReadableChoice>,
) -> Result<Json<ReadableProjects>, Failure> {
    let agents = s.core.agents();
    let choice =
        agents.choose_readable_projects(b.command_id, &slug, b.expected_revision, b.project_ids);
    Ok(Json(choice.await?))
}

/// What Shadows tells the agent each time a conversation with it opens.
#[utoipa::path(get, path="/api/aylul/agents/{slug}/told", tag="aylul",
    operation_id="agent_told", params(("slug"=String,Path)),
    responses((status=200,body=AssistantTold),(status=404,body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn told(
    State(s): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<AssistantTold>, Failure> {
    Ok(Json(s.core.harness().assistant_told(&slug).await?))
}

/// The notes the agent keeps in its own folder.
#[utoipa::path(get, path="/api/aylul/agents/{slug}/memory", tag="aylul",
    operation_id="agent_memory", params(("slug"=String,Path)),
    responses((status=200,body=AgentMemory),(status=404,body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn memory(
    State(s): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<AgentMemory>, Failure> {
    Ok(Json(s.core.agents().memory(&slug).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct NoteCorrection {
    /// The idempotency key.
    command_id: String,
    /// The note's `path`.
    path: String,
    /// The `hash` the note was read with.
    base: String,
    /// The whole text.
    text: String,
}

/// Puts the person's text in a note's place. When the note is not the one they read, nothing is
/// written and the answer carries what is there.
#[utoipa::path(put, path="/api/aylul/agents/{slug}/memory/note", tag="aylul",
    operation_id="correct_agent_note", params(("slug"=String,Path)),
    request_body=NoteCorrection,
    responses((status=200,body=NoteOutcome),
        (status=400,description="not one of the agent's notes",body=ErrorBody),
        (status=404,description="no such agent",body=ErrorBody),
        (status=409,description="COMMAND_CONFLICT",body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn correct_note(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    Json(b): Json<NoteCorrection>,
) -> Result<Json<NoteOutcome>, Failure> {
    let agents = s.core.agents();
    let corrected = agents.correct_note(b.command_id, &slug, b.path, b.base, b.text);
    Ok(Json(corrected.await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct NoteForgetting {
    /// The idempotency key.
    command_id: String,
    /// The note's `path`.
    path: String,
    /// The `hash` the note was read with; null for one whose text could not be shown.
    #[schema(required)]
    base: Option<String>,
}

/// Removes a note from the agent's folder, with the lines of its index that lead to it.
#[utoipa::path(post, path="/api/aylul/agents/{slug}/memory/forget", tag="aylul",
    operation_id="forget_agent_note", params(("slug"=String,Path)),
    request_body=NoteForgetting,
    responses((status=200,body=NoteOutcome),
        (status=400,description="not one of the agent's notes",body=ErrorBody),
        (status=404,description="no such agent",body=ErrorBody),
        (status=409,description="COMMAND_CONFLICT",body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn forget_note(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    Json(b): Json<NoteForgetting>,
) -> Result<Json<NoteOutcome>, Failure> {
    let forgotten = (s.core.agents()).forget_note(b.command_id, &slug, b.path, b.base);
    Ok(Json(forgotten.await?))
}
