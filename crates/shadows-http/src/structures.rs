//! Structure library HTTP translation, and the structure a project uses.
use super::{AppState, Failure, failure::ErrorBody};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::header,
    response::IntoResponse,
};
use shadows_core::{
    MapMisfit, ProjectId, ProjectStructure, Structure, StructureChange, StructureChoice,
    StructureCreate, StructureProposal, StructureSave, StructureSummary, Violation,
};

/// A write's body: the command's id beside what it writes.
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct Command<T> {
    command_id: String,
    #[serde(flatten)]
    body: T,
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct Version {
    /// The latest when left out.
    number: Option<i64>,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct StructureImport {
    command_id: String,
    yaml: String,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct ProposalAnswer {
    command_id: String,
}

/// The structure a project uses, and where its map does not fit it.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct ProjectStructureView {
    #[serde(flatten)]
    structure: ProjectStructure,
    misfits: Vec<MapMisfit>,
    violations: ViolationCount,
    /// Work has begun: the structure may be added to, not swapped for another.
    settled: bool,
}

/// A proposed structure, and what the project's code already breaks of it.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct StructureProposalView {
    #[serde(flatten)]
    proposal: StructureProposal,
    /// Read at the places the map has now; null where it places none of its layers.
    #[schema(required)]
    breaks: Option<Vec<Violation>>,
}

/// How much of the project's code goes against its structure, those the person allowed left out.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct ViolationCount {
    count: u32,
    checked_at: String,
}

impl ProjectStructureView {
    async fn of(
        s: &AppState,
        project: &ProjectId,
        structure: ProjectStructure,
    ) -> Result<Self, Failure> {
        let found = s.core.code_record().violations(project).await?;
        Ok(Self {
            structure,
            settled: s.core.runs().structure_settled(project).await?,
            misfits: s.core.design().map_misfits(project).await?,
            violations: ViolationCount {
                count: found.count,
                checked_at: found.checked_at,
            },
        })
    }
}

#[utoipa::path(get, path = "/api/structures", tag = "structures",
    responses((status = 200, body = Vec<StructureSummary>), (status = 500, body = ErrorBody)))]
pub(super) async fn structures(
    State(s): State<AppState>,
) -> Result<Json<Vec<StructureSummary>>, Failure> {
    Ok(Json(s.core.standards().structures().await?))
}

#[utoipa::path(post, path = "/api/structures", tag = "structures",
    request_body = Command<StructureCreate>,
    responses((status = 200, body = Structure), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn create_structure(
    State(s): State<AppState>,
    Json(command): Json<Command<StructureCreate>>,
) -> Result<Json<Structure>, Failure> {
    let standards = s.core.standards();
    Ok(Json(
        standards
            .create_structure(command.command_id, command.body)
            .await?,
    ))
}

#[utoipa::path(get, path = "/api/structures/{id}", tag = "structures",
    params(("id" = String, Path), Version),
    responses((status = 200, body = Structure), (status = 404, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn structure(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Query(version): Query<Version>,
) -> Result<Json<Structure>, Failure> {
    let standards = s.core.standards();
    Ok(Json(standards.structure(&id, version.number).await?))
}

#[utoipa::path(put, path = "/api/structures/{id}", tag = "structures",
    params(("id" = String, Path)), request_body = Command<StructureChange>,
    responses((status = 200, body = Structure), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn change_structure(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Json(command): Json<Command<StructureChange>>,
) -> Result<Json<Structure>, Failure> {
    let standards = s.core.standards();
    Ok(Json(
        standards
            .change_structure(command.command_id, &id, command.body)
            .await?,
    ))
}

/// Saves the next version. A structure that ships with Shadows is not changed: the answer is
/// the copy that carries the change, with its own id.
#[utoipa::path(post, path = "/api/structures/{id}/versions", tag = "structures",
    params(("id" = String, Path)), request_body = Command<StructureSave>,
    responses((status = 200, body = Structure), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn save_structure_version(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Json(command): Json<Command<StructureSave>>,
) -> Result<Json<Structure>, Failure> {
    let standards = s.core.standards();
    Ok(Json(
        standards
            .save_structure_version(command.command_id, &id, command.body)
            .await?,
    ))
}

#[utoipa::path(get, path = "/api/structures/{id}/export", tag = "structures",
    params(("id" = String, Path), Version),
    responses((status = 200, body = String, content_type = "application/yaml"),
        (status = 404, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn export_structure(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Query(version): Query<Version>,
) -> Result<impl IntoResponse, Failure> {
    let (_, yaml) = s
        .core
        .standards()
        .export_structure(&id, version.number)
        .await?;
    let headers = [
        (header::CONTENT_TYPE, "application/yaml; charset=utf-8"),
        (
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"structure.yaml\"",
        ),
    ];
    Ok((headers, yaml))
}

#[utoipa::path(post, path = "/api/structures/import", tag = "structures",
    request_body = StructureImport,
    responses((status = 200, body = Structure), (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn import_structure(
    State(s): State<AppState>,
    Json(body): Json<StructureImport>,
) -> Result<Json<Structure>, Failure> {
    let standards = s.core.standards();
    Ok(Json(
        standards
            .import_structure(body.command_id, &body.yaml)
            .await?,
    ))
}

#[utoipa::path(get, path = "/api/projects/{id}/structure", tag = "structures",
    params(("id" = ProjectId, Path)),
    responses((status = 200, body = ProjectStructureView), (status = 404, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn project_structure(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<ProjectStructureView>, Failure> {
    let structure = s.core.standards().project_structure(&project).await?;
    Ok(Json(
        ProjectStructureView::of(&s, &project, structure).await?,
    ))
}

#[utoipa::path(put, path = "/api/projects/{id}/structure", tag = "structures",
    params(("id" = ProjectId, Path)), request_body = Command<StructureChoice>,
    responses((status = 200, body = ProjectStructureView), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn choose_project_structure(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(command): Json<Command<StructureChoice>>,
) -> Result<Json<ProjectStructureView>, Failure> {
    let standards = s.core.standards();
    let settled = s.core.runs().structure_settled(&project).await?;
    let structure = standards
        .choose_structure(command.command_id, &project, command.body, settled)
        .await?;
    Ok(Json(
        ProjectStructureView::of(&s, &project, structure).await?,
    ))
}

#[utoipa::path(get, path = "/api/projects/{id}/structure/proposals", tag = "structures",
    params(("id" = ProjectId, Path)),
    responses((status = 200, body = Vec<StructureProposal>), (status = 404, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn structure_proposals(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<Vec<StructureProposal>>, Failure> {
    let standards = s.core.standards();
    Ok(Json(standards.structure_proposals(&project).await?))
}

#[utoipa::path(get, path = "/api/projects/{id}/structure/proposals/{proposal_id}",
    tag = "structures", params(("id" = ProjectId, Path), ("proposal_id" = String, Path)),
    responses((status = 200, body = StructureProposalView), (status = 404, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn structure_proposal(
    State(s): State<AppState>,
    Path((project, id)): Path<(ProjectId, String)>,
) -> Result<Json<StructureProposalView>, Failure> {
    let proposal = s.core.standards().structure_proposal(&project, &id).await?;
    let record = s.core.code_record();
    let breaks = record.violations_under(&project, &proposal.content).await?;
    Ok(Json(StructureProposalView { proposal, breaks }))
}

#[utoipa::path(post, path = "/api/projects/{id}/structure/proposals/{proposal_id}/approve",
    tag = "structures", params(("id" = ProjectId, Path), ("proposal_id" = String, Path)),
    request_body = ProposalAnswer,
    responses((status = 200, body = StructureProposal), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn approve_structure_proposal(
    State(s): State<AppState>,
    Path((project, id)): Path<(ProjectId, String)>,
    Json(body): Json<ProposalAnswer>,
) -> Result<Json<StructureProposal>, Failure> {
    let standards = s.core.standards();
    let settled = s.core.runs().structure_settled(&project).await?;
    Ok(Json(
        standards
            .approve_structure_proposal(body.command_id, &project, &id, settled)
            .await?,
    ))
}

#[utoipa::path(post, path = "/api/projects/{id}/structure/proposals/{proposal_id}/decline",
    tag = "structures", params(("id" = ProjectId, Path), ("proposal_id" = String, Path)),
    request_body = ProposalAnswer,
    responses((status = 200, body = StructureProposal), (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody), (status = 422, body = ErrorBody),
        (status = 500, body = ErrorBody)))]
pub(super) async fn decline_structure_proposal(
    State(s): State<AppState>,
    Path((project, id)): Path<(ProjectId, String)>,
    Json(body): Json<ProposalAnswer>,
) -> Result<Json<StructureProposal>, Failure> {
    let standards = s.core.standards();
    Ok(Json(
        standards
            .decline_structure_proposal(body.command_id, &project, &id)
            .await?,
    ))
}
