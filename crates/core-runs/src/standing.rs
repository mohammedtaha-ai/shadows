//! One job: where the tasks of every project's live plans stand, for one read of them all.
use crate::{AttemptId, AttemptState, Runs, RunsError};
use core_operations::OperationId;
use core_plans::WorkflowId;
use core_projects::ProjectId;
use core_threads::ThreadId;

/// One task whose work is running, ended without settling, or no longer holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandingTask {
    pub project_id: ProjectId,
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub task: u32,
    pub title: String,
    /// The attempt that says so; `None` for a divided task's own checks.
    pub attempt: Option<StandingAttempt>,
    pub standing: TaskStanding,
    /// When it came to stand so: a running attempt's start, else what ended it.
    pub since: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandingAttempt {
    pub id: AttemptId,
    pub thread_id: ThreadId,
    /// Its turn; `None` until the first one started.
    pub operation_id: Option<OperationId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskStanding {
    /// Its executor is at work, on the task or on a question about it.
    Working,
    /// The executor found the contract does not fit the code.
    Conflict,
    /// Its additions are used up: the task is the person's again.
    HandedBack,
    /// The latest attempt failed or was interrupted, for `reason`.
    Stopped {
        state: AttemptState,
        reason: Option<String>,
    },
    /// Committed, not judged.
    ToJudge,
    /// Committed and not judged, and a check did not pass.
    ChecksNotPassed,
    /// Its report waits for the external agent that wrote the plan.
    OutsideAuthor,
    /// Marked done, and its latest recheck did not pass.
    NoLongerHolds,
}

impl Runs {
    /// Every such task of every project, one row for each, by version then task number. A
    /// task that settled, was stopped by the person or the Planner, or was never begun has
    /// no row.
    pub async fn standing_tasks(&self) -> Result<Vec<StandingTask>, RunsError> {
        self.inner.store.standing_tasks().await
    }
}
