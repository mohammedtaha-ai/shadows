//! Why a workspace command was refused.
use codebase::CodebaseError;
use core_db::StorageError;
use core_projects::ProjectsError;

use crate::git::GitError;
use crate::model::{WorkspaceId, WorkspaceState};

#[derive(Debug, thiserror::Error)]
pub enum WorkspacesError {
    #[error("the project's folder is not a Git repository, so a work cannot have its own files")]
    NotGit,
    /// Each by its key and the settings file that names it.
    #[error(
        "the folder's own Git settings make Git start programs the person has not accepted, or \
         cannot be read: {}; nothing was started, and the project's permissions ask the person",
        files.join(", ")
    )]
    GitPrograms { files: Vec<String> },
    #[error("the repository has no commit yet; make the first one, then start again")]
    NoCommit,
    #[error("no branch is checked out in the project's folder; check one out, then try again")]
    NoBranch,
    #[error("the folder `{0}` is not there")]
    FolderGone(String),
    #[error("`{0}` is not the folder Shadows made for this work any more; it was left as it is")]
    NotOurFolder(String),
    #[error("a program has files of `{0}` open; close it, then delete again")]
    FolderInUse(String),
    #[error("the work's own folder could not be made: {0}")]
    CannotOpen(String),
    #[error("the results this work stands on change the same lines: {}", files.join(", "))]
    BaseConflict {
        /// The work that does not combine with those before it.
        work: WorkspaceId,
        files: Vec<String>,
    },
    #[error("the branch moved since this was prepared: {0}; prepare it again")]
    PrepareAgain(String),
    #[error("these works have no result to take yet: {}", ids(works))]
    NotReady { works: Vec<WorkspaceId> },
    #[error("this stands on works that were rejected or undone: {}", ids(works))]
    TakenOut { works: Vec<WorkspaceId> },
    #[error("other works stand on this one: {}", ids(works))]
    StoodOn { works: Vec<WorkspaceId> },
    #[error("the work is {}, so it cannot be {wanted}", found.as_str())]
    WrongState {
        found: WorkspaceState,
        wanted: &'static str,
    },
    #[error("`{0}` is not a commit of this work's branch")]
    UnknownResult(String),
    #[error("the result changes nothing")]
    EmptyResult,
    #[error("the work is not in your hands: take it over first")]
    NotTakenOver,
    #[error("the work's folder is not on its own branch `{0}`; switch it back, then try again")]
    OffBranch(String),
    #[error("the applied commit is not in the branch checked out now")]
    NotInBranch,
    #[error("the result came into the branch without Shadows; take it back with Git")]
    NotOurMerge,
    #[error("deleting this work would lose what Git does not keep: {}", files.join(", "))]
    NotKept { files: Vec<String> },
    #[error(
        "a step stopped half way and these files could not be put back yet, because a program \
         has them open or something else is in their place: {}; free them, then try again",
        files.join(", ")
    )]
    Unfinished { files: Vec<String> },
    #[error(
        "these files hold both the person's version and this work's, with git's marks between \
         them, since commit {commit}: {}; choose what stays in each and commit that",
        files.join(", ")
    )]
    ConflictMarkers {
        files: Vec<String>,
        /// The commit that brought the two together: a result comes after it.
        commit: String,
    },
    #[error(
        "the person's branch could not be brought into the work's folder: a program has these \
         files open there, or git ignores what is in their place: {}; free them, then try again",
        files.join(", ")
    )]
    InTheWay { files: Vec<String> },
    #[error("an agent writes in this work now; wait until it has ended, or stop it")]
    AgentAtWork { works: Vec<WorkspaceId> },
    #[error("direct is a permission for one task or one conversation, never a wider setting")]
    DirectIsPerWork,
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Git(String),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

fn ids(works: &[WorkspaceId]) -> String {
    works
        .iter()
        .map(WorkspaceId::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

impl WorkspacesError {
    /// The opaque id clients match on, never the text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotGit => "not_git",
            Self::NoCommit => "no_commit",
            Self::NoBranch => "no_branch",
            Self::FolderGone(_) => "folder_gone",
            Self::NotOurFolder(_) => "not_our_folder",
            Self::FolderInUse(_) => "folder_in_use",
            Self::CannotOpen(_) => "cannot_open",
            Self::BaseConflict { .. } => "base_conflict",
            Self::PrepareAgain(_) => "prepare_again",
            Self::NotReady { .. } => "not_ready",
            Self::TakenOut { .. } => "taken_out",
            Self::StoodOn { .. } => "stood_on",
            Self::WrongState { .. } => "wrong_state",
            Self::UnknownResult(_) => "unknown_result",
            Self::EmptyResult => "empty_result",
            Self::NotTakenOver => "not_taken_over",
            Self::OffBranch(_) => "off_branch",
            Self::NotInBranch => "not_in_branch",
            Self::NotOurMerge => "not_our_merge",
            Self::NotKept { .. } => "not_kept",
            Self::Unfinished { .. } => "unfinished",
            Self::ConflictMarkers { .. } => "conflict_markers",
            Self::InTheWay { .. } => "in_the_way",
            Self::AgentAtWork { .. } => "agent_at_work",
            Self::DirectIsPerWork => "direct_is_per_work",
            Self::Invalid(_) => "invalid",
            Self::GitPrograms { .. } => "git_programs_waiting",
            Self::Git(_) => "git",
            Self::Storage(_) => "storage",
        }
    }
}

impl WorkspacesError {
    /// The works a refusal names, so a client can show them or ask again with them.
    pub fn works(&self) -> &[WorkspaceId] {
        match self {
            Self::NotReady { works }
            | Self::TakenOut { works }
            | Self::StoodOn { works }
            | Self::AgentAtWork { works } => works,
            Self::BaseConflict { work, .. } => std::slice::from_ref(work),
            _ => &[],
        }
    }

    /// The files it names.
    pub fn files(&self) -> &[String] {
        match self {
            Self::BaseConflict { files, .. }
            | Self::NotKept { files }
            | Self::ConflictMarkers { files, .. }
            | Self::InTheWay { files }
            | Self::GitPrograms { files }
            | Self::Unfinished { files } => files,
            _ => &[],
        }
    }
}

impl From<GitError> for WorkspacesError {
    fn from(error: GitError) -> Self {
        match error {
            GitError::NotRepository => Self::NotGit,
            GitError::NoFolder(folder) => Self::FolderGone(folder),
            GitError::Programs(files) => Self::GitPrograms { files },
            other => Self::Git(other.to_string()),
        }
    }
}

impl From<CodebaseError> for WorkspacesError {
    fn from(error: CodebaseError) -> Self {
        match error {
            CodebaseError::Storage(error) => Self::Storage(error),
            CodebaseError::Projects(error) => error.into(),
            other => Self::Invalid(other.to_string()),
        }
    }
}

impl From<ProjectsError> for WorkspacesError {
    fn from(error: ProjectsError) -> Self {
        match error {
            ProjectsError::Storage(error) => Self::Storage(error),
            other => Self::Invalid(other.to_string()),
        }
    }
}

impl From<sqlx::Error> for WorkspacesError {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(error.into())
    }
}

impl From<serde_json::Error> for WorkspacesError {
    fn from(error: serde_json::Error) -> Self {
        Self::Storage(error.into())
    }
}
