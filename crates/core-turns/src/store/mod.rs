mod changes;
mod images;
mod news;
mod operation;
mod operation_read;
mod own;
mod permission;
mod questions;
mod queue;
mod remove;
mod standards;
mod standing;
mod steer;
mod turn;
mod usage;
mod words;

pub(crate) use changes::{Owed, Unexplained, Writer};
pub(crate) use own::{Apart, LastLeft, Left, OwnCard};
pub(crate) use permission::{Given, NoCopy};
pub(crate) use questions::AnswerSettings;
pub use queue::{NewQueued, QueueAnswer};
#[cfg(feature = "test-support")]
pub use turn::InvocationVersions;
pub use turn::{Dequeue, NewTurn, StartedTurn};
pub(crate) use usage::Heard;

#[derive(Clone)]
pub(super) struct TurnsStore {
    pub(super) storage: std::sync::Arc<core_db::Storage>,
}

impl TurnsStore {
    pub(super) fn with_storage(storage: std::sync::Arc<core_db::Storage>) -> Self {
        Self { storage }
    }
}
