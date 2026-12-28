//! One job: the project's state as Shadows knows it — the `ProjectState` service.
//!
//! It composes Design's elements and layout, Plans' live versions, Runs' task
//! progress and CodeRecord's element states into one read, and holds no table:
//! task progress is Runs', and Runs depends on CodeRecord, so neither of them
//! can answer it.

mod error;
mod galaxy;
mod model;
mod next;
mod state;
mod waiting;

pub use error::ProjectStateError;
pub use galaxy::{
    Galaxy, GalaxyLink, GalaxyNode, GalaxyProject, GalaxyRef, LinkRole, NodeState, Progress,
};
pub use model::{
    Actor, AgentStateView, ElementGap, ElementView, NextStep, OutcomeDelivery, OutcomePlanProgress,
    OutcomeProgress, PartDetail, PartState, PlanProgress, PlanTasks, ProjectStateView, ScopeAccess,
    StateCounts, TaskCounts, TaskLine,
};
pub use waiting::{ProjectWaiting, WaitingWork};

use std::sync::Arc;

use code_record::CodeRecord;
use core_db::Storage;
use core_design::Design;
use core_plans::Plans;
use core_runs::Runs;
use core_standards::Standards;
use core_turns::Turns;

/// The project's state. Cheap to clone: each service it reads is.
#[derive(Clone)]
pub struct ProjectState {
    /// Only to open one read snapshot over its owners' tables.
    storage: Arc<Storage>,
    design: Design,
    plans: Plans,
    runs: Runs,
    code_record: CodeRecord,
    standards: Standards,
    turns: Turns,
}

impl ProjectState {
    /// Each argument is one service ProjectState reads, built once in AppCore.
    pub fn new(
        storage: Arc<Storage>,
        design: Design,
        plans: Plans,
        runs: Runs,
        code_record: CodeRecord,
        standards: Standards,
        turns: Turns,
    ) -> Self {
        Self {
            storage,
            design,
            plans,
            runs,
            code_record,
            standards,
            turns,
        }
    }
}
