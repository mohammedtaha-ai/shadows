//! One job: setting aside the files an attempt left when it ended without a commit.
//!
//! The copy is a commit under `refs/shadows/saved/<attempt id>`, in no branch and not in the
//! person's stash list. Only the attempt's own files are touched: dirty paths its `writes`
//! admit. Every step is recorded before the next one begins, and a file that changed after it
//! was copied is left as it is.
use crate::checks::CHECK_CLAIM_AFTER;
use crate::git::Git;
use crate::model::{Attempt, AttemptId, AttemptState, FileChange, SavedState};
use crate::scope::Scope;
use crate::store::saved::SavedEntry;
use crate::{Runs, RunsError};
use core_projects::ProjectId;
use core_threads::ThreadId;
use std::collections::HashSet;
use std::future::Future;

/// Whether an attempt whose session is closed has its scope free.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Freed {
    Done,
    /// It left files, and a check runs in the folder: `free_when_checks_end` saves them.
    Waiting,
}

impl Runs {
    /// Frees the scope of an attempt whose session is closed, saving the files it left first.
    /// The caller holds the thread's message lock, so the project's checking lock is only tried
    /// here: whoever holds that one may be waiting for this one.
    pub(crate) async fn free_scope(&self, attempt: &AttemptId) -> Result<Freed, RunsError> {
        if !self.inner.store.holds_scope(attempt).await? {
            return Ok(Freed::Done);
        }
        let now = self.inner.store.get(attempt).await?;
        if self.left_by(&now).await.is_none() {
            self.inner.store.release(attempt).await?;
            return Ok(Freed::Done);
        }
        let checking = self.checking_lock(&now.project_id).await;
        let Ok(_checking) = checking.try_lock() else {
            return Ok(Freed::Waiting);
        };
        self.save_and_free(&now).await?;
        Ok(Freed::Done)
    }

    /// `free_scope` once no check runs in the project. A question asked meanwhile may have the
    /// session open again: then `close_if_idle` frees the scope after its reply.
    pub(crate) async fn free_when_checks_end(
        &self,
        attempt: &AttemptId,
        thread: &ThreadId,
    ) -> Result<(), RunsError> {
        let now = self.inner.store.get(attempt).await?;
        let checking = self.checking_lock(&now.project_id).await;
        let _checking = checking.lock().await;
        let lock = self.message_lock(thread).await;
        let _held = lock.lock().await;
        if self.inner.store.message_in_flight(thread).await?
            || !self.inner.store.holds_scope(attempt).await?
        {
            return Ok(());
        }
        self.save_and_free(&now).await
    }

    /// Runs `then`, what follows a release, once the scope is free: now, or in the background
    /// after the check that holds the folder, so no caller waits for that check.
    pub(crate) async fn once_free(
        &self,
        freed: Freed,
        attempt: &AttemptId,
        thread: &ThreadId,
        then: impl Future<Output = ()> + Send + 'static,
    ) {
        if freed == Freed::Done {
            return then.await;
        }
        let (runs, attempt, thread) = (self.clone(), attempt.clone(), thread.clone());
        tokio::spawn(async move {
            if let Err(error) = runs.free_when_checks_end(&attempt, &thread).await {
                tracing::error!(%attempt, %error, "runs.release_failed");
            }
            then.await;
        });
    }

    async fn save_and_free(&self, attempt: &Attempt) -> Result<(), RunsError> {
        if self.save_leftovers(attempt).await {
            self.inner.store.release_saved(&attempt.id).await
        } else {
            self.inner.store.release(&attempt.id).await
        }
    }

    /// The uncommitted files an attempt with no commit left inside its writes, with the folder's
    /// git; `None` when there are none or they cannot be read. A repository nested in the folder
    /// is not a file of the attempt's.
    async fn left_by(&self, attempt: &Attempt) -> Option<(Git, Vec<String>)> {
        if attempt.commit.is_some() || attempt.state == AttemptState::Committed {
            return None;
        }
        let read = async {
            let git = Git::at(&self.folder(&attempt.project_id).await?);
            let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
            let writes = self.inner.store.writes(&attempt.id).await?;
            let scope = Scope::new(&writes).map_err(RunsError::BadScope)?;
            let mut left = self.dirty(&git, &prefix, &scope).await?;
            left.retain(|path| !path.ends_with('/'));
            Ok::<_, RunsError>((git, left))
        };
        match read.await {
            Ok((git, left)) if !left.is_empty() => Some((git, left)),
            Ok(_) => None,
            Err(error) => {
                tracing::warn!(attempt = %attempt.id, %error, "runs.leftovers_unread");
                None
            }
        }
    }

    /// Copies the files `attempt` left and puts their paths back as HEAD has them. The caller
    /// holds the project's checking lock and the session is closed. Answers whether a row
    /// records them; a copy that cannot be taken changes no file.
    async fn save_leftovers(&self, attempt: &Attempt) -> bool {
        let Some((git, left)) = self.left_by(attempt).await else {
            return false;
        };
        let _claim = self.claim_writes(&attempt.project_id, &left).await;
        let files = match self.record_leftovers(&git, attempt, &left).await {
            Ok(files) => files,
            Err(error) => {
                tracing::error!(attempt = %attempt.id, %error, "runs.save_failed");
                return false;
            }
        };
        if let Err(error) = self.copy_and_clean(&git, attempt, files).await {
            tracing::error!(attempt = %attempt.id, %error, "runs.save_failed");
        }
        true
    }

    /// Each file with both its hashes, written before anything changes.
    async fn record_leftovers(
        &self,
        git: &Git,
        attempt: &Attempt,
        left: &[String],
    ) -> Result<Vec<SavedEntry>, RunsError> {
        let standing = git.standing(left).await.map_err(RunsError::Unavailable)?;
        let head = git.head().await;
        let committed = git
            .entries_at(head.as_deref(), left)
            .await
            .map_err(RunsError::Unavailable)?;
        let files: Vec<SavedEntry> = left
            .iter()
            .zip(standing)
            .map(|(path, standing)| SavedEntry {
                path: path.clone(),
                change: match (committed.contains_key(path), standing.in_folder()) {
                    (false, _) => FileChange::Added,
                    (true, true) => FileChange::Modified,
                    (true, false) => FileChange::Deleted,
                },
                standing,
                state: SavedState::Left,
            })
            .collect();
        self.inner.store.begin_save(&attempt.id, &files).await?;
        Ok(files)
    }

    async fn copy_and_clean(
        &self,
        git: &Git,
        attempt: &Attempt,
        files: Vec<SavedEntry>,
    ) -> Result<(), RunsError> {
        let paths: Vec<String> = files.iter().map(|file| file.path.clone()).collect();
        let message = format!(
            "Shadows: files T{} attempt {} left uncommitted",
            attempt.task, attempt.number
        );
        let commit = git
            .copy_paths(attempt.id.as_str(), &paths, &message)
            .await
            .map_err(RunsError::Unavailable)?;
        self.inner.store.save_copied(&attempt.id, &commit).await?;
        #[cfg(feature = "test-support")]
        self.inner.store.wait_to_clean().await;
        self.clean(git, attempt, files).await
    }

    /// Puts each copied path back as HEAD has it. A path whose folder or staged content is not
    /// the copied one was changed since, by somebody else: it stays exactly as it is. An edit in
    /// the instant between that look and git's write of the one path cannot be seen.
    async fn clean(
        &self,
        git: &Git,
        attempt: &Attempt,
        mut files: Vec<SavedEntry>,
    ) -> Result<(), RunsError> {
        // A file the attempt added may stand where HEAD has a folder, so added files go first.
        let mut order: Vec<usize> = (0..files.len()).collect();
        order.sort_by_key(|at| files[*at].change != FileChange::Added);
        for at in order {
            let file = &mut files[at];
            let now = git.standing(std::slice::from_ref(&file.path)).await;
            let cleaned = match now {
                Ok(now) if now.first() != Some(&file.standing) => {
                    file.state = SavedState::Kept;
                    continue;
                }
                Ok(_) => git.back_to_head(&file.path).await,
                Err(error) => Err(error),
            };
            file.state = match cleaned {
                Ok(()) => SavedState::Cleaned,
                Err(error) => {
                    let path = &file.path;
                    tracing::warn!(attempt = %attempt.id, %path, %error, "runs.clean_failed");
                    SavedState::Failed
                }
            };
        }
        self.inner.store.save_cleaned(&attempt.id, &files).await
    }

    /// Claims `paths` as Shadows' own work while the answer lives and a little after, so no
    /// Planner is asked to explain what a save wrote.
    async fn claim_writes(&self, project: &ProjectId, paths: &[String]) -> Claim {
        let paths: HashSet<String> = paths.iter().cloned().collect();
        let hold = self
            .inner
            .code
            .hold_claiming(project, move |path| paths.contains(path))
            .await;
        Claim(Some(hold))
    }

    /// Holds the next save after its copy and before its cleaning: the receiver hears it
    /// arrive, the sender lets it go on.
    #[cfg(feature = "test-support")]
    pub fn gate_cleaning_for_tests(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        self.inner.store.gate_cleaning()
    }
}

/// A claim that outlives its work by the project watcher's pause.
struct Claim(Option<codebase::ActiveHold>);

impl Drop for Claim {
    fn drop(&mut self) {
        let hold = self.0.take();
        tokio::spawn(async move {
            tokio::time::sleep(CHECK_CLAIM_AFTER).await;
            drop(hold);
        });
    }
}
