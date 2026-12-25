//! One job: an agent's own changes to the project's files — `project_change_note`,
//! and what became of the files nobody explained when a Planner's turn ended.

use std::collections::HashSet;

use super::handles::Noted;
use super::store::{Owed, TurnsStore, Unexplained, Writer};
use super::{Turns, TurnsError};
use crate::model::OperationId;
use codebase::{ActiveHold, Changes, Codebase};
use core_grants::Grant;
use core_threads::ThreadId;

/// How many files of one group a turn is told by name.
const TOLD: usize = 20;

/// Who notes a change: the Planner of a thread, or an external agent by its
/// project grant, as the request authenticated it; the note is on that grant's project.
#[derive(Debug, Clone)]
pub enum ChangeNoter {
    Planner(ThreadId),
    External(Grant),
}

impl Turns {
    /// An agent says why it changed `paths` (1 to 100, each inside the
    /// project as `code_lsp`'s file is) with `reason` (1 to 2000 characters).
    /// The Planner's note is a `ProjectChange` entry `{ paths, reason, noted: true }`
    /// in its thread, and the running turn counts them as explained; an external
    /// agent's is a `ProjectChangeNoted` event on the project, with its grant as actor.
    pub async fn note_change(
        &self,
        by: ChangeNoter,
        paths: Vec<String>,
        reason: String,
    ) -> Result<(), TurnsError> {
        let reason = reason.trim().to_owned();
        if !(1..=2000).contains(&reason.chars().count()) {
            return Err(TurnsError::InvalidCommand(
                "a reason is 1 to 2000 characters".into(),
            ));
        }
        if !(1..=100).contains(&paths.len()) {
            return Err(TurnsError::InvalidCommand(
                "a note names 1 to 100 paths".into(),
            ));
        }
        let project = match &by {
            ChangeNoter::Planner(thread) => self.store.thread_project(thread).await?,
            ChangeNoter::External(grant) => grant.project_id.clone(),
        };
        let mut checked = Vec::with_capacity(paths.len());
        for path in &paths {
            let path = self
                .code
                .project_file(&project, path)
                .await
                .map_err(|error| TurnsError::InvalidCommand(error.to_string()))?;
            if !checked.contains(&path) {
                checked.push(path);
            }
        }
        let thread = match by {
            ChangeNoter::Planner(thread) => thread,
            ChangeNoter::External(grant) => {
                return self
                    .store
                    .note_external_change(&grant, &checked, &reason)
                    .await;
            }
        };
        self.store.note_change(&thread, &checked, &reason).await?;
        if let Some(noted) = self.handles.noted_for(&thread).await
            && let Ok(mut noted) = noted.lock()
        {
            noted.extend(checked);
        }
        Ok(())
    }

    /// When a turn settles: the project's files its agent wrote and did not
    /// note are recorded with no reason, and apart from them those a writer
    /// nobody knows may have changed; `more` says that the agent also did what
    /// names no file. Only the thread's next turn asks about them (`owed_block`):
    /// no turn is begun for it. A failure is logged; the turn's ending stands.
    pub(crate) async fn record_changes(
        store: &TurnsStore,
        thread: &ThreadId,
        operation: &OperationId,
        hold: &ActiveHold,
        noted: &Noted,
        more: bool,
    ) {
        if !hold.compares() {
            return;
        }
        let noted: HashSet<String> = match noted.lock() {
            Ok(noted) => noted.iter().map(|path| Codebase::path_key(path)).collect(),
            Err(_) => HashSet::new(),
        };
        let Changes {
            mut own,
            mut unknown,
            unread,
        } = hold.changes(more).await;
        own.retain(|path| !noted.contains(&Codebase::path_key(path)));
        unknown.retain(|path| !noted.contains(&Codebase::path_key(path)));
        let found = [
            Unexplained::new(Writer::Agent, own, 0),
            Unexplained::new(Writer::Unknown, unknown, unread),
        ];
        let found: Vec<Unexplained> = found.into_iter().flatten().collect();
        if found.is_empty() {
            return;
        }
        match store.record_unexplained(thread, operation, found).await {
            Ok(()) => tracing::info!("planner.unnoted_changes"),
            Err(error) => tracing::error!(%error, "planner.changes_check_failed"),
        }
    }

    /// What a turn tells its agent of the changes nobody explained, once.
    pub(crate) fn owed_block(owed: &[Owed]) -> Option<String> {
        let said: Vec<String> = owed
            .iter()
            .map(|owed| {
                let files = owed.what.files(TOLD);
                match owed.what.by {
                    Writer::Agent => format!("You changed {files} and gave no reason."),
                    Writer::Unknown => format!(
                        "{files} changed during a turn of yours. It cannot be told to be yours \
                         alone: a command of yours, the person or another agent may have \
                         written it."
                    ),
                }
            })
            .collect();
        (!said.is_empty()).then(|| {
            format!(
                "[Shadows] {} If the work was yours, say why with project_change_note.",
                said.join(" ")
            )
        })
    }

    /// Before, Shadows asked about a change with a message of its own, which
    /// started a turn. One that still waits in a queue is taken out, and what it
    /// asked goes with the thread's next turn. Run at every start.
    pub async fn end_old_questions(&self) -> Result<(), TurnsError> {
        let ended = self.store.end_old_questions().await?;
        if ended > 0 {
            tracing::info!(ended, "recovery.change_questions_ended");
        }
        Ok(())
    }
}
