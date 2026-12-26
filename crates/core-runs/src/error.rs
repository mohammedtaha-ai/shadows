//! Why a run command was refused.
use core_db::StorageError;
use core_plans::{TaskLabel, TaskParent};

use crate::model::{ClashReason, SavedClash};

#[derive(Debug, thiserror::Error)]
pub enum RunsError {
    #[error("choose an executor before starting the task")]
    NoExecutorChoice,
    #[error("executor setting not offered: {0}")]
    ExecutorNotOffered(String),
    #[error("{0}")]
    CatalogUnavailable(String),
    #[error("a message says something; it cannot be empty")]
    EmptyMessage,
    #[error(
        "{}'s agent is answering a message; send the addition after its reply",
        TaskLabel(*task)
    )]
    AgentAnswering { task: u32 },
    #[error(
        "checks did not pass {head}: {}; mark it done only with a reason",
        checks.join(", ")
    )]
    ChecksNotPassed { checks: Vec<String>, head: String },
    #[error(
        "Shadows has not checked this attempt yet: {}; wait for its report with task_wait, or \
         mark it done with a reason",
        checks.join(", ")
    )]
    ChecksNotConfirmed { checks: Vec<String> },
    #[error("the report's checks do not match the task's: {0}")]
    ReportedChecks(String),
    #[error("only an approved plan version can be run")]
    NotFrozen,
    #[error("a newer version of this plan exists")]
    Superseded,
    #[error("the plan is archived")]
    Archived,
    #[error("the task waits for {}", RunsError::named(tasks))]
    Waiting { tasks: Vec<TaskParent> },
    #[error("the task waits for a merge: {}", RunsError::unmerged(tasks))]
    /// Each task's title and the branch that holds its work.
    WaitsForMerge { tasks: Vec<(String, String)> },
    #[error(
        "the project's folder is on {branch}, another plan's branch, until that one is merged or \
         set aside"
    )]
    FolderTaken { branch: String },
    #[error(
        "the project's folder is on {now}, not on this plan's branch {branch}, and holds \
         uncommitted work: commit it or put it away, then start again"
    )]
    OffBranch { branch: String, now: String },
    #[error("the plan's branch could not be opened: {why}")]
    PlaceNotOpened { why: String },
    #[error("{0}")]
    BranchRefused(String),
    #[error("the merge is not finished: {why}; put it right and report again")]
    MergeNotFinished { why: String },
    #[error("the task already has an attempt that can still write")]
    TaskBusy,
    #[error("{} is running and may write the same files", TaskLabel(*task))]
    Overlap { task: u32 },
    #[error("the project folder is not a git repository")]
    NotGit,
    #[error("uncommitted changes inside the task's writes: {}", paths.join(", "))]
    DirtyScope { paths: Vec<String> },
    #[error(
        "files an earlier attempt of this task left cannot be put back: {}; clear them and start \
         again, or the person starts without them on the task page",
        RunsError::clashing(files)
    )]
    SavedClash { files: Vec<SavedClash> },
    #[error("the task's required files do not exist: {}", paths.join(", "))]
    MissingInput { paths: Vec<String> },
    #[error("the task's required files cannot be checked: {0}")]
    InputUnavailable(String),
    #[error("this attempt already reported its commit")]
    AlreadyCommitted,
    #[error(
        "`{commit}` is not a commit in this repository; commit your files, then report \
         the commit's full sha"
    )]
    UnknownCommit { commit: String },
    #[error(
        "commit {commit} is not on the branch checked out (not reachable from HEAD); commit \
         on the current branch, without switching it, and report again"
    )]
    NotOnBranch { commit: String },
    #[error(
        "commit {commit} was already on the branch when this attempt started; commit your \
         own work and report that commit"
    )]
    NotNew { commit: String },
    #[error(
        "the commit {commit} changes no file: commit only work; if nothing needs to change, \
         do not commit, and say why in your last message"
    )]
    EmptyCommit { commit: String },
    #[error(
        "the commit changes paths outside the task's writes: {}; take them out of the \
         commit and report again",
        paths.join(", ")
    )]
    OutsideWrites { paths: Vec<String> },
    #[error(
        "the commit adds or changes binary files: {}; take them out of the commit and \
         report again",
        paths.join(", ")
    )]
    BinaryFiles { paths: Vec<String> },
    #[error("{}", RunsError::structure(imports, asked))]
    BreaksStructure {
        /// Each import with both layers and what is allowed.
        imports: Vec<String>,
        /// The `file:line` of those the person was just asked about.
        asked: Vec<String>,
    },
    #[error("the project folder is already inside a git repository")]
    AlreadyGit,
    #[error("the project has no folder")]
    NoFolder,
    #[error("the folder's file listing is not complete yet; call project_git_init again")]
    NotListed,
    #[error("{} has no committed attempt waiting for your judgment", TaskLabel(*task))]
    NotAwaiting { task: u32 },
    #[error("an addition says what is missing or must be extended; it cannot be empty")]
    EmptyAddition,
    #[error(
        "{} had its 3 additions: it is stopped and goes back to the person; tell them \
         what is still missing; then call task_lessons with what stopped the work and what \
         the plan should have said",
        TaskLabel(*task)
    )]
    AdditionsSpent { task: u32 },
    #[error("{} has no record of a stop on the cap", TaskLabel(*task))]
    NoLesson { task: u32 },
    #[error("stopped_by and plan_should_have_said must both say something")]
    EmptyLesson,
    #[error("the command id was used for another request")]
    CommandConflict,
    #[error(
        "this attempt began before Shadows saved the context each attempt receives; its \
         context was not recorded and is not reconstructed"
    )]
    ContextNotRecorded,
    #[error("the question is not valid: {0}")]
    InvalidQuestion(String),
    #[error(
        "the answer would be larger than 64 KiB; ask about one symbol, output or use, or a \
         smaller page of consumers"
    )]
    QuestionTooLarge,
    #[error("the exception is not valid: {0}")]
    InvalidException(String),
    #[error("the conflict is not valid: {0}")]
    InvalidConflict(String),
    #[error(
        "this attempt already reported a contract conflict; stop work and end your turn, \
         the Planner decides what happens next"
    )]
    ContractConflict,
    #[error("{0}")]
    SplitRefused(String),
    #[error("not found")]
    NotFound,
    #[error("the task's writes are not valid patterns: {0}")]
    BadScope(String),
    #[error("{0}")]
    Unavailable(String),
    /// The grant's own refusal, which adapters translate as Grants' error.
    #[error(transparent)]
    Grants(#[from] core_grants::GrantsError),
    /// The code service's own refusal (a path, grant or project outside
    /// reach), which adapters translate as Codebase's error.
    #[error(transparent)]
    Code(#[from] codebase::CodebaseError),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

impl RunsError {
    /// The opaque id clients match on, never the text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::EmptyMessage => "empty_message",
            Self::AgentAnswering { .. } => "agent_answering",
            Self::ChecksNotPassed { .. } => "checks_not_passed",
            Self::ChecksNotConfirmed { .. } => "checks_not_confirmed",
            Self::ReportedChecks(_) => "reported_checks",
            Self::NotFrozen => "not_frozen",
            Self::Superseded => "superseded",
            Self::Archived => "archived",
            Self::Waiting { .. } => "waiting",
            Self::WaitsForMerge { .. } => "waits_for_merge",
            Self::FolderTaken { .. } => "folder_taken",
            Self::OffBranch { .. } => "off_branch",
            Self::PlaceNotOpened { .. } => "place_not_opened",
            Self::BranchRefused(_) => "branch_refused",
            Self::MergeNotFinished { .. } => "merge_not_finished",
            Self::TaskBusy => "task_busy",
            Self::Overlap { .. } => "overlap",
            Self::NotGit => "not_git",
            Self::DirtyScope { .. } => "dirty_scope",
            Self::SavedClash { .. } => "saved_clash",
            Self::MissingInput { .. } => "missing_input",
            Self::InputUnavailable(_) => "input_unavailable",
            Self::AlreadyCommitted => "already_committed",
            Self::UnknownCommit { .. } => "unknown_commit",
            Self::NotOnBranch { .. } => "not_on_branch",
            Self::NotNew { .. } => "not_new",
            Self::EmptyCommit { .. } => "empty_commit",
            Self::OutsideWrites { .. } => "outside_writes",
            Self::BinaryFiles { .. } => "binary_files",
            Self::BreaksStructure { .. } => "breaks_structure",
            Self::AlreadyGit => "already_git",
            Self::NoFolder => "no_folder",
            Self::NotListed => "not_listed",
            Self::NoExecutorChoice => "no_executor_choice",
            Self::ExecutorNotOffered(_) => "executor_not_offered",
            Self::CatalogUnavailable(_) => "catalog_unavailable",
            Self::NotAwaiting { .. } => "not_awaiting",
            Self::EmptyAddition => "empty_addition",
            Self::AdditionsSpent { .. } => "additions_spent",
            Self::NoLesson { .. } => "no_lesson",
            Self::EmptyLesson => "empty_lesson",
            Self::CommandConflict => "command_conflict",
            Self::ContextNotRecorded => "context_not_recorded",
            Self::InvalidQuestion(_) => "invalid_question",
            Self::QuestionTooLarge => "question_too_large",
            Self::InvalidException(_) => "invalid_exception",
            Self::InvalidConflict(_) => "invalid_conflict",
            Self::ContractConflict => "contract_conflict",
            Self::SplitRefused(_) => "split_refused",
            Self::NotFound => "not_found",
            Self::BadScope(_) => "bad_scope",
            Self::Unavailable(_) => "unavailable",
            Self::Grants(_) => "grant",
            Self::Code(_) => "code",
            Self::Storage(_) => "storage",
        }
    }

    /// Whether this is a reason Start does not run now, as opposed to a
    /// request that names nothing or a failure to read.
    pub fn refuses_start(&self) -> bool {
        matches!(
            self,
            Self::NotFrozen
                | Self::NoExecutorChoice
                | Self::Superseded
                | Self::Archived
                | Self::Waiting { .. }
                | Self::WaitsForMerge { .. }
                | Self::FolderTaken { .. }
                | Self::OffBranch { .. }
                | Self::TaskBusy
                | Self::Overlap { .. }
                | Self::NotGit
                | Self::DirtyScope { .. }
                | Self::SavedClash { .. }
                | Self::MissingInput { .. }
                | Self::InputUnavailable(_)
                | Self::BadScope(_)
        )
    }

    /// A division Plans refused, with its reasons as Plans says them.
    pub(crate) fn from_split(error: core_plans::PlansError) -> Self {
        use core_plans::PlansError;
        match error {
            PlansError::PlanInvalid(problems) => Self::SplitRefused(
                (problems.into_iter().map(|p| p.message))
                    .collect::<Vec<_>>()
                    .join("; "),
            ),
            PlansError::InvalidCommand(_) | PlansError::TaskNotInPlan(_) => {
                Self::SplitRefused(error.to_string())
            }
            other => Self::from_plans(other),
        }
    }

    /// A plan read that failed: an unknown version is not found, anything else
    /// is unavailable.
    pub(crate) fn from_plans(error: core_plans::PlansError) -> Self {
        match error {
            core_plans::PlansError::Storage(StorageError::NotFound(_)) => Self::NotFound,
            other => Self::Unavailable(other.to_string()),
        }
    }

    /// The imports that break the structure and the two ways on, as an executor acts
    /// on them.
    fn structure(imports: &[String], asked: &[String]) -> String {
        let mut said = format!(
            "the commit breaks the project's structure: {}. Reach what you need through a \
             layer that may, inside your writes; commit the fix and report that commit. If \
             the task cannot be built otherwise, call structure_exception_ask with the path, \
             the layer and why, then report again: the person decides",
            imports.join("; ")
        );
        if !asked.is_empty() {
            said.push_str(&format!(
                ". Shadows has now asked the person about {}: report this commit again and it \
                 is accepted while they decide",
                asked.join(", ")
            ));
        }
        said
    }

    /// Each path with what stops its return, as a person reads them.
    fn clashing(files: &[SavedClash]) -> String {
        files
            .iter()
            .map(|file| {
                let why = match file.why {
                    ClashReason::Changed => "uncommitted changes in the folder",
                    ClashReason::Committed => "committed since",
                    ClashReason::OutsideWrites => "outside the task's writes",
                };
                format!("{} ({why})", file.path)
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn unmerged(tasks: &[(String, String)]) -> String {
        (tasks.iter())
            .map(|(task, branch)| format!("“{task}” is done on the branch {branch}"))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// `T1, plan … T2`: the tasks a refusal names, as a person reads them.
    fn named(tasks: &[TaskParent]) -> String {
        tasks
            .iter()
            .map(TaskParent::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl From<core_plans::ExecutionRefusal> for RunsError {
    fn from(refusal: core_plans::ExecutionRefusal) -> Self {
        match refusal {
            core_plans::ExecutionRefusal::Archived => Self::Archived,
            core_plans::ExecutionRefusal::NotFrozen => Self::NotFrozen,
            core_plans::ExecutionRefusal::Superseded => Self::Superseded,
        }
    }
}

impl From<sqlx::Error> for RunsError {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(error.into())
    }
}

impl From<serde_json::Error> for RunsError {
    fn from(error: serde_json::Error) -> Self {
        Self::Storage(error.into())
    }
}
