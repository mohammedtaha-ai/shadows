//! One job: how every project stands now, as one read serves it: what waits for the person,
//! what is working, what stopped and why, and what ended without settling.
//!
//! `read` asks each owner within a bound, and `place` gives each fact its project and its
//! row. Every fact is its owner's; this module decides only the lists, their order, what
//! counts as quiet and how far back a stop is listed. What could not be read is named, never
//! left out in silence. `assistant` is the same reading as an AYLUL agent may see it.

mod assistant;
mod place;
mod read;
mod told;

pub use assistant::AssistantStanding;

use core_messages::GroupId;
use core_plans::WorkflowId;
use core_projects::ProjectId;
use core_runs::AttemptId;
use core_threads::ThreadId;
use core_workspaces::{Held, WorkspaceId};
use serde::Serialize;
use utoipa::ToSchema;

/// Every project at one moment. All times are in Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Standing {
    pub read_at: i64,
    /// The projects as the project list orders them.
    pub projects: Vec<ProjectStanding>,
    /// What could not be read for any project.
    pub unread: Vec<UnreadPart>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ProjectStanding {
    pub project_id: ProjectId,
    pub title: String,
    /// The project of AYLUL's conversations.
    pub assistant: bool,
    /// What needs the person: what holds an agent up first, then the oldest first.
    pub waiting: Vec<StandingWaiting>,
    /// What an agent is doing, the longest running first.
    pub working: Vec<StandingWorking>,
    /// What failed or was interrupted in the last 14 days, the oldest first.
    pub stopped: Vec<StandingStopped>,
    /// How many stopped longer ago than that.
    pub older_stopped: u32,
    /// Work that ended and is not settled, and is not the person's to answer yet: it must not
    /// be shown as finished. The oldest first.
    pub unsettled: Vec<StandingUnsettled>,
    /// What could not be read for this project alone.
    pub unread: Vec<UnreadPart>,
}

/// A part of the read that failed or took too long: its rows are missing, not absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct UnreadPart {
    pub part: StandingPart,
    /// The error as it was, for details.
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StandingPart {
    Permissions,
    Questions,
    Proposals,
    Plans,
    Turns,
    Runs,
    Works,
    /// What was written to the person in the groups, which are all AYLUL's.
    Messages,
}

impl StandingPart {
    pub(crate) const ALL: [Self; 8] = [
        Self::Permissions,
        Self::Questions,
        Self::Proposals,
        Self::Plans,
        Self::Turns,
        Self::Runs,
        Self::Works,
        Self::Messages,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct StandingWaiting {
    pub kind: WaitingKind,
    pub title: String,
    /// Who waits: `Planner`, `Designer`, `Executor` or an AYLUL agent's name; null when an
    /// external agent does.
    #[schema(required)]
    pub agent: Option<String>,
    pub since: i64,
    /// An agent can do nothing more until it is answered.
    pub blocks_agent: bool,
    /// What keeps a `result` out of the person's branch; null when nothing but their word does.
    #[schema(required)]
    pub held: Option<Held>,
    /// The files the task's agent wrote outside the folder it worked in, as whole paths; absent
    /// when none is known.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wrote_outside: Vec<String>,
    pub at: StandingPlace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum WaitingKind {
    Permission,
    Question,
    Vision,
    Map,
    Roadmap,
    Decision,
    /// A draft that could be approved now, and that nobody is writing.
    Plan,
    /// An executor found that its task's contract does not fit the code.
    Conflict,
    /// A task whose additions are used up: the Planner gives it back.
    HandedBack,
    /// A finished work to accept, send back or reject: it has a folder of its own, or no agent
    /// here hears of it. Also one that Shadows stopped half way, with `held`.
    Result,
    /// A member called the person in a group: one row a group, its first call that they have
    /// written nothing after.
    Message,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct StandingWorking {
    pub at: StandingPlace,
    pub title: String,
    pub agent: String,
    pub started_at: i64,
    /// When the agent last reported anything.
    pub last_sign_at: i64,
    /// The open tool call begun last, by its title.
    #[schema(required)]
    pub doing: Option<String>,
    /// The messages waiting behind it.
    pub queued: u32,
    /// Nothing was heard for 5 minutes, and no tool call begun in the last 15 is open.
    pub quiet: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct StandingStopped {
    pub at: StandingPlace,
    pub title: String,
    pub agent: String,
    pub how: StoppedHow,
    pub cause: StoppedCause,
    /// The reason as it was recorded, for details.
    #[schema(required)]
    pub reason: Option<String>,
    /// When the account may work again, for `limit`; null when nothing said.
    #[schema(required)]
    pub resets_at: Option<i64>,
    /// As `StandingWaiting::wrote_outside`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wrote_outside: Vec<String>,
    pub ended_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StoppedHow {
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StoppedCause {
    /// The account behind the agent is signed out.
    SignIn,
    /// The account's usage limit cut it.
    Limit,
    /// Shadows closed or was lost while it worked.
    Restart,
    /// An executor's turn ended without a commit.
    NoCommit,
    /// Anything else: `reason` is all that is known.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct StandingUnsettled {
    pub kind: UnsettledKind,
    pub title: String,
    #[schema(required)]
    pub agent: Option<String>,
    pub since: i64,
    /// As `StandingWaiting::wrote_outside`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wrote_outside: Vec<String>,
    pub at: StandingPlace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnsettledKind {
    /// Committed, not judged.
    ToJudge,
    /// Committed and not judged, and a check did not pass.
    ChecksNotPassed,
    /// Marked done, and its latest recheck did not pass.
    NoLongerHolds,
}

/// Where a row is answered or opened; what does not apply is null.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct StandingPlace {
    #[schema(required)]
    pub thread_id: Option<ThreadId>,
    /// The group of the message, or whose member's conversation it is: it is answered on the
    /// group's page.
    #[schema(required)]
    pub group_id: Option<GroupId>,
    #[schema(required)]
    pub workflow_id: Option<WorkflowId>,
    /// The plan's version, or the decision's.
    #[schema(required)]
    pub version: Option<i64>,
    #[schema(required)]
    pub task: Option<u32>,
    #[schema(required)]
    pub attempt_id: Option<AttemptId>,
    /// The work with a folder of its own.
    #[schema(required)]
    pub work_id: Option<WorkspaceId>,
    /// The permission request.
    #[schema(required)]
    pub request_id: Option<String>,
    /// The question, the proposal, the decision or the message.
    #[schema(required)]
    pub item_id: Option<String>,
}
