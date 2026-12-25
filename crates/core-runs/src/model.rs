//! One job: the attempt types callers meet. No persistence imports.

use core_db::newtype_id;
use core_operations::OperationId;
use core_plans::{TaskParent, WorkflowId};
use core_projects::ProjectId;
use core_threads::ThreadId;
use core_workspaces::{Mode, SetFor, WorkOwner, WorkspaceId};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Chooser {
    Person,
    Planner,
    External,
}

impl Chooser {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Planner => "planner",
            Self::External => "external",
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize, utoipa::ToSchema)]
pub struct ExecutorInput {
    pub harness: String,
    pub model: String,
    #[schema(required)]
    pub effort: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct ExecutorChoice {
    pub harness: String,
    pub model: String,
    #[schema(required)]
    pub effort: Option<String>,
    pub chosen_by: Chooser,
    pub chosen_at: String,
}

newtype_id! {
    /// One executor session working one task.
    AttemptId
}

newtype_id! {
    /// One plain question to an executor, never an attempt.
    AgentMessageId
}

impl AgentMessageId {
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AgentMessageState {
    Waiting,
    Sent,
    Replied,
    Delivered,
    Failed,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct AgentMessage {
    pub id: AgentMessageId,
    pub attempt_id: AttemptId,
    pub task: u32,
    pub state: AgentMessageState,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct AgentReplyNotice {
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub task: u32,
    pub title: String,
    pub attempt_id: AttemptId,
    pub message: String,
    pub reply: Option<String>,
    pub reason: Option<String>,
    /// The person's own Stop left it without a reply: `reason` is then no fault.
    pub stopped: bool,
}

/// The executor's account, kept apart from Shadows' own confirmation.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ReportedOutcome {
    Passed,
    Failed,
    NotRun,
}

#[derive(
    Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema, schemars::JsonSchema,
)]
pub struct ReportedCheck {
    pub id: String,
    pub outcome: ReportedOutcome,
    #[serde(default)]
    pub note: String,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AttemptOrigin {
    /// A Start, or the person's own words on a finished work, which `addition` then holds.
    Start,
    /// The Planner's addition.
    Planner,
    /// Shadows, over checks that did not pass.
    Checks,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum CheckOutcome {
    Passed,
    Failed,
    TimedOut,
    Inconclusive,
    NotRun,
}

impl CheckOutcome {
    /// The outcome a row stores; none while the check has not finished.
    pub(crate) fn read(stored: Option<String>) -> Result<Option<Self>, serde_json::Error> {
        stored
            .map(|text| serde_json::from_value(serde_json::Value::String(text)))
            .transpose()
    }
}

/// Where the project stood while a check of an attempt ran, against the commit it reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CheckedCommit {
    /// At the reported commit, from the check's start to its end.
    Same,
    /// At another commit, or HEAD moved while the check ran.
    Another,
}

/// What the executor reported alongside what Shadows independently observed.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct CheckResult {
    pub for_task: u32,
    pub id: String,
    /// True for a check Shadows runs itself (the contract check), which has no command and
    /// nothing an executor reports.
    pub by_shadows: bool,
    pub run: Vec<String>,
    pub folder: Option<String>,
    pub reported: Option<ReportedOutcome>,
    pub reported_note: Option<String>,
    pub outcome: Option<CheckOutcome>,
    /// The check judged nothing: its command ended well and ran no test, did not show that the
    /// tests the plan names ran, or passed without the work as well (`witness`); or it is the
    /// `contract` check and could not run. Null until it finishes, and for a command recorded
    /// before Shadows looked.
    #[schema(required)]
    pub proved_nothing: Option<bool>,
    pub matches: Option<bool>,
    pub exit_code: Option<i32>,
    pub head_before: Option<String>,
    pub head_after: Option<String>,
    /// Null until the check finishes, and in a recheck, which asks about the project as it is.
    #[schema(required)]
    pub checked_commit: Option<CheckedCommit>,
    pub output: Option<String>,
    pub truncated: bool,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    /// What the result stood on. Null until the check finishes, for one that did not begin, for
    /// the `contract` check, and for one recorded before Shadows kept it.
    #[schema(required)]
    pub basis: Option<crate::Basis>,
    /// What it says without the work. Null for one that did not pass, for the `contract` check,
    /// for a recheck, and for one recorded before Shadows tried.
    #[schema(required)]
    pub witness: Option<crate::Witness>,
}

impl AttemptId {
    /// Reconstructs this owner's identifier from a retained database reference.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

/// Where an attempt stands. Only `Running` has no `ended_at`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum AttemptState {
    Running,
    Committed,
    Stopped,
    Interrupted,
    Failed,
}

impl AttemptState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Committed => "committed",
            Self::Stopped => "stopped",
            Self::Interrupted => "interrupted",
            Self::Failed => "failed",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        [
            Self::Running,
            Self::Committed,
            Self::Stopped,
            Self::Interrupted,
            Self::Failed,
        ]
        .into_iter()
        .find(|state| state.as_str() == text)
    }
}

/// One try at a task. `operation_id` is the operation of its turn, absent
/// until the turn starts.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Attempt {
    pub id: AttemptId,
    pub project_id: ProjectId,
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub task: u32,
    /// 1 for the task's first attempt, then one more each Start.
    pub number: u32,
    /// The executor's thread; its entries are the attempt's run.
    pub thread_id: ThreadId,
    #[schema(required)]
    pub operation_id: Option<OperationId>,
    pub model: String,
    pub harness: String,
    #[schema(required)]
    pub effort: Option<String>,
    pub state: AttemptState,
    /// The SHA of the commit the executor made and reported, once accepted.
    #[schema(required)]
    pub commit: Option<String>,
    /// The executor's own account of what it did, ran and found, stored
    /// with its accepted commit.
    #[schema(required)]
    pub report: Option<String>,
    /// What the executor said it did not verify; empty when it named nothing, null with no
    /// report and for a report accepted before it was asked.
    #[schema(required)]
    pub not_verified: Option<Vec<String>>,
    /// The commits since the start beside the reported one; null with no report and for a
    /// report accepted before Shadows read them.
    #[schema(required)]
    pub range: Option<AttemptRange>,
    /// The Planner's addition this attempt carried on with, in the session of
    /// the attempt before it; null for an attempt Start began.
    #[schema(required)]
    pub addition: Option<String>,
    pub origin: AttemptOrigin,
    /// Why the attempt failed, when it did.
    #[schema(required)]
    pub reason: Option<String>,
    pub started_at: String,
    #[schema(required)]
    pub ended_at: Option<String>,
    /// The uncommitted files it left when it ended without a commit; null when it left none.
    /// They stay listed after a later attempt got them back.
    #[schema(required)]
    pub saved: Option<SavedWork>,
    /// The folder of its own it works in; null when it works in the project's folder.
    #[schema(required)]
    pub workspace_id: Option<WorkspaceId>,
    /// The mode it started in, which no later setting changes.
    pub mode: Mode,
    /// What that mode was set for; null for an attempt from before there were modes.
    #[schema(required)]
    pub mode_from: Option<SetFor>,
    /// The files inside the task's writes that held uncommitted work of the person when it
    /// started, which it does not see. Always empty in the project's folder.
    pub unseen: Vec<String>,
    /// The files its own tool calls wrote outside the folder it worked in, as whole paths. What a
    /// command wrote is not known, so an empty list does not say that nothing was written there.
    pub wrote_outside: Vec<String>,
}

impl Attempt {
    /// Whose work its workspace holds: its task's, whichever attempt works in it.
    pub fn owner(&self) -> WorkOwner {
        WorkOwner::Task {
            workflow_id: self.workflow_id.to_string(),
            version: self.version,
            task: self.task,
        }
    }
}

/// What the commits after an attempt's start hold, up to the one it reported. An attempt Shadows
/// sent back over its checks counts from the start of the work it was sent back to.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct AttemptRange {
    /// The commit the count begins after; null on a branch that had no commit then.
    #[schema(required)]
    pub start: Option<String>,
    /// False when the repository no longer holds the start: only the reported commit was read.
    pub whole: bool,
    /// The commits beside the reported one that no attempt at another task reported, oldest
    /// first: this task's own earlier ones, or the person's. At most 20, then `more_commits`.
    pub commits: Vec<RangeCommit>,
    pub more_commits: u32,
    /// The tests that stood before the work and that it changed or deleted. New ones are left
    /// out.
    pub changed_tests: Vec<ChangedTest>,
}

/// A commit of an `AttemptRange`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct RangeCommit {
    pub commit: String,
    /// The paths it changes outside the task's writes, or outside the person's permission the
    /// attempt had, from the repository's top, at most 20, then `more_outside`.
    pub outside: Vec<String>,
    pub more_outside: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct ChangedTest {
    pub path: String,
    /// `modified` or `deleted`.
    pub change: FileChange,
}

/// What an ended attempt left uncommitted, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct SavedWork {
    pub files: Vec<SavedFile>,
    pub saved_at: String,
    /// When a later attempt, or the person, got the files back.
    #[schema(required)]
    pub restored_at: Option<String>,
    /// The person started a later attempt without them.
    pub skipped: bool,
}

/// Files of a task that lie outside the project's folder: an attempt changed them there and
/// ended without a commit. What the person had written in the same files lies with them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct SetAside {
    /// The attempt that left them, whose files `put-back` puts back.
    pub attempt_id: AttemptId,
    pub number: u32,
    pub files: Vec<String>,
    pub saved_at: String,
    /// Those that cannot go back as things stand; while there is one, none does.
    pub clash: Vec<SavedClash>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct SavedFile {
    pub path: String,
    pub state: SavedState,
}

/// Where a file an attempt left is now.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SavedState {
    /// Copied, and out of the project folder.
    Cleaned,
    /// Copied, and changed since: the folder's own version stays there.
    Kept,
    /// Copied, but git could not take it out of the folder.
    Failed,
    /// Not copied: it is still in the folder.
    Left,
    /// Changed inside the attempt's writes, and no tool call of the attempt names it, so it may
    /// be the person's: not copied, and left as it is.
    Unproven,
}

/// A saved file that cannot be put back as things stand, and why.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct SavedClash {
    pub path: String,
    pub why: ClashReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClashReason {
    /// It has uncommitted changes in the project folder.
    Changed,
    /// A commit changed it since the files were saved.
    Committed,
    /// It lies outside what this version of the task may write.
    OutsideWrites,
}

/// What an attempt did to a file, against the commit it worked on.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FileChange {
    Modified,
    Added,
    Deleted,
}

/// The recorded identity and display fields needed to inspect an executor.
#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct ProjectExecution {
    pub id: AttemptId,
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub task: u32,
    pub number: u32,
    pub thread_id: ThreadId,
    pub state: AttemptState,
    pub harness: String,
    pub model: String,
    pub effort: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub plan_title: Option<String>,
    pub task_title: Option<String>,
}

/// An attempt whose scope has not yet been released.
#[derive(Debug, Clone, serde::Serialize)]
pub struct LiveAttempt {
    pub attempt_id: AttemptId,
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub task: u32,
    pub title: String,
    pub number: u32,
    pub state: AttemptState,
    pub commit: Option<String>,
    pub conflict: bool,
    pub started_at: String,
}

/// A done task whose recorded checks did not all pass on a recheck.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct RecheckFailure {
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub task: u32,
    pub title: String,
    pub attempt_id: AttemptId,
    pub checks: Vec<CheckResult>,
}

/// The outcome of rechecking the project's done tasks, after the done mark that completed a
/// plan or on request.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct RecheckNotice {
    pub plan_id: core_plans::PlanId,
    pub cause_workflow_id: WorkflowId,
    pub cause_version: i64,
    /// The task whose done mark completed the plan; 0 for a recheck asked for.
    pub cause_task: u32,
    pub recheck_id: String,
    pub failed: Vec<RecheckFailure>,
}

/// A project recheck asked for. It runs in the background; only checks that now fail are told,
/// to the asking Planner or the named plan's Planner.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct ProjectRecheck {
    /// The batch begun; none when no done task of the project has checks to run.
    #[schema(required)]
    pub recheck_id: Option<String>,
}

/// What began a recheck batch.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecheckBegan {
    /// The done mark of `task` completed version `version` of the plan titled `plan_title`.
    Mark {
        plan_title: String,
        version: i64,
        task: u32,
    },
    /// The person asked.
    Person,
    /// A Planner asked from this thread.
    Planner { thread_id: String },
}

/// A recheck batch's rows counted by outcome; `unfinished` counts rows not finished yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct RecheckCounts {
    pub passed: u32,
    /// Ended well and ran no test; not counted in `passed`.
    pub proved_nothing: u32,
    pub failed: u32,
    pub timed_out: u32,
    pub inconclusive: u32,
    pub not_run: u32,
    pub unfinished: u32,
}

/// The newest recheck batch of a project, as the plan page shows it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct LastRecheck {
    pub recheck_id: String,
    pub began: RecheckBegan,
    pub created_at: String,
    /// None while the batch runs.
    #[schema(required)]
    pub finished_at: Option<String>,
    pub counts: RecheckCounts,
}

/// One row of a recheck batch: one check of one done task, as the person reads it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct RecheckRow {
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub task: u32,
    pub attempt_id: AttemptId,
    pub check_id: String,
    /// The check's command, its words joined by spaces; empty for the `contract` check.
    pub command: String,
    /// None until the row finishes.
    #[schema(required)]
    pub outcome: Option<CheckOutcome>,
    /// As in `CheckResult`.
    #[schema(required)]
    pub proved_nothing: Option<bool>,
    #[schema(required)]
    pub started_at: Option<String>,
    #[schema(required)]
    pub finished_at: Option<String>,
    /// The stored output, once the row finishes.
    #[schema(required)]
    pub output: Option<String>,
    pub truncated: bool,
}

/// What a running recheck batch's watcher hears, in order. Nothing of it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecheckOutput {
    /// A row began (again, when its check repeats): its output so far is empty.
    Started {
        task: u32,
        attempt_id: AttemptId,
        check_id: String,
    },
    /// Text the row's check printed.
    Chunk {
        task: u32,
        attempt_id: AttemptId,
        check_id: String,
        text: String,
    },
    /// The row finished with `outcome`.
    Finished {
        task: u32,
        attempt_id: AttemptId,
        check_id: String,
        outcome: CheckOutcome,
    },
    /// This watcher fell behind and missed output.
    Lagged,
    /// The batch finished; nothing follows.
    End,
}

/// A task as the runs see it: marked done or not, its latest attempt, the
/// tasks it needs, whether Start may run now, and the model to offer first.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct TaskRun {
    pub task: u32,
    pub done: bool,
    #[schema(required)]
    pub done_at: Option<String>,
    #[schema(required)]
    pub done_reason: Option<String>,
    /// Who marked it done; null while it is not.
    #[schema(required)]
    pub done_by: Option<DoneBy>,
    /// What its done mark stands over; null while it is not done.
    #[schema(required)]
    pub stands_over: Option<StandsOver>,
    /// It is marked done, and a check of it did not pass when the project was last rechecked.
    /// The mark stays: the Planner or the person decides. A later recheck that passes clears
    /// it, and so does marking the task again.
    pub no_longer_holds: bool,
    #[schema(required)]
    pub latest: Option<Attempt>,
    /// In link order.
    pub needs: Vec<Need>,
    pub start: StartAnswer,
    /// The task's saved executor choice, including an inherited choice.
    #[schema(required)]
    pub executor: Option<ExecutorChoice>,
    /// Whether the latest attempt has a report its external author has not yet acknowledged.
    pub author_waiting: bool,
    /// Where Shadows' check of the latest attempt stands, while that attempt is committed.
    #[schema(required)]
    pub confirmation: Option<Confirmation>,
    /// The checks Shadows runs itself once every part of a divided task is done; absent for
    /// a task that was not divided, kept no check, or kept work for an executor too.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub closing: Option<ClosingRun>,
    /// Its files that lie outside the project's folder, whether or not it is done.
    #[schema(required)]
    pub set_aside: Option<SetAside>,
}

/// Who marked a task done.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum DoneBy {
    Person,
    Planner,
    /// An external agent, over its project grant.
    External,
    /// Shadows closed a divided task once its parts were done.
    Shadows,
    /// An earlier version's mark, on a task this version left unchanged.
    Carried,
    /// Marked before Shadows kept who did.
    Unknown,
}

impl DoneBy {
    /// The word a mark stores, which is the one it serves.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Planner => "planner",
            Self::External => "external",
            Self::Shadows => "shadows",
            Self::Carried => "carried",
            Self::Unknown => "unknown",
        }
    }
}

impl From<Chooser> for DoneBy {
    fn from(chooser: Chooser) -> Self {
        match chooser {
            Chooser::Person => Self::Person,
            Chooser::Planner => Self::Planner,
            Chooser::External => Self::External,
        }
    }
}

/// What stood under a done mark when it was made. A mark made before Shadows had finished its
/// checks reads what they came to once they end.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum StandsOver {
    /// Every check passed.
    Passed,
    /// Some checks passed and the others proved nothing.
    PartlyProved,
    /// No check failed and none proved anything.
    ProvedNothing,
    /// A check did not pass.
    NotPassed,
    /// Shadows had not finished its checks.
    Unchecked,
    /// A commit of a task that names no check.
    NoChecks,
    /// No commit an attempt reported.
    NoCommit,
    /// The parts of a divided task that kept no check of its own.
    Parts,
    /// Marked before Shadows kept it.
    Unknown,
}

impl StandsOver {
    /// The word a mark stores, which is the one it serves.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::PartlyProved => "partly_proved",
            Self::ProvedNothing => "proved_nothing",
            Self::NotPassed => "not_passed",
            Self::Unchecked => "unchecked",
            Self::NoChecks => "no_checks",
            Self::NoCommit => "no_commit",
            Self::Parts => "parts",
            Self::Unknown => "unknown",
        }
    }
}

impl From<ConfirmationState> for StandsOver {
    fn from(state: ConfirmationState) -> Self {
        match state {
            ConfirmationState::None => Self::NoChecks,
            ConfirmationState::Waiting | ConfirmationState::Running => Self::Unchecked,
            ConfirmationState::Passed => Self::Passed,
            ConfirmationState::PartlyProved => Self::PartlyProved,
            ConfirmationState::ProvedNothing => Self::ProvedNothing,
            ConfirmationState::NotPassed => Self::NotPassed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct ClosingRun {
    /// `waiting` until the last part is done. Any end but `not_passed` marks the task done.
    pub state: ConfirmationState,
    pub checks: Vec<ClosingCheck>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct ClosingCheck {
    pub id: String,
    /// Null while it runs.
    #[schema(required)]
    pub outcome: Option<CheckOutcome>,
    /// As in `CheckResult`.
    #[schema(required)]
    pub proved_nothing: Option<bool>,
    #[schema(required)]
    pub exit_code: Option<i32>,
    #[schema(required)]
    pub output: Option<String>,
    #[schema(required)]
    pub finished_at: Option<String>,
}

/// Where Shadows' own check of a committed attempt stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConfirmationState {
    /// The attempt has no check Shadows runs.
    None,
    Waiting,
    Running,
    /// Every check passed.
    Passed,
    /// No check failed: some passed, and the others proved nothing (`proved_nothing` on their
    /// rows).
    PartlyProved,
    /// No check failed and none proved anything.
    ProvedNothing,
    NotPassed,
}

impl ConfirmationState {
    /// What finished checks add up to, each its outcome and whether it proved nothing. A check
    /// that proved nothing holds no work back, and never reads as passed.
    pub(crate) fn of(checks: impl IntoIterator<Item = (Option<CheckOutcome>, bool)>) -> Self {
        let (mut proved, mut nothing) = (false, false);
        for (outcome, proved_nothing) in checks {
            match outcome {
                _ if proved_nothing => nothing = true,
                Some(CheckOutcome::Passed) => proved = true,
                _ => return Self::NotPassed,
            }
        }
        match (proved, nothing) {
            (false, false) => Self::None,
            (true, false) => Self::Passed,
            (true, true) => Self::PartlyProved,
            (false, true) => Self::ProvedNothing,
        }
    }
}

/// What holds a waiting confirmation back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum WaitKind {
    /// An executor's turn in the project is still running.
    Executor,
    /// Another attempt's check holds the project's check lock.
    Check,
    /// A project recheck holds the project's check lock.
    Recheck,
}

/// Whom a waiting confirmation waits for; `task` is none when Shadows cannot name one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct ConfirmationWait {
    pub kind: WaitKind,
    #[schema(required)]
    pub task: Option<u32>,
}

/// A committed attempt's confirmation: its state, whom it waits for, and the one HEAD every
/// finished check ran at (none when they ran at several, or moved it).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[schema(as = AttemptConfirmation)]
pub struct Confirmation {
    pub state: ConfirmationState,
    #[schema(required)]
    pub waiting_for: Option<ConfirmationWait>,
    #[schema(required)]
    pub head: Option<String>,
    /// Whether every finished check ran at the reported commit; null until all of them end.
    #[schema(required)]
    pub checked_commit: Option<CheckedCommit>,
}

/// An attempt's check rows with the confirmation they add up to.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct AttemptChecks {
    pub confirmation: Confirmation,
    pub checks: Vec<CheckResult>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct AttemptUsage {
    pub attempt_id: AttemptId,
    pub number: u32,
    pub spent: shadows_agent::Spent,
    pub partial: bool,
    #[schema(required)]
    pub work_seconds: Option<u64>,
    #[schema(required)]
    pub check_wait_seconds: Option<u64>,
    #[schema(required)]
    pub check_seconds: Option<u64>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct TaskUsage {
    pub task: u32,
    pub attempts: Vec<AttemptUsage>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PlanUsage {
    pub tasks: Vec<TaskUsage>,
    pub total: shadows_agent::Spent,
    pub partial: bool,
    pub unknown: u32,
}

/// One task's progress on the plan page: its done mark and the state of
/// its latest attempt, none before the first.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct TaskProgress {
    pub task: u32,
    pub done: bool,
    #[schema(required)]
    pub done_at: Option<String>,
    /// Who marked it done; null while it is not.
    #[schema(required)]
    pub done_by: Option<DoneBy>,
    /// What its done mark stands over; null while it is not done.
    #[schema(required)]
    pub stands_over: Option<StandsOver>,
    /// As in `TaskRun`.
    pub no_longer_holds: bool,
    #[schema(required)]
    pub state: Option<AttemptState>,
}

/// What the Planner's done mark answers: the task as it now stands, and, for
/// a done mark, the group of never-attempted tasks that may start now. Empty
/// for a mark taken back or on a version that admits no new work. MCP only;
/// no route serves it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DoneMark {
    pub task: TaskRun,
    pub next: Vec<ReadyTask>,
    /// The divided task this was the last part of: closed by Shadows when `done`, else what
    /// it still needs is in its `closing` checks or left to an executor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whole: Option<TaskRun>,
}

/// One task of a ready group: it never ran, is not done, and Start allows it now.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct ReadyTask {
    pub task: u32,
    pub title: String,
    #[schema(required)]
    pub executor: Option<ExecutorChoice>,
}

/// Tasks of one approved version that may start now, ascending by number, no
/// two of whose writes may meet. An observation, not a reservation: each
/// Start checks admission again.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct ReadyGroup {
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub tasks: Vec<ReadyTask>,
}

/// Whether Start may run now, by the same checks as Start, without writing.
/// `allowed` true means `code` and `reason` are `null`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct StartAnswer {
    pub allowed: bool,
    /// The refusal's opaque id, the same a refused Start answers: `waiting`,
    /// `task_busy`, `overlap`, `not_git`, `dirty_scope`, `not_frozen`,
    /// `superseded`, `archived`, `bad_scope` or `saved_clash`.
    #[schema(required)]
    pub code: Option<String>,
    /// The text to show beside Start.
    #[schema(required)]
    pub reason: Option<String>,
    /// With `saved_clash`, each saved file that cannot be put back; empty otherwise.
    pub clash: Vec<SavedClash>,
    /// With `task_busy` and `overlap`, the attempt it waits for; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held_by: Option<HeldBy>,
}

/// The task whose attempt keeps the files it may write, so that a Start waits for it: another
/// task, of any plan of the project, or the same one.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct HeldBy {
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub task: u32,
    pub why: HeldWhy,
}

/// Why an attempt still keeps the files it may write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum HeldWhy {
    /// Its agent works now.
    Working,
    /// Nobody waits for it: it ended or its task is done, and its files are being put in order.
    Ending,
    /// It is finished, and its result waits to be judged.
    Unjudged,
}

/// A task this one waits on through a `needs` link: a task of the same
/// version, or of another plan's latest version.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Need {
    /// A number for a task of this version; `{ plan_id, task }` for another plan's.
    pub task: TaskParent,
    pub title: String,
    /// Marked done by the person in the version the link reaches.
    pub done: bool,
}

/// One file of an attempt's commit: its line counts, its patch cut at 2,000
/// lines with a marker, and the same patch read into hunks (none for a binary
/// file), whose lines stop at 2,000 in all.
#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct FileDiff {
    pub path: String,
    pub added: u32,
    pub removed: u32,
    pub patch: String,
    pub hunks: Vec<shadows_agent::events::DiffHunk>,
}

/// The facts of an executor's notice to its Planner, the card the
/// conversation draws: which task and attempt, on which model, how it ended,
/// and the executor's report (its last message when it failed).
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct AttemptNotice {
    /// Cleaned paths set aside for the next attempt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved_files: Vec<String>,
    /// Uncommitted files left by a Stop or interruption; unknown when git failed.
    #[serde(default)]
    pub left_files: Option<Vec<String>>,
    /// The files its work changed so far, all kept in its own folder, where the next attempt
    /// goes on; left out of a notice of an attempt in the project's folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_files: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub checks: Vec<CheckResult>,
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub task: u32,
    /// The task's title, or `T{task}` when it has none.
    pub title: String,
    pub attempt: u32,
    pub attempt_id: AttemptId,
    pub model: String,
    pub outcome: AttemptState,
    pub commit: Option<String>,
    pub report: Option<String>,
    /// As in `Attempt`; left out of a notice of an attempt with no report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_verified: Option<Vec<String>>,
    /// As in `Attempt`; left out of a notice of an attempt with no report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<AttemptRange>,
    pub reason: Option<String>,
    /// The attempt carried the task's third and last addition.
    pub last_addition: bool,
    /// The executor's contract conflict as it stood when the notice was
    /// first resolved; left out of an ordinary notice. A report from the
    /// executor, never the person's approval.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conflict: Option<TaskConflict>,
}

/// One piece of a conflict's evidence: a project-relative path, an optional
/// one-based line, and what it shows. A reference, not copied source.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    utoipa::ToSchema,
)]
pub struct ConflictEvidence {
    /// A path inside the project, as `project_files` names it.
    pub path: String,
    /// The one-based line it is about, if one.
    #[serde(default)]
    #[schema(required)]
    pub line: Option<u32>,
    /// What this place shows, in a sentence or two.
    pub summary: String,
}

/// What an executor reports when its task cannot be built as its contract
/// says: what the contract or instructions expect, what it observed instead,
/// and where.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
pub struct ConflictInput {
    /// The idempotency key: the same key and input answer the first report.
    pub command_id: String,
    /// What the contract or the task's instructions expect, 1 to 2,000
    /// characters.
    pub expected: String,
    /// What you observed instead, 1 to 2,000 characters.
    pub observed: String,
    /// 1 to 10 places that show it, in the order to read them.
    pub evidence: Vec<ConflictEvidence>,
}

/// Whether the Planner's notice of a conflict was enqueued on its
/// conversation. `delivered` is a durable enqueue, not a reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConflictDelivery {
    Pending,
    Delivered,
    NoPlanner,
}

impl ConflictDelivery {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Delivered => "delivered",
            Self::NoPlanner => "no_planner",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        [Self::Pending, Self::Delivered, Self::NoPlanner]
            .into_iter()
            .find(|delivery| delivery.as_str() == text)
    }
}

/// An attempt's accepted contract conflict, with the attempt's current state
/// and whether it still holds its scope. Accepting it asked the executor to
/// end its turn; only `attempt_state` says whether it did.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct TaskConflict {
    pub attempt_id: AttemptId,
    pub project_id: ProjectId,
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub task: u32,
    pub expected: String,
    pub observed: String,
    pub evidence: Vec<ConflictEvidence>,
    pub attempt_state: AttemptState,
    /// The attempt still holds its scope: its executor may still write.
    pub scope_held: bool,
    pub delivery: ConflictDelivery,
    /// When the conflict was accepted.
    pub created_at: String,
}

/// One file as an attempt's commit holds it; deleted or binary files have no text.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct AttemptFile {
    pub path: String,
    pub text: Option<String>,
    pub cut: bool,
}

/// The record a task leaves when it stops on the cap: the chain of attempts
/// from its Start, the commands its executor ran, and the Planner's account
/// of what stopped the work. The two Planner fields are `null` until it
/// writes them. No route serves it; `Lesson` is what is read of it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TaskLesson {
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub task: u32,
    pub title: String,
    pub attempts: Vec<LessonAttempt>,
    pub commands: Vec<LessonCommand>,
    /// The project's files the attempts' commits changed; empty in a record made before they
    /// were kept, and when Git did not say.
    #[serde(default)]
    pub files: Vec<String>,
    pub stopped_by: Option<String>,
    pub plan_should_have_said: Option<String>,
    pub recorded_at: String,
}

/// What a stopped task taught its project, as the person reads it and the next draft is told it.
/// A task stopped in several versions of its plan has one, from the newest stop.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Lesson {
    /// Names the lesson when the person corrects or removes it.
    pub task_id: core_plans::TaskId,
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub plan_title: String,
    pub task: u32,
    pub task_title: String,
    pub recorded_at: String,
    /// The person's own words, which stand in place of the Planner's two.
    #[schema(required)]
    pub corrected: Option<LessonWords>,
    /// What stopped the work, as the Planner wrote it; null until it does.
    #[schema(required)]
    pub stopped_by: Option<String>,
    #[schema(required)]
    pub plan_should_have_said: Option<String>,
    /// What each addition said was missing, oldest first.
    pub missing: Vec<String>,
    /// The project's files the task had changed; empty when they are not known.
    pub files: Vec<String>,
    /// Those of `files` a commit changed since the record; null when Git did not say.
    #[schema(required)]
    pub files_changed: Option<Vec<String>>,
}

/// The person's words over a lesson, and when they said them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct LessonWords {
    pub words: String,
    pub said_at: String,
}

/// One attempt of the chain, oldest first; `addition` is what was missing.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LessonAttempt {
    pub number: u32,
    pub addition: Option<String>,
    pub commit: Option<String>,
    pub report: Option<String>,
}

/// One shell call the executor ran: its title, status and error, no output.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LessonCommand {
    pub command: String,
    pub status: String,
    pub error: Option<String>,
}

/// What startup recovery found: how many running attempts it interrupted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RecoverReport {
    pub interrupted: u32,
}

/// How an external author's wait ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum WaitOutcome {
    /// It answers reports.
    Ended,
    /// Its bound passed with nothing to answer while work is still pending.
    NothingYet,
    /// Nothing of this author's is pending and no report is held for it.
    NoneRunning,
}

/// One report kept for an external author, as a wait answers it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct AuthorReport {
    /// Stable across every answer of this report; the author acknowledges it by this id.
    pub report_id: String,
    /// The attempt it reports; a recheck's report has none.
    pub attempt_id: Option<AttemptId>,
    pub workflow_id: Option<WorkflowId>,
    pub task: Option<u32>,
    /// `ended`, `conflict`, `reply` or `recheck`.
    pub kind: String,
    pub report: String,
}

/// An external author's wait: its outcome and the reports it answers, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct AuthorWait {
    pub outcome: WaitOutcome,
    pub reports: Vec<AuthorReport>,
}

/// The latest attempt's report and review position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultPhase {
    Running,
    Reporting,
    ReportWaiting,
    Review { amendable: bool },
    NoCommit,
}
