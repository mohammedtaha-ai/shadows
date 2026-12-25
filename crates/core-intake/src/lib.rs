//! What Shadows knows of a project whose code it did not build: whether it was read, what
//! its readers and its Planner said of it, and what the person chose. Plans asks it before
//! anything new is planned, and a Planner's turn hears where it stands; `project-intake`
//! runs the readers over it.

mod error;
mod model;
mod standing;
mod store;

use std::sync::Arc;

use core_db::Storage;

pub use error::IntakeError;
pub use model::{
    AreaReport, ChoiceAdvice, CodeFinding, FlowRead, IntakeArea, IntakeChoice, IntakeLeft,
    IntakeReport, IntakeState, IntakeView, LayerPlace, NamedAt, ReaderChoice, ReadingState,
    StructureCandidate, StructureFit, TechnologyRead,
};
pub use store::{Begin, Claimed, Settled};

/// The record of each project's intake.
#[derive(Clone)]
pub struct IntakeRecord {
    storage: Arc<Storage>,
}

impl IntakeRecord {
    pub fn new(storage: Arc<Storage>) -> Self {
        Self { storage }
    }
}
