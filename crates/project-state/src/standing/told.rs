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
    /// words may draw on each of them, in whichever turn that was. A group hands every member's
    /// words to the others, so a member's reply may draw on what each of them had read.
    pub async fn drawn_on(
        &self,
        reply: &ThreadEntryId,
    ) -> Result<Vec<ProjectId>, ProjectStateError> {
        let members = self.messages.member_threads().await?;
        let mut conversations = Vec::new();
        {
            let mut conn = self
                .storage
                .reader()
                .begin()
                .await
                .map_err(StorageError::from)?;
            let (thread, ordinal) = Threads::entry_in(&mut conn, reply).await?;
            let turns = Threads::operations_until_in(&mut conn, &thread, ordinal).await?;
            let group = members.get(&thread);
            let mut others: Vec<_> = (members.iter())
                .filter(|(other, theirs)| **other != thread && Some(*theirs) == group)
                .map(|(other, _)| other.clone())
                .collect();
            others.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
            conversations.push((thread, turns));
            for other in others {
                let turns = Threads::operations_when_in(&mut conn, &other, reply).await?;
                conversations.push((other, turns));
            }
        }
        let mut projects = Vec::new();
        for (thread, turns) in conversations {
            for told in self.events.recorded_in(&thread, &turns, TOLD).await? {
                let told: Told = serde_json::from_str(&told).map_err(StorageError::from)?;
                for project in told.project_ids {
                    if !projects.contains(&project) {
                        projects.push(project);
                    }
                }
            }
        }
        Ok(projects)
    }
}
