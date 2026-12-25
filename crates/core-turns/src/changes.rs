//! One job: an agent's own changes to the project's files — `project_change_note`,
//! and what a Planner's turn changed when it ended.

use std::collections::HashSet;

use super::handles::Noted;
use super::store::{Owed, TurnsStore, Unexplained, Writer};
use super::{Turns, TurnsError};
use crate::model::OperationId;
use crate::weight::{Weighed, Weight};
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
    /// Answers how much could go wrong with these files as they are now, so an agent that
    /// asks before it writes learns whether the change is a small one.
    pub async fn note_change(
        &self,
        by: ChangeNoter,
        paths: Vec<String>,
        reason: String,
    ) -> Result<Weight, TurnsError> {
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
        let (project, apart) = match &by {
            ChangeNoter::Planner(thread) => self.store.thread_project(thread).await?,
            ChangeNoter::External(grant) => (grant.project_id.clone(), false),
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
        let weighed = match apart {
            // The project's own copy of a file says nothing of the one it changes.
            true => Weighed::by_names(&checked),
            false => {
                let files = checked.iter().map(|path| (path.clone(), false)).collect();
                Weighed::look(&self.code, &project, files).await
            }
        };
        let thread = match by {
            ChangeNoter::Planner(thread) => thread,
            ChangeNoter::External(grant) => {
                self.store
                    .note_external_change(&grant, &checked, &reason)
                    .await?;
                return Ok(weighed.of(&checked));
            }
        };
        let kept = self.store.kept(&thread).await?;
        let weight = weighed.without(&kept).of(&checked);
        self.store
            .note_change(&thread, &checked, &reason, &weight)
            .await?;
        if let Some(noted) = self.handles.noted_for(&thread).await
            && let Ok(mut noted) = noted.lock()
        {
            noted.extend(checked);
        }
        Ok(weight)
    }

    /// When a turn settles: the project's files its agent wrote and did not
    /// note are recorded with no reason, and apart from them those a writer
    /// nobody knows may have changed; `more` says that the agent also did what
    /// names no file. Only the thread's next turn asks about them (`owed_block`):
    /// no turn is begun for it. Every file it changed is weighed, noted or not, and
    /// the person is asked about the guarded ones. A failure is logged; the turn's
    /// ending stands.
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
        let noted: Vec<String> = match noted.lock() {
            Ok(noted) => noted.iter().cloned().collect(),
            Err(_) => Vec::new(),
        };
        let Changes {
            mut own,
            mut unknown,
            unread,
        } = hold.changes(more).await;
        if own.is_empty() && unknown.is_empty() {
            return;
        }
        let mut files: Vec<(String, bool)> = Vec::new();
        files.extend(own.iter().chain(&unknown).map(|path| (path.clone(), true)));
        let changed: HashSet<String> = files.iter().map(|(p, _)| Codebase::path_key(p)).collect();
        // A note may name files that did not change; its card weighs them too.
        let others = noted.iter().map(|path| (path.clone(), false));
        files.extend(others.filter(|(path, _)| !changed.contains(&Codebase::path_key(path))));
        let kept = store.kept(thread).await.unwrap_or_default();
        let weighed = Weighed::look(hold.code(), hold.project(), files).await;
        let weighed = weighed.without(&kept);

        let noted: HashSet<String> = noted.iter().map(|p| Codebase::path_key(p)).collect();
        own.retain(|path| !noted.contains(&Codebase::path_key(path)));
        unknown.retain(|path| !noted.contains(&Codebase::path_key(path)));
        let found = [
            Unexplained::new(Writer::Agent, own, 0, &weighed),
            Unexplained::new(Writer::Unknown, unknown, unread, &weighed),
        ];
        let found: Vec<Unexplained> = found.into_iter().flatten().collect();
        let unnoted = found.len();
        match store
            .record_changes(thread, operation, found, weighed)
            .await
        {
            Ok(()) => tracing::info!(unnoted, "planner.changes_recorded"),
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
