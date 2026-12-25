//! One job: the routes of the person's own editor: one file of a project opened, saved and
//! compared with the last commit, and where the project's folder stands in git.
//!
//! Every answer the disk or git can give is a 200 that says what it is; a refusal is only for a
//! path no editor may name. An agent has no way here: these ask as the person.

use axum::Json;
use axum::extract::{Path, Query, State};

use super::failure::ErrorBody;
use super::{AppState, Failure};
use shadows_core::{
    Asker, FileDifference, FileSave, FolderGit, ProjectFile, ProjectId, SaveOutcome,
};

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct FileQuery {
    /// Relative to the project's folder, with '/'.
    path: String,
}

/// One file of the project as an editor opens it: its text and the `hash` a save names, or what
/// stands there instead. A file whose name says it holds secrets is not opened.
#[utoipa::path(
    get,
    path = "/api/projects/{id}/code/file",
    tag = "code",
    operation_id = "project_file",
    params(("id" = ProjectId, Path, description = "The project"), FileQuery),
    responses(
        (status = 200, body = ProjectFile),
        (status = 404, description = "INVALID_COMMAND: no such project", body = ErrorBody),
        (
            status = 422,
            description = "INVALID_COMMAND: a path outside the project, under .git or through a link",
            body = ErrorBody,
        ),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn file(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Query(q): Query<FileQuery>,
) -> Result<Json<ProjectFile>, Failure> {
    Ok(Json(s.core.codebase().file(&project, &q.path).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SaveFile {
    /// The idempotency key.
    command_id: String,
    /// Relative to the project's folder, with '/'.
    path: String,
    /// The `hash` the file was opened with; null makes a new file.
    #[schema(required)]
    base: Option<String>,
    /// The whole text, every line ending as `\n`; the file's own line endings stay.
    text: String,
}

/// Saves the text the person edited. When the disk holds another file than the one opened,
/// nothing is written and the answer carries what is there.
#[utoipa::path(
    put,
    path = "/api/projects/{id}/code/file",
    tag = "code",
    operation_id = "save_project_file",
    params(("id" = ProjectId, Path, description = "The project")),
    request_body = SaveFile,
    responses(
        (
            status = 200,
            description = "Saved, changed on disk, or not saved with the reason; or the replay \
                           of the same command",
            body = SaveOutcome,
        ),
        (status = 404, description = "INVALID_COMMAND: no such project", body = ErrorBody),
        (status = 409, description = "COMMAND_CONFLICT", body = ErrorBody),
        (
            status = 422,
            description = "INVALID_COMMAND: a path outside the project, under .git or through a link",
            body = ErrorBody,
        ),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn save_file(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Json(body): Json<SaveFile>,
) -> Result<Json<SaveOutcome>, Failure> {
    let save = FileSave {
        path: body.path,
        base: body.base,
        text: body.text,
    };
    let asker = Asker::Person(&project);
    let code = s.core.codebase();
    Ok(Json(code.save_file(body.command_id, asker, save).await?))
}

/// How one file differs from the last commit, whether git was told of the change or not.
#[utoipa::path(
    get,
    path = "/api/projects/{id}/code/difference",
    tag = "code",
    operation_id = "project_file_difference",
    params(("id" = ProjectId, Path, description = "The project"), FileQuery),
    responses(
        (status = 200, body = FileDifference),
        (status = 404, description = "INVALID_COMMAND: no such project", body = ErrorBody),
        (
            status = 422,
            description = "INVALID_COMMAND: a path outside the project, under .git or through a link",
            body = ErrorBody,
        ),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn difference(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Query(q): Query<FileQuery>,
) -> Result<Json<FileDifference>, Failure> {
    let code = s.core.codebase();
    Ok(Json(code.file_difference(&project, &q.path).await?))
}

/// Where the project's folder stands in git: its branch, how far it is from the branch it
/// follows as last fetched, a step under way, and the files not committed. Nothing is fetched.
#[utoipa::path(
    get,
    path = "/api/projects/{id}/code/git",
    tag = "code",
    operation_id = "project_folder_git",
    params(("id" = ProjectId, Path, description = "The project")),
    responses(
        (status = 200, body = FolderGit),
        (status = 404, description = "INVALID_COMMAND: no such project", body = ErrorBody),
        (status = 500, description = "STORAGE_UNAVAILABLE", body = ErrorBody),
    )
)]
pub(super) async fn folder_git(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
) -> Result<Json<FolderGit>, Failure> {
    Ok(Json(s.core.codebase().folder_git(&project).await?))
}
