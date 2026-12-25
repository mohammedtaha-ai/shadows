//! One job: how far each project has come and what was recorded of it since the person last
//! looked, as one read serves it.
//!
//! `read` asks each owner within a bound and `changes` keeps what is still so. Every fact is
//! its owner's; this module decides only which recorded events count as somebody's work, and
//! which are worth telling a person who was away. What could not be read is named, never left
//! out in silence and never a zero.

mod changes;
mod read;

use core_db::{Storage, StorageError};
use core_projects::ProjectId;
use core_runs::StandsOver;
use serde::Serialize;
use utoipa::ToSchema;

use crate::{StandingPlace, TaskCounts};

/// Where a person's last look at one project ended: the `upto` of the answer they saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Since {
    pub project_id: ProjectId,
    pub after: i64,
}

/// Every project at one moment. All times are in Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Recent {
    pub read_at: i64,
    /// The newest recorded event this answer knows of: what `since` names on the next visit.
    pub upto: i64,
    /// The projects as the project list orders them.
    pub projects: Vec<ProjectRecent>,
    /// What could not be read for any project.
    pub unread: Vec<UnreadRecent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ProjectRecent {
    pub project_id: ProjectId,
    /// When somebody last worked here: a turn began or ended, or a plan, a task, a proposal, a
    /// decision or a question moved. A saved setting or an agent that signs in again is not
    /// work. Null when nothing ever was, or when `activity` or `turns` could not be read.
    #[schema(required)]
    pub last_at: Option<i64>,
    /// Its Active plans; null when they could not be read, and `unread` names `plans`.
    #[schema(required)]
    pub plans: Option<PlanCounts>,
    /// The tasks of the approved versions work goes by; null when `plans` could
    /// not be read.
    #[schema(required)]
    pub tasks: Option<TaskCounts>,
    /// What came since the look `since` names; null for a project it does not name, and when
    /// the recorded events could not be read.
    #[schema(required)]
    pub changes: Option<RecentChanges>,
    /// What could not be read for this project alone.
    pub unread: Vec<UnreadRecent>,
}

/// A project's Active plans. One with an approved version and a newer draft counts in both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct PlanCounts {
    pub approved: u32,
    /// Their latest version is a draft, whether or not it could be approved now.
    pub draft: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct RecentChanges {
    /// The newest first, at most 30, each thing once. A part `unread` names is missing here.
    pub items: Vec<RecentChange>,
    /// How many older ones there are besides, at least.
    pub more: u32,
}

/// Something that happened and still is so: a question answered since, or a stopped task that
/// goes again, is left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct RecentChange {
    pub kind: ChangeKind,
    pub title: String,
    /// When it was recorded.
    pub when: i64,
    /// What a done task's mark stands over; null for every other kind.
    #[schema(required)]
    pub stands_over: Option<StandsOver>,
    pub at: StandingPlace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    TaskDone,
    /// Its latest attempt failed or was interrupted, and nobody took it up again.
    TaskStopped,
    PlanApproved,
    DecisionAccepted,
    QuestionAsked,
}

/// A part of the read that failed or took too long: it is missing, not empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct UnreadRecent {
    pub part: RecentPart,
    /// The error as it was, for details.
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecentPart {
    /// The recorded events: `last_at` and every change.
    Activity,
    /// Each conversation's newest turn, for `last_at`.
    Turns,
    /// The plans, how far their tasks are, and which are done.
    Plans,
    /// The tasks that stopped.
    Tasks,
    Questions,
    Decisions,
}

/// A stored time in Unix seconds.
fn seconds(stored: &str) -> Result<i64, StorageError> {
    let nanos = Storage::instant(stored)?;
    Ok(i64::try_from(nanos / 1_000_000_000).unwrap_or(i64::MAX))
}
