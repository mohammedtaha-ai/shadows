//! One job: which projects an AYLUL agent was told of, so the person knows what its words may
//! draw on before they pass them to another project.

use core_db::{Actor, JournalEntry, Storage, StorageError};
use core_projects::ProjectId;
use core_threads::{ThreadEntryId, ThreadId, Threads};
use serde::{Deserialize, Serialize};

use crate::{ProjectState, ProjectStateError};

/// The journal's name for one reading.
const TOLD: &str = "StandingTold";

#[derive(Serialize, Deserialize)]
struct Told {
    project_ids: Vec<ProjectId>,
}

impl ProjectState {
    /// Records what a conversation is about to be told. When that fails nothing is told, or its
    /// words would name fewer projects than they draw on.
    pub(super) async fn record_told(
        &self,
        thread: &ThreadId,
        project_ids: Vec<ProjectId>,
    ) -> Result<(), ProjectStateError> {
        if project_ids.is_empty() {
            return Ok(());
        }
        let running = self.turns.live_activity(thread).await;
        let mut told = JournalEntry::new(TOLD, Actor::system())
            .with_thread(thread.as_str())
            .with_payload(serde_json::to_value(Told { project_ids }).map_err(StorageError::from)?);
        told.operation_id = running.map(|turn| turn.op.to_string());
        let now = Storage::now();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    JournalEntry::append_event(conn, told, &now)
                        .await
                        .map(|_| ())
                })
            })
            .await?;
        Ok(())
    }

    /// The projects that were read in a reply's conversation by the time it was written: its
    /// words may draw on each of them, in whichever turn that was.
    pub async fn drawn_on(
        &self,
        reply: &ThreadEntryId,
    ) -> Result<Vec<ProjectId>, ProjectStateError> {
        let (thread, turns) = {
            let mut conn = self
                .storage
                .reader()
                .begin()
                .await
                .map_err(StorageError::from)?;
            let (thread, ordinal) = Threads::entry_in(&mut conn, reply).await?;
            let turns = Threads::operations_until_in(&mut conn, &thread, ordinal).await?;
            (thread, turns)
        };
        let mut projects = Vec::new();
        for told in self.events.recorded_in(&thread, &turns, TOLD).await? {
            let told: Told = serde_json::from_str(&told).map_err(StorageError::from)?;
            for project in told.project_ids {
                if !projects.contains(&project) {
                    projects.push(project);
                }
            }
        }
        Ok(projects)
    }
}
