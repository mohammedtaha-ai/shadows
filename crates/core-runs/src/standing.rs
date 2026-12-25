//! One job: where the tasks of every project's live plans stand, for one read of them all.
use crate::{AttemptId, AttemptState, Runs, RunsError};
use core_operations::OperationId;
use core_plans::WorkflowId;
use core_projects::ProjectId;
use core_threads::ThreadId;
use core_workspaces::WorkspaceId;
use std::collections::HashMap;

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
    /// The files its attempts wrote outside the folders they worked in, as whole paths.
    pub wrote_outside: Vec<String>,
    /// When it came to stand so: a running attempt's start, else what ended it.
    pub since: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandingAttempt {
    pub id: AttemptId,
    pub thread_id: ThreadId,
    /// Its turn; `None` until the first one started.
    pub operation_id: Option<OperationId>,
    /// The work it wrote in; `None` when that was the project's own folder.
    pub workspace_id: Option<WorkspaceId>,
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
    /// Committed and not judged, and no agent here hears of it: an external agent wrote the
    /// plan, or its Planner's conversation is gone. The step is the person's.
    Result {
        /// The checks that did not pass.
        failed: Vec<String>,
        /// Another task cannot start before this one is done.
        needed: bool,
    },
    /// Marked done, and its latest recheck did not pass.
    NoLongerHolds,
}

/// What a task's newest attempt left, for a work of the task that waits for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandingResult {
    pub title: String,
    /// The attempt and when it ended; `None` for a task that has none.
    pub attempt: Option<(StandingAttempt, Option<String>)>,
    /// As `StandingTask::wrote_outside`.
    pub wrote_outside: Vec<String>,
    /// The task is not done, and another cannot start before it is.
    pub needed: bool,
}

impl Runs {
    /// Every such task of every project, one row for each, by version then task number. A
    /// task that settled, was stopped by the person or the Planner, or was never begun has
    /// no row.
    pub async fn standing_tasks(&self) -> Result<Vec<StandingTask>, RunsError> {
        self.inner.store.standing_tasks().await
    }

    /// What the newest attempt of each named task of a version left.
    pub async fn standing_results(
        &self,
        tasks: &[(WorkflowId, i64, u32)],
    ) -> Result<HashMap<(WorkflowId, u32), StandingResult>, RunsError> {
        self.inner.store.standing_results(tasks).await
    }
}
