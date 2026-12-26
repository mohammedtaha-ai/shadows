//! One job: what stands between one project and its goal, as one read serves it: the worst
//! thing in the way, what held once and no longer does, what was never proved, and how many of
//! the roadmap's outcomes stand where.
//!
//! `read` asks each owner within a bound, and `rank` holds the rule: which is the worse, and
//! when an outcome is proven. Every fact is its owner's. There is no percentage, no average and
//! no project level: a fault is never weighed against what went well.

mod rank;
mod read;

use core_runs::{Aged, DoneBy, ProofRun, ProofState};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{StandingPart, StandingPlace};

/// One project at one moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ProjectBoard {
    /// In Unix seconds.
    pub read_at: i64,
    /// What could not be read: its faults are missing, not absent. While it is not empty nobody
    /// may say that nothing is in the way.
    pub unread: Vec<UnreadBoard>,
    /// Done tasks nobody could compare in time with the files that stand now; `proofs` is then
    /// in `unread`.
    pub tasks_unread: u32,
    /// Those tasks by name, in the plans' order, at most 20.
    pub unread_tasks: Vec<UnreadTask>,
    /// The worst thing in the way, by the order of `BlockerKind`; null when nothing that was
    /// read is.
    #[schema(required)]
    pub worst: Option<BoardBlocker>,
    /// How many more things are in the way.
    pub others: u32,
    /// Done tasks that were proved and are not any more, the worst first, at most 20.
    pub no_longer_holds: Vec<BoardTask>,
    pub no_longer_holds_more: u32,
    /// Done tasks that nothing ever proved, the worst first, at most 20.
    pub never_proved: Vec<BoardTask>,
    pub never_proved_more: u32,
    /// Null when the roadmap could not be read.
    #[schema(required)]
    pub outcomes: Option<OutcomeStates>,
    /// Up to 20 outcomes whose own acceptance lines all match current checks.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub linked_outcomes: Vec<LinkedOutcome>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct LinkedOutcome {
    pub outcome_id: String,
    pub title: String,
    pub lines: u32,
}

/// A part of the read that failed or took too long.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct UnreadBoard {
    pub part: BoardPart,
    /// The error as it was, for details.
    pub reason: String,
}

/// A done task that nobody could compare with the files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct UnreadTask {
    pub title: String,
    pub at: StandingPlace,
}

/// What a part of the board is read from: those of the standing, and two of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BoardPart {
    /// Whether the done tasks' results hold on the files that stand now.
    Proofs,
    Runs,
    Works,
    Permissions,
    Questions,
    Messages,
    Turns,
    Plans,
    Proposals,
    /// The roadmap.
    Outcomes,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct BoardBlocker {
    pub kind: BlockerKind,
    /// The task's, the plan's or the conversation's title, the question, or the table's or the
    /// screen's name.
    pub title: String,
    /// `item_id` is the element of a `gap`.
    pub at: StandingPlace,
}

/// What can stand in the way, the worst first: what is known to be wrong, what is called
/// finished and nothing proves, what cannot go on, what waits for a yes, and what held and has
/// to be checked again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BlockerKind {
    /// Marked done, and its latest recheck did not pass.
    NoLongerHolds,
    /// Marked done over a check that did not pass.
    DoneNotPassed,
    /// A finished result, not decided, and a check did not pass on it.
    ResultNotPassed,
    /// A table or a screen whose task is done, and the code does not hold it.
    Gap,
    /// Marked done by somebody other than the person, or finished and not decided, and nothing
    /// proves it.
    NotProved,
    /// An executor found that its task's contract does not fit the code.
    Conflict,
    /// A task whose additions are used up.
    HandedBack,
    Permission,
    Question,
    /// A group member wrote to the person.
    Message,
    /// It failed or was interrupted.
    Stopped,
    /// A finished result that waits for the person's word.
    Result,
    Plan,
    Vision,
    Map,
    Roadmap,
    Decision,
    /// Marked done and proved, and something its check stands on changed since.
    NeedsRecheck,
}

/// A done task with less behind it than its mark says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct BoardTask {
    pub title: String,
    /// `failed` or `needs_recheck` for a task that no longer holds; `failed`, `proved_nothing`,
    /// `could_not_run` or `not_checked` for one that was never proved.
    pub state: ProofState,
    /// The acceptance line that has the least behind it; null when it is not known or the task
    /// has none.
    #[schema(required)]
    pub item: Option<String>,
    /// The check that says so; null when none ran, and when it could not be read.
    #[schema(required)]
    pub check: Option<BoardCheck>,
    /// Something that changed since its check passed; null when nothing did or it is not known.
    #[schema(required)]
    pub why: Option<Aged>,
    /// How many other things changed.
    pub why_more: u32,
    /// Who says it is done: the person's own mark is never a blocker for want of a proof.
    pub done_by: DoneBy,
    pub at: StandingPlace,
}

/// The finished run of a check that a judgment rests on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct BoardCheck {
    pub id: String,
    pub ran: ProofRun,
    /// When it ended.
    pub at: String,
    /// The commit it ran on; null when it is not known.
    #[schema(required)]
    pub commit: Option<String>,
}

/// The roadmap's outcomes by where they stand. One that only holds others and that no plan
/// serves is counted through them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct OutcomeStates {
    /// Every task of the plans that serve it is done, and each acceptance line of each task has
    /// a check that passed and still holds.
    pub proven: u32,
    /// Every task is done, and at least one is not proved.
    pub done_not_proved: u32,
    pub at_work: u32,
    /// No task of it began, or no approved plan serves it.
    pub not_begun: u32,
    /// Every task is done, and whether that is proved could not be read.
    pub unread: u32,
}

impl From<StandingPart> for BoardPart {
    fn from(part: StandingPart) -> Self {
        match part {
            StandingPart::Permissions => Self::Permissions,
            StandingPart::Questions => Self::Questions,
            StandingPart::Proposals => Self::Proposals,
            StandingPart::Plans => Self::Plans,
            StandingPart::Turns => Self::Turns,
            StandingPart::Runs => Self::Runs,
            StandingPart::Works => Self::Works,
            StandingPart::Messages => Self::Messages,
        }
    }
}
