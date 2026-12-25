//! One job: what clients watch live — the `Events` service.
//!
//! `Events` owns subscription and delivery, and emits nothing of its own: a
//! writer appends its durable event inside its own transaction
//! (`db::append_event`), `Turns` sends a turn's live items on the bus, and
//! `Turns` sends `plan_show`'s signal. `subscribe` takes every live source
//! before the journal is read, and `Subscription::next` replays the journal
//! after the client's cursor, answers `CaughtUp`, then goes live.
//!
//! `model` holds the event shapes, `store` reads the journal back, and
//! `subscription` is the replay-then-live loop.

mod model;
mod multiplex;
#[cfg(test)]
mod multiplex_tests;
pub use error::StreamControlError;
pub use model::{StreamKey, StreamTarget};
pub use multiplex::{StreamItem, StreamLease, StreamPayload};
mod store;
mod subscription;

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::broadcast;

use core_plans::UiSignal;
pub use model::{EndedOutcome, EndedTurn, EventCursor};
pub use store::StoredEvent;
pub use subscription::{Delivery, Subscription};

mod error;
use core_db::Storage;
use core_harness::Harness;
use core_projects::{ProjectId, Projects};
use core_threads::ThreadId;
use core_turns::Turns;
pub use error::EventsError;

/// Events: every subscriber's stream, over the journal and the live sources.
pub struct Events {
    store: store::EventsStore,
    storage: Arc<Storage>,
    harness: Arc<Harness>,
    projects: Projects,
    turns: Turns,
    ui: broadcast::Sender<UiSignal>,
    registry: Arc<multiplex::Registry>,
    runs: core_runs::Runs,
    environment: project_environment::Environment,
}

impl Events {
    pub async fn ended_turns_after(
        &self,
        after: i64,
        limit: i64,
    ) -> Result<Vec<EndedTurn>, core_db::StorageError> {
        self.store.ended_turns_after(after, limit).await
    }

    pub fn new(
        storage: Arc<Storage>,
        harness: Arc<Harness>,
        projects: Projects,
        turns: Turns,
        ui: broadcast::Sender<UiSignal>,
        runs: core_runs::Runs,
        environment: project_environment::Environment,
    ) -> Self {
        Self {
            store: store::EventsStore::with_storage(storage.clone()),
            storage,
            harness,
            projects,
            turns,
            ui,
            runs,
            environment,
            registry: Arc::default(),
        }
    }

    /// The newest event there is.
    pub fn newest(&self) -> EventCursor {
        EventCursor(*self.storage.watch_committed().borrow())
    }

    /// When each named project last had an event of one of `kinds`, by its id; one that never
    /// had is left out.
    pub async fn last_of(
        &self,
        projects: &[&ProjectId],
        kinds: &[&str],
    ) -> Result<HashMap<String, String>, core_db::StorageError> {
        self.store.last_of(projects, kinds).await
    }

    /// What events of `kind` carry that were recorded in one of `operations`, or in `thread`
    /// while no turn was known to run: the oldest first.
    pub async fn recorded_in(
        &self,
        thread: &ThreadId,
        operations: &[String],
        kind: &str,
    ) -> Result<Vec<String>, core_db::StorageError> {
        self.store.recorded_in(thread, operations, kind).await
    }

    /// What was recorded of a project after the first cursor and up to the second, of `kinds`
    /// alone: the newest first, at most `limit`.
    pub async fn recorded(
        &self,
        project: &ProjectId,
        between: (EventCursor, EventCursor),
        kinds: &[&str],
        limit: i64,
    ) -> Result<Vec<StoredEvent>, core_db::StorageError> {
        self.store.recorded(project, between, kinds, limit).await
    }

    /// A project notification tail projected by its owners in one read snapshot.
    #[cfg(feature = "test-support")]
    pub async fn read_project_events_after(
        &self,
        cursor: EventCursor,
        project: &ProjectId,
        limit: i64,
    ) -> Result<Vec<StoredEvent>, core_db::StorageError> {
        self.store
            .read_project_events_after(cursor, project, limit)
            .await
    }

    /// Takes the committed-sequence watch, the bus, the options watch and the
    /// UI receiver before anything is read, then replay, CaughtUp, live.
    /// A commit or a live item that lands before
    /// the first `next` is already pending on a receiver, so it cannot fall
    /// between the replay and the live phase.
    pub fn subscribe(&self, thread: ThreadId, after: i64) -> Subscription {
        Subscription::new(
            subscription::Scope::Thread(thread),
            after,
            self.store.clone(),
            self.harness.clone(),
            Some(self.turns.clone()),
            subscription::Live {
                committed: self.storage.watch_committed(),
                thread: Some(subscription::ThreadLive {
                    bus: self.turns.subscribe_live(),
                    options: self.harness.watch_options(),
                    commands: self.harness.watch_commands(),
                    signals: self.ui.subscribe(),
                    tasks: self.harness.watch_tasks(),
                }),
            },
        )
    }

    /// Plan notifications for a live project, using the same journal
    /// and committed watch as the thread stream. Unknown or removed is NotFound.
    pub async fn subscribe_project(
        &self,
        project: ProjectId,
        after: i64,
    ) -> Result<Subscription, EventsError> {
        self.projects.get(&project).await?;
        Ok(Subscription::new(
            subscription::Scope::Project(project),
            after,
            self.store.clone(),
            self.harness.clone(),
            None,
            subscription::Live {
                committed: self.storage.watch_committed(),
                thread: None,
            },
        ))
    }
}
