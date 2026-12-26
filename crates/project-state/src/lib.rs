//! One job: the project's state as Shadows knows it — the `ProjectState` service.
//!
//! It composes Design's elements and layout, Plans' live versions, Runs' task
//! progress and CodeRecord's element states into one read, and holds no table:
//! task progress is Runs', and Runs depends on CodeRecord, so neither of them
//! can answer it. The standing of every project at once is composed here for
//! the same reason.

mod board;
mod error;
mod galaxy;
mod memory;
mod model;
mod next;
mod recent;
mod standing;
mod state;

pub use board::{
    BlockerKind, BoardBlocker, BoardCheck, BoardPart, BoardTask, LinkedOutcome, OutcomeStates,
    ProjectBoard, UnreadBoard, UnreadTask,
};
pub use error::ProjectStateError;
pub use galaxy::{
    Galaxy, GalaxyLink, GalaxyNode, GalaxyProject, GalaxyRef, LinkRole, NodeState, Progress,
};
pub use memory::{DraftOpened, LessonAuthor, Memory, Note};
pub use model::{
    Actor, AgentStateView, ElementGap, ElementView, NextStep, OutcomeDelivery, OutcomePlanProgress,
    OutcomeProgress, PartDetail, PartState, PlanProgress, PlanTasks, ProjectStateView, ScopeAccess,
    StateCounts, TaskCounts, TaskLine,
};
pub use recent::{
    ChangeKind, PlanCounts, ProjectRecent, Recent, RecentChange, RecentChanges, RecentPart, Since,
    UnreadRecent,
};
pub use standing::{
    AssistantStanding, ProjectStanding, Standing, StandingPart, StandingPlace, StandingStopped,
    StandingUnsettled, StandingWaiting, StandingWorking, StoppedCause, StoppedHow, UnreadPart,
    UnsettledKind, WaitingKind,
};

use std::sync::Arc;

use code_record::CodeRecord;
use codebase::Codebase;
use core_agents::Agents;
use core_db::Storage;
use core_design::Design;
use core_events::Events;
use core_harness::Harness;
use core_messages::Messages;
use core_operations::Operations;
use core_plans::Plans;
use core_projects::Projects;
use core_runs::Runs;
use core_secrets::Secrets;
use core_threads::Threads;
use core_turns::Turns;
use core_workspaces::Workspaces;

/// The project's state. Cheap to clone: each service it reads is.
#[derive(Clone)]
pub struct ProjectState {
    /// Only to open one read snapshot over its owners' tables.
    storage: Arc<Storage>,
    events: Arc<Events>,
    design: Design,
    plans: Plans,
    runs: Runs,
    /// Asked which files changed after a decision.
    code: Codebase,
    code_record: CodeRecord,
    projects: Projects,
    threads: Arc<Threads>,
    operations: Operations,
    turns: Turns,
    harness: Arc<Harness>,
    messages: Arc<Messages>,
    agents: Arc<Agents>,
    workspaces: Workspaces,
    /// Asked to keep secrets out of what an AYLUL agent is told.
    secrets: Arc<Secrets>,
}

impl ProjectState {
    /// Each argument is one service ProjectState reads, built once in AppCore.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        storage: Arc<Storage>,
        events: Arc<Events>,
        design: Design,
        plans: Plans,
        runs: Runs,
        code: Codebase,
        code_record: CodeRecord,
        projects: Projects,
        threads: Arc<Threads>,
        operations: Operations,
        turns: Turns,
        harness: Arc<Harness>,
        messages: Arc<Messages>,
        agents: Arc<Agents>,
        workspaces: Workspaces,
        secrets: Arc<Secrets>,
    ) -> Self {
        Self {
            storage,
            events,
            design,
            plans,
            runs,
            code,
            code_record,
            projects,
            threads,
            operations,
            turns,
            harness,
            messages,
            agents,
            workspaces,
            secrets,
        }
    }
}
