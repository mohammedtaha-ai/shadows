//! Threads' private persistence over the shared database handle.

mod attachment;
mod design_session;
mod entry;
mod fork;
mod page;
mod records;
mod remove;
mod said;
mod standing;
mod thread;
mod title;

use core_db::Storage;
use std::sync::Arc;

pub(super) struct ThreadsStore {
    pub(super) storage: Arc<Storage>,
}

impl ThreadsStore {
    pub(super) fn with_storage(storage: Arc<Storage>) -> Self {
        Self { storage }
    }
}
