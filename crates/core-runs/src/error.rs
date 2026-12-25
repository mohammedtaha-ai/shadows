//! Why a run command was refused.
use core_db::StorageError;
use core_plans::{TaskLabel, TaskParent};

use crate::model::{ClashReason, HeldBy, HeldWhy, SavedClash};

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
    #[error("{}'s agent is answering a message; send the addition after its reply", TaskLabel(*task))]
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
    #[error(
        "nothing shows that this work does what it should: {} ended well and proved nothing; mark \
         it done only with a reason",
        checks.join(", ")
    )]
    ChecksProvedNothing { checks: Vec<String> },
    #[error(
        "{} has no commit an attempt reported; mark it done only with a reason",
        TaskLabel(*task)
    )]
    NothingCommitted { task: u32 },
    #[error("the report's checks do not match the task's: {0}")]
    ReportedChecks(String),
    #[error(
        "say what you did not verify: call again with not_verified, one short line for each \
         thing you did not check, or an empty list when you checked everything"
    )]
    NotVerifiedMissing,
    #[error("only an approved plan version can be run")]
    NotFrozen,
    #[error("a newer version of this plan exists")]
    Superseded,
    #[error("the plan is archived")]
    Archived,
    #[error("the task waits for {}", RunsError::named(tasks))]
    Waiting { tasks: Vec<TaskParent> },
    #[error("{}", RunsError::busy(by))]
    TaskBusy { by: HeldBy },
    #[error("{}", RunsError::met(by, *other_plan))]
    Overlap { by: HeldBy, other_plan: bool },
    #[error("the project folder is not a git repository")]
    NotGit,
    #[error("uncommitted changes inside the task's writes: {}", paths.join(", "))]
    DirtyScope { paths: Vec<String> },
    #[error(
        "files an earlier attempt of this task left cannot be put back: {}; clear them and try \
         again, or the person starts without them on the task page",
        RunsError::clashing(files)
    )]
    SavedClash { files: Vec<SavedClash> },
    #[error("no file of this attempt lies aside: it left none, or a later attempt has them")]
    NothingAside,
    #[error("the task's required files do not exist: {}", paths.join(", "))]
    MissingInput { paths: Vec<String> },
    #[error(
        "the task requires files that are in the project's folder only as uncommitted work, so \
         an agent in a folder of its own would not have them: {}; commit them, then start again",
        paths.join(", ")
    )]
    UncommittedInput { paths: Vec<String> },
    #[error(
        "this task would work in the person's folder, where the results of {} are not yet; \
         accept them first, or let it work in a folder of its own",
        tasks.iter().map(|task| TaskLabel(*task).to_string()).collect::<Vec<_>>().join(", ")
    )]
    ResultsWaiting { tasks: Vec<u32> },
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
        "commit {commit} changes paths outside the task's writes: {}; take it out of the \
         branch and report again",
        paths.join(", ")
    )]
    CommitOutsideWrites { commit: String, paths: Vec<String> },
    #[error(
        "the commit adds or changes binary files: {}; take them out of the commit and \
         report again",
        paths.join(", ")
    )]
    BinaryFiles { paths: Vec<String> },
    #[error(
        "commit {commit} is not the last one on this work's branch, which is at {tip}; its \
         checks run on the last one, so report that, with nothing after it"
    )]
    NotTip { commit: String, tip: String },
    #[error(
        "this work's folder is not on its own branch `{branch}`; switch it back with \
         `git switch {branch}`, bring your commits to it, and report again"
    )]
    OffBranch { branch: String },
    #[error(
        "files outside the task's writes are changed and not committed: {}; put back what was \
         there as it was, delete what you made, and report again",
        paths.join(", ")
    )]
    LeftOutside { paths: Vec<String> },
    #[error(
        "the person let you write in their folder only at the paths they named, and the commit \
         changes others: {}; take them out of the commit and report again",
        paths.join(", ")
    )]
    OutsidePermission { paths: Vec<String> },
    #[error(
        "the person's permission to write in their folder has ended; change nothing more and \
         end with what is left to do"
    )]
    PermissionEnded,
    #[error(
        "you work in a folder of your own, and this tool answers for the project's, which does \
         not hold your changes; in your folder use your own file and search tools and your shell"
    )]
    OwnFolder,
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
    #[error(
        "{} has no record of a stop on the cap, or the person removed it",
        TaskLabel(*task)
    )]
    NoLesson { task: u32 },
    #[error("stopped_by and plan_should_have_said must both say something")]
    EmptyLesson,
    #[error("the words over a lesson say something, in at most {0} characters")]
    LessonWords(usize),
    /// Nothing was stored, since the text may hold the value that cannot be read.
    #[error("nothing was stored, since the text may hold a saved secret Shadows cannot read: {0}")]
    SecretsUnread(core_secrets::SecretsError),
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
    /// Why the work's own folder cannot be made or used, with that service's code.
    #[error(transparent)]
    Workspace(core_workspaces::WorkspacesError),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

impl From<core_workspaces::WorkspacesError> for RunsError {
    fn from(error: core_workspaces::WorkspacesError) -> Self {
        match error {
            core_workspaces::WorkspacesError::Storage(error) => Self::Storage(error),
            other => Self::Workspace(other),
        }
    }
}

impl RunsError {
    /// The opaque id clients match on, never the text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::EmptyMessage => "empty_message",
            Self::AgentAnswering { .. } => "agent_answering",
            Self::ChecksNotPassed { .. } => "checks_not_passed",
            Self::ChecksNotConfirmed { .. } => "checks_not_confirmed",
            Self::ChecksProvedNothing { .. } => "checks_proved_nothing",
            Self::NothingCommitted { .. } => "nothing_committed",
            Self::ReportedChecks(_) => "reported_checks",
            Self::NotVerifiedMissing => "not_verified_missing",
            Self::NotFrozen => "not_frozen",
            Self::Superseded => "superseded",
            Self::Archived => "archived",
            Self::Waiting { .. } => "waiting",
            Self::TaskBusy { .. } => "task_busy",
            Self::Overlap { .. } => "overlap",
            Self::NotGit => "not_git",
            Self::DirtyScope { .. } => "dirty_scope",
            Self::SavedClash { .. } => "saved_clash",
            Self::NothingAside => "nothing_aside",
            Self::MissingInput { .. } => "missing_input",
            Self::UncommittedInput { .. } => "uncommitted_input",
            Self::ResultsWaiting { .. } => "results_waiting",
            Self::InputUnavailable(_) => "input_unavailable",
            Self::NotTip { .. } => "not_tip",
            Self::OffBranch { .. } => "off_branch",
            Self::LeftOutside { .. } => "left_outside",
            Self::OutsidePermission { .. } => "outside_permission",
            Self::PermissionEnded => "permission_ended",
            Self::OwnFolder => "own_folder",
            Self::Workspace(error) => error.code(),
            Self::AlreadyCommitted => "already_committed",
            Self::UnknownCommit { .. } => "unknown_commit",
            Self::NotOnBranch { .. } => "not_on_branch",
            Self::NotNew { .. } => "not_new",
            Self::EmptyCommit { .. } => "empty_commit",
            Self::OutsideWrites { .. } | Self::CommitOutsideWrites { .. } => "outside_writes",
            Self::BinaryFiles { .. } => "binary_files",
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
            Self::LessonWords(_) => "lesson_words",
            Self::SecretsUnread(_) => "secrets_unread",
            Self::CommandConflict => "command_conflict",
            Self::ContextNotRecorded => "context_not_recorded",
            Self::InvalidQuestion(_) => "invalid_question",
            Self::QuestionTooLarge => "question_too_large",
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
                | Self::TaskBusy { .. }
                | Self::Overlap { .. }
                | Self::NotGit
                | Self::DirtyScope { .. }
                | Self::SavedClash { .. }
                | Self::MissingInput { .. }
                | Self::UncommittedInput { .. }
                | Self::ResultsWaiting { .. }
                | Self::InputUnavailable(_)
                | Self::Workspace(_)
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

    /// `T1, plan … T2`: the tasks a refusal names, as a person reads them.
    /// The attempt a refused Start waits for, where another task's or its own holds the files.
    pub fn held_by(&self) -> Option<&HeldBy> {
        match self {
            Self::TaskBusy { by } | Self::Overlap { by, .. } => Some(by),
            _ => None,
        }
    }

    fn busy(by: &HeldBy) -> &'static str {
        match by.why {
            HeldWhy::Working => "the task already has an attempt at work",
            HeldWhy::Ending => {
                "the task's last attempt is ending; its files are being put in order"
            }
            HeldWhy::Unjudged => {
                "the task's last attempt is finished and its result waits to be judged; another \
                 can start after that"
            }
        }
    }

    fn met(by: &HeldBy, other_plan: bool) -> String {
        let of = if other_plan { " of another plan" } else { "" };
        let does = match by.why {
            HeldWhy::Working => "is at work",
            HeldWhy::Ending => "is ending",
            HeldWhy::Unjudged => "is finished and its result waits to be judged",
        };
        let task = TaskLabel(by.task);
        format!("{task}{of} {does}; until that is over it keeps files this task may write")
    }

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

impl From<core_secrets::SecretsError> for RunsError {
    fn from(error: core_secrets::SecretsError) -> Self {
        match error {
            core_secrets::SecretsError::Storage(error) => Self::Storage(error),
            other => Self::SecretsUnread(other),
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
