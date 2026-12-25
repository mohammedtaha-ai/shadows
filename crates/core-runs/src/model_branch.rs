//! One job: the types callers meet of a plan's branch. No persistence imports.
use core_plans::{PlanId, WorkflowId};

use crate::model::FileChange;

/// How a branch becomes part of the one it came from.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum MergeHow {
    /// A merge commit; the plan's commits stay as they are.
    Merge,
    /// One commit for the whole branch.
    Squash,
}

/// What a project does with its plans' work.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(deny_unknown_fields)]
pub struct ProjectBranching {
    /// Each plan on a branch of its own. Off: every plan commits on the open branch.
    pub plan_branches: bool,
    pub merge: MergeHow,
    /// A pull request for each plan where the project is on GitHub. Off: Shadows merges on this
    /// machine.
    pub pull_requests: bool,
    /// Shadows merges a finished plan itself once every check passed.
    pub auto_merge: bool,
}

impl ProjectBranching {
    pub(crate) const DEFAULT: Self = Self {
        plan_branches: true,
        merge: MergeHow::Merge,
        pull_requests: true,
        auto_merge: false,
    };
}

/// What was chosen for one plan.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
pub struct PlanChoices {
    /// Merge by itself once every check passed; null follows the project.
    #[serde(default)]
    #[schema(required)]
    pub auto_merge: Option<bool>,
    /// Always in a folder of its own, beside the project's.
    #[serde(default)]
    pub separate_folder: bool,
    /// The tasks with a branch and a pull request of their own, by number.
    #[serde(default)]
    pub own_tasks: Vec<u32>,
    /// The pull request's title and text, when somebody wrote them; else Shadows does.
    #[serde(default)]
    #[schema(required)]
    pub title: Option<String>,
    #[serde(default)]
    #[schema(required)]
    pub body: Option<String>,
}

/// What an agent may choose for a plan's branch; what it leaves out stays. Merging, and merging
/// by itself, are the person's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BranchChange {
    pub title: Option<String>,
    pub body: Option<String>,
    pub own_tasks: Option<Vec<u32>>,
    pub separate_folder: Option<bool>,
}

/// Where a place's work stands, as it is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlaceState {
    Open,
    Merging,
    Merged,
    Closed,
}

/// Where a plan's branch stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BranchState {
    /// The plan has none: its tasks commit on the open branch.
    None,
    /// Its first task opens it.
    Planned,
    /// Tasks are left.
    Open,
    /// Every task is done; the project's checks run on it again.
    Checking,
    /// Every task is done: the person may read it and merge.
    Review,
    Merging,
    Merged,
    /// Set aside without a merge; the branch is kept.
    Closed,
}

/// Whether the person can do one thing now, and why not.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Can {
    pub allowed: bool,
    #[schema(required)]
    pub reason: Option<String>,
}

impl Can {
    pub(crate) fn yes() -> Self {
        Self {
            allowed: true,
            reason: None,
        }
    }

    pub(crate) fn no(reason: impl Into<String>) -> Self {
        Self {
            allowed: false,
            reason: Some(reason.into()),
        }
    }
}

/// What the person can do with a branch now.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct BranchCan {
    pub merge: Can,
    /// Merging although a check did not pass, by the person's own word.
    pub merge_anyway: Can,
    /// Bringing the base branch's new commits into it.
    pub update: Can,
    /// Trying again to open the pull request, after something stopped it.
    pub open_pull_request: Can,
    /// Sending the pull request's new comments to an executor.
    pub send_comments: Can,
    /// Setting it aside without a merge.
    pub close: Can,
}

/// What the person asks of a branch.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum BranchAct {
    Merge,
    MergeAnyway,
    Update,
    Close,
    /// Open the pull request again after something stopped it.
    OpenPullRequest,
    /// Send the pull request's new comments to an executor.
    SendComments,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct BranchCommit {
    pub sha: String,
    pub subject: String,
    pub at: String,
    /// The task whose attempt made it; null for a merge or another commit.
    #[schema(required)]
    pub task: Option<u32>,
}

/// One file the branch changed against its base; no counts for a binary one.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct BranchFile {
    pub path: String,
    pub change: FileChange,
    #[schema(required)]
    pub added: Option<u32>,
    #[schema(required)]
    pub removed: Option<u32>,
}

/// One plan's branch, or one task's own, as its page reads it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Branch {
    /// Changes with each place; null while it is only planned.
    #[schema(required)]
    pub id: Option<String>,
    /// The task whose own branch this is; null for the plan's.
    #[schema(required)]
    pub task: Option<u32>,
    pub state: BranchState,
    /// One sentence for the person: where the work is, or will be, and why.
    pub says: String,
    /// What stands in the way; null when nothing does.
    #[schema(required)]
    pub note: Option<String>,
    #[schema(required)]
    pub branch: Option<String>,
    #[schema(required)]
    pub base: Option<String>,
    /// The folder its executors work in.
    #[schema(required)]
    pub folder: Option<String>,
    /// The folder is a git worktree beside the project's own.
    pub separate_folder: bool,
    /// Its folder, kept after the end because it holds uncommitted work.
    #[schema(required)]
    pub kept_folder: Option<String>,
    /// Newest first, 100 at most.
    pub commits: Vec<BranchCommit>,
    pub commit_count: u32,
    /// By path, 300 at most.
    pub files: Vec<BranchFile>,
    pub file_count: u32,
    pub added: u32,
    pub removed: u32,
    /// Its pull request as it was last read; null before it has one, and without GitHub.
    #[schema(required)]
    pub pull_request: Option<PullRequestRead>,
    pub can: BranchCan,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PullRequestState {
    Open,
    Merged,
    Closed,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Running,
    Passed,
    Failed,
    Skipped,
}

/// What a pull request's checks come to.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ChecksState {
    /// The branch was pushed a moment ago; GitHub has not said which checks run.
    Waiting,
    /// The repository runs none: nobody waits for one.
    None,
    Running,
    Passed,
    Failed,
}

/// One check of a pull request.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PullCheck {
    pub name: String,
    #[schema(required)]
    pub workflow: Option<String>,
    pub state: CheckState,
    #[schema(required)]
    pub url: Option<String>,
}

/// What somebody wrote on a pull request: shown, and followed by nobody unless the person
/// sends it to an executor.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PullComment {
    pub id: String,
    pub author: String,
    pub body: String,
    /// The file and line it is on; null for one on the whole.
    #[schema(required)]
    pub path: Option<String>,
    #[schema(required)]
    pub line: Option<u32>,
    #[schema(required)]
    pub url: Option<String>,
    pub at: String,
    /// It was sent to an executor.
    pub sent: bool,
}

/// A pull request as GitHub answered it last.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PullRequestRead {
    pub number: u32,
    pub url: String,
    pub title: String,
    pub state: PullRequestState,
    /// It cannot be merged before its conflicts with the base are settled.
    pub conflicts: bool,
    pub checks_state: ChecksState,
    pub checks: Vec<PullCheck>,
    /// By time.
    pub comments: Vec<PullComment>,
    #[schema(required)]
    pub merged_sha: Option<String>,
}

/// Whether a project's plans go to GitHub.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct GitHubState {
    pub usable: bool,
    /// `github.com/owner/name`, when it is usable.
    #[schema(required)]
    pub repository: Option<String>,
    /// Why it is not, or that it is, for the person.
    pub says: String,
}

/// A plan's branch, those of its tasks that have their own, and what was chosen.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct PlanBranch {
    pub plan_id: PlanId,
    pub workflow_id: WorkflowId,
    pub branch: Branch,
    pub task_branches: Vec<Branch>,
    pub choices: PlanChoices,
    pub project: ProjectBranching,
}

/// One open branch of a project, for a list.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct OpenBranch {
    pub plan_id: PlanId,
    /// The version whose task opened it.
    pub workflow_id: WorkflowId,
    #[schema(required)]
    pub task: Option<u32>,
    pub title: String,
    pub branch: String,
    pub base: String,
    pub folder: String,
    pub separate_folder: bool,
    #[schema(required)]
    pub note: Option<String>,
}

/// A project's settings and the branches its plans have open.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct ProjectBranches {
    pub settings: ProjectBranching,
    pub github: GitHubState,
    pub open: Vec<OpenBranch>,
}
