//! One job: the files an attempt left when it ended without a commit, from their copy to their
//! return for the task's next attempt.
//!
//! The copy is a commit under `refs/shadows/saved/<attempt id>`, in no branch and not in the
//! person's stash list. Only the attempt's own files are touched: dirty paths inside its
//! `writes` that its own tool calls name. Any other may be the person's in the folder they
//! share, so it stays where it is and is named. Every step is recorded before the next one begins, and a file that changed after it
//! was copied is left as it is. A return is all or nothing: one that cannot finish is undone,
//! and the copy stays whole.
use crate::checks::CHECK_CLAIM_AFTER;
use crate::git::{Git, Standing};
use crate::model::{Attempt, AttemptId, AttemptState, ClashReason, FileChange};
use crate::model::{SavedClash, SavedState, SetAside};
use crate::scope::Scope;
use crate::store::saved::{RecordedSave, Save, SavedEntry};
use crate::{Runs, RunsError};
use codebase::Codebase;
use core_plans::WorkflowId;
use core_threads::{ThreadEntryKind, ThreadId};
use std::collections::HashSet;
use std::future::Future;

/// Whether an attempt whose session is closed has its scope free.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Freed {
    Done,
    /// It left files, and a check runs in the folder: `free_when_checks_end` saves them.
    Waiting,
}

impl Save {
    fn paths(&self) -> Vec<String> {
        self.files.iter().map(|file| file.path.clone()).collect()
    }
}

/// The changed files inside an ended attempt's writes, and which of them are its work.
struct Leftovers {
    git: Git,
    all: Vec<String>,
    /// The keys of those shown to be its work.
    own: HashSet<String>,
}

impl Leftovers {
    fn owns(&self, path: &str) -> bool {
        self.own.contains(&Codebase::path_key(path))
    }
}

/// What the card of one tool call, or of a subagent, says it wrote.
#[derive(serde::Deserialize)]
pub(crate) struct WroteCard {
    /// Relative to the folder the attempt works in.
    #[serde(default)]
    pub(crate) wrote: Vec<String>,
    /// Outside that folder, as whole paths.
    #[serde(default)]
    pub(crate) wrote_outside: Vec<String>,
}

/// What a started attempt gets of the files saved from an earlier one.
pub(crate) enum Earlier {
    Nothing,
    /// They are in the folder, as attempt `number` left them.
    Back {
        number: u32,
        paths: Vec<String>,
    },
    /// The person started without them.
    Skipped(Save),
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
        // Half a return is not this attempt's work: it is taken out, never saved.
        if let Some(save) = self.inner.store.restoring(attempt).await? {
            let kept = self.undo_restore(&now, &save).await?;
            if !kept.is_empty() {
                tracing::warn!(%attempt, ?kept, "runs.undo_left_files");
            }
            self.inner.store.release(attempt).await?;
            return Ok(Freed::Done);
        }
        if now.workspace_id.is_some() {
            self.free_apart(&now).await?;
            return Ok(Freed::Done);
        }
        let begun = self.inner.store.recorded_save(attempt).await?.is_some();
        if !begun && self.left_by(&now).await.is_none() {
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

    /// A startup pass owns only attempts captured by settle_running. Take the locks in
    /// the same order as a deferred save, since Stop may also be trying to free this scope.
    /// A return the person asked for has no scope to free: it is only taken out again.
    pub(crate) async fn recover_scope(&self, id: &AttemptId) -> Result<(), RunsError> {
        let store = &self.inner.store;
        let attempt = store.get(id).await?;
        let checking = self.checking_lock(&attempt.project_id).await;
        let _checking = checking.lock().await;
        let lock = self.message_lock(&attempt.thread_id).await;
        let _held = lock.lock().await;
        let Some(save) = store.restoring(id).await? else {
            return match store.holds_scope(id).await? {
                true => self.save_and_free(&attempt).await,
                false => Ok(()),
            };
        };
        if self.readable_git(&attempt).await.is_some() {
            let kept = self.undo_restore(&attempt, &save).await?;
            if !kept.is_empty() {
                tracing::warn!(%id, ?kept, "runs.undo_left_files");
            }
        } else {
            // The save must stay free to take, or no later start of the task could get past it.
            // What was already put back is a clash the person settles if the folder returns.
            store.restore_undone(&save, id).await?;
        }
        store.release_saved(id).await
    }

    /// The project folder's git; `None` when the folder is gone or is no repository.
    async fn readable_git(&self, attempt: &Attempt) -> Option<Git> {
        let git = Git::at(&self.folder_of(attempt).await.ok()?);
        git.prefix().await.map(|_| git)
    }

    /// The caller holds the project's checking lock. A save already begun is finished and never
    /// taken again: a second copy would hold only what is still in the folder, and replace the
    /// one that holds the files already taken out of it.
    async fn save_and_free(&self, attempt: &Attempt) -> Result<(), RunsError> {
        if attempt.workspace_id.is_some() {
            return self.free_apart(attempt).await;
        }
        let recorded = match self.inner.store.recorded_save(&attempt.id).await? {
            Some(row) => {
                self.finish_save(attempt, row).await?;
                true
            }
            None => self.save_leftovers(attempt).await,
        };
        if recorded {
            self.inner.store.release_saved(&attempt.id).await
        } else {
            self.inner.store.release(&attempt.id).await
        }
    }

    /// Takes up a save where it stopped: one with no copy starts again, and a copy's files that
    /// are not cleaned yet are cleaned.
    async fn finish_save(&self, attempt: &Attempt, row: RecordedSave) -> Result<(), RunsError> {
        if row.cleaned_at.is_some() {
            return Ok(());
        }
        let Some(git) = self.readable_git(attempt).await else {
            return Ok(());
        };
        // While that waits, the save and the scope stay as they are.
        let folder = self.folder_of(attempt).await?;
        self.git_on(&attempt.project_id, &folder).await?;
        if row.commit_sha.is_none() {
            let reference = format!("refs/shadows/saved/{}", attempt.id);
            let Some(copy) = git.commit(&reference).await else {
                self.save_leftovers(attempt).await;
                return Ok(());
            };
            self.inner.store.save_copied(&attempt.id, &copy).await?;
        }
        let mut files: Vec<SavedEntry> = serde_json::from_str(&row.files_json)?;
        let paths: Vec<_> = files.iter().map(|file| file.path.clone()).collect();
        let _claim = self.claim_writes(attempt, &paths).await;
        let head = git.head().await;
        let read = async {
            let base = git.entries_at(head.as_deref(), &paths).await?;
            let folder = git.folder_is(head.as_deref(), &paths).await?;
            let now = git.standing(&paths).await?;
            Ok::<_, String>((base, folder, now))
        };
        let (base, folder, now) = read.await.map_err(RunsError::Unavailable)?;
        for (i, file) in files.iter_mut().enumerate() {
            if file.state == SavedState::Left
                && folder[i]
                && now[i].staged() == base.get(&file.path)
            {
                file.state = SavedState::Cleaned;
            }
        }
        self.clean(&git, attempt, files).await
    }

    /// The keys of the files the attempt's own completed tool calls wrote.
    async fn written_by(&self, attempt: &Attempt) -> Result<HashSet<String>, RunsError> {
        let cards = self.cards_of(attempt).await?;
        Ok(cards
            .flat_map(|card| card.wrote)
            .map(|path| Codebase::path_key(&path))
            .collect())
    }

    /// What the attempt's own completed tool calls wrote, call by call, a subagent's too. A
    /// command names no file, so what one wrote is not among them.
    pub(crate) async fn cards_of(
        &self,
        attempt: &Attempt,
    ) -> Result<impl Iterator<Item = WroteCard>, RunsError> {
        let entries = self.inner.threads.entries(&attempt.thread_id).await;
        let entries = entries.map_err(|error| RunsError::Unavailable(error.to_string()))?;
        // An attempt that carries on works in the thread of the one before it.
        let first = attempt.operation_id.as_ref().map(ToString::to_string);
        Ok(entries
            .into_iter()
            .skip_while(move |entry| first.is_some() && entry.operation_id != first)
            .filter(|entry| {
                matches!(
                    entry.kind,
                    ThreadEntryKind::ToolCall | ThreadEntryKind::Subagent
                )
            })
            .filter_map(|entry| serde_json::from_value(entry.card?).ok()))
    }

    /// The uncommitted files inside the writes of an attempt with no commit; `None` when there
    /// are none or they cannot be read. A repository nested in the folder is not a file of the
    /// attempt's.
    async fn left_by(&self, attempt: &Attempt) -> Option<Leftovers> {
        if attempt.commit.is_some() || attempt.state == AttemptState::Committed {
            return None;
        }
        let read = async {
            let folder = self.folder_of(attempt).await?;
            let git = self.git_on(&attempt.project_id, &folder).await?;
            let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
            let writes = self.inner.store.writes(&attempt.id).await?;
            let scope = Scope::new(&writes).map_err(RunsError::BadScope)?;
            let mut left = self.dirty(&git, &prefix, &scope).await?;
            left.retain(|path| !path.ends_with('/'));
            let mut own = self.written_by(attempt).await?;
            // What was put back for it and is as it was left is this task's work as well.
            let back = self.inner.store.put_back_for(&attempt.id).await?;
            let paths: Vec<String> = back.iter().map(|file| file.path.clone()).collect();
            let now = git.standing(&paths).await.map_err(RunsError::Unavailable)?;
            for (file, _) in (back.iter().zip(&now)).filter(|(file, now)| file.standing == **now) {
                own.insert(Codebase::path_key(&file.path));
            }
            Ok::<_, RunsError>(Leftovers {
                git,
                all: left,
                own,
            })
        };
        match read.await {
            Ok(left) if !left.all.is_empty() => Some(left),
            Ok(_) => None,
            Err(error) => {
                tracing::warn!(attempt = %attempt.id, %error, "runs.leftovers_unread");
                None
            }
        }
    }

    /// Copies the files `attempt` wrote and left, and puts their paths back as HEAD has them.
    /// The others changed in its writes are recorded by name and stay as they are: they may be
    /// the person's. The caller holds the project's checking lock and the session is closed.
    /// Answers whether a row records them; a copy that cannot be taken changes no file.
    async fn save_leftovers(&self, attempt: &Attempt) -> bool {
        let Some(left) = self.left_by(attempt).await else {
            return false;
        };
        let own: Vec<String> = left
            .all
            .iter()
            .filter(|path| left.owns(path))
            .cloned()
            .collect();
        let _claim = self.claim_writes(attempt, &own).await;
        let files = match self.record_leftovers(attempt, &left).await {
            Ok(files) => files,
            Err(error) => {
                tracing::error!(attempt = %attempt.id, %error, "runs.save_failed");
                return false;
            }
        };
        let done = match own.is_empty() {
            true => self.inner.store.save_cleaned(&attempt.id, &files).await,
            false => self.copy_and_clean(&left.git, attempt, files).await,
        };
        if let Err(error) = done {
            tracing::error!(attempt = %attempt.id, %error, "runs.save_failed");
        }
        true
    }

    /// Each file with both its hashes, written before anything changes.
    async fn record_leftovers(
        &self,
        attempt: &Attempt,
        leftovers: &Leftovers,
    ) -> Result<Vec<SavedEntry>, RunsError> {
        let (git, left) = (&leftovers.git, &leftovers.all);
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
                state: match leftovers.owns(path) {
                    true => SavedState::Left,
                    false => SavedState::Unproven,
                },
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
        let own = files.iter().filter(|file| file.state == SavedState::Left);
        let paths: Vec<String> = own.map(|file| file.path.clone()).collect();
        let message = format!(
            "Shadows: files {} attempt {} left uncommitted",
            core_plans::TaskLabel(attempt.task),
            attempt.number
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
            if file.state != SavedState::Left {
                continue;
            }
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

    /// How the folder holds each file of `save` now, and which cannot go back: changed in the
    /// folder, committed since, or outside `scope`. A file the cleaning could not move, and
    /// nobody changed since, is in its place already. Reads only.
    pub(crate) async fn look_at(
        &self,
        git: &Git,
        save: &Save,
        scope: &Scope,
    ) -> Result<(Vec<Standing>, Vec<SavedClash>), RunsError> {
        let paths = save.paths();
        let read = async {
            let standing = git.standing(&paths).await?;
            let prefix = git.prefix().await.unwrap_or_default();
            let dirty: HashSet<String> = git.changed(&prefix).await?.into_iter().collect();
            let head = git.head().await;
            let now = git.entries_at(head.as_deref(), &paths).await?;
            let base = format!("{}^1", save.commit);
            let then = git.entries_at(Some(&base), &paths).await?;
            Ok::<_, String>((standing, dirty, now, then))
        };
        let (standing, dirty, now, then) = read.await.map_err(RunsError::Unavailable)?;
        let mut clashes = Vec::new();
        for (file, standing) in save.files.iter().zip(&standing) {
            if Self::in_place(file, standing) {
                continue;
            }
            let path = &file.path;
            // Git's status is silent about an ignored file, which is somebody's all the same.
            let unlisted = !now.contains_key(path) && standing.in_folder();
            let why = if !scope.admits(path) {
                ClashReason::OutsideWrites
            } else if dirty.contains(path) || unlisted {
                ClashReason::Changed
            } else if now.get(path) != then.get(path) {
                ClashReason::Committed
            } else {
                continue;
            };
            let path = path.clone();
            clashes.push(SavedClash { path, why });
        }
        Ok((standing, clashes))
    }

    fn in_place(file: &SavedEntry, now: &Standing) -> bool {
        file.state == SavedState::Failed && file.standing == *now
    }

    /// Puts the newest save of the attempt's task back in the folder, or records that the person
    /// starts `without` it. The attempt holds its scope and has no session yet; the thread's
    /// message lock keeps a Stop from settling the folder meanwhile. `None` when the files could
    /// not go back: the attempt is ended `Failed` with the reason, and nothing it met in the
    /// folder is saved as its work.
    pub(crate) async fn restore_saved(
        &self,
        attempt: &Attempt,
        without: bool,
    ) -> Result<Option<Earlier>, RunsError> {
        let store = &self.inner.store;
        let lock = self.message_lock(&attempt.thread_id).await;
        let _held = lock.lock().await;
        // Stopped before this began: its scope may be another attempt's already.
        if store.get(&attempt.id).await?.state != AttemptState::Running {
            return Ok(Some(Earlier::Nothing));
        }
        let reason = match self.bring_back(attempt, without).await {
            Ok(earlier) => return Ok(Some(earlier)),
            Err(error) => error.to_string(),
        };
        tracing::warn!(attempt = %attempt.id, %reason, "runs.restore_failed");
        store
            .finish(&attempt.id, AttemptState::Failed, Some(reason))
            .await?;
        // A return that could not be undone keeps the scope: no task starts over half of it.
        if store.restoring(&attempt.id).await?.is_none() {
            store.release(&attempt.id).await?;
        }
        Ok(None)
    }

    async fn bring_back(&self, attempt: &Attempt, without: bool) -> Result<Earlier, RunsError> {
        let store = &self.inner.store;
        let newest = store.newest_save(&attempt.workflow_id, attempt.task);
        let Some(save) = newest.await? else {
            return Ok(Earlier::Nothing);
        };
        if without {
            if !store.skip_save(&save, &attempt.id).await? {
                return Err(Self::taken());
            }
            return Ok(Earlier::Skipped(save));
        }
        let (number, paths) = (save.number, save.paths());
        self.return_to(attempt, save).await?;
        Ok(Earlier::Back { number, paths })
    }

    fn taken() -> RunsError {
        RunsError::Unavailable("another attempt has taken the saved files".into())
    }

    /// Puts the files set aside from the ended attempt `id` back in the project's folder because
    /// the person asks, whether or not its task ever starts again. It is the return a Start
    /// makes, recorded as made for that same attempt: refused by name over a file that changed
    /// since, and while an attempt that works in the folder may write them. Asked again once
    /// they are back, it changes nothing.
    pub async fn put_back_saved(&self, id: &AttemptId) -> Result<Attempt, RunsError> {
        let store = &self.inner.store;
        let attempt = store.get(id).await?;
        let lock = self.message_lock(&attempt.thread_id).await;
        let _held = lock.lock().await;
        store.check_folder(&attempt).await?;
        // Half a return that could not be undone when it failed.
        if let Some(half) = store.restoring(id).await? {
            self.undo_restore(&attempt, &half).await?;
        }
        let Some(save) = store.save_of(id).await? else {
            return match store.put_back_by_person(id).await? {
                true => Ok(attempt),
                false => Err(RunsError::NothingAside),
            };
        };
        self.return_to(&attempt, save).await?;
        store.get(id).await
    }

    /// The files of `task` that lie aside, as its page tells them: the ones its next Start, or
    /// the person, puts back. Reads only.
    pub(crate) async fn set_aside(
        &self,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<Option<SetAside>, RunsError> {
        let Some(save) = self.inner.store.newest_save(workflow, task).await? else {
            return Ok(None);
        };
        let look = async {
            let attempt = self.inner.store.get(&save.attempt).await?;
            let folder = self.folder_of(&attempt).await?;
            let git = self.git_on(&attempt.project_id, &folder).await?;
            let writes = self.inner.store.writes(&save.attempt).await?;
            let scope = Scope::new(&writes).map_err(RunsError::BadScope)?;
            self.look_at(&git, &save, &scope).await
        };
        let mut files = save.paths();
        let clash = match look.await {
            Ok((now, clash)) => {
                let aside = save.files.iter().zip(&now);
                files = (aside.filter(|(file, now)| !Self::in_place(file, now)))
                    .map(|(file, _)| file.path.clone())
                    .collect();
                clash
            }
            Err(error) => {
                tracing::warn!(attempt = %save.attempt, %error, "runs.set_aside_unread");
                Vec::new()
            }
        };
        Ok((!files.is_empty()).then_some(SetAside {
            attempt_id: save.attempt,
            number: save.number,
            files,
            saved_at: save.saved_at,
            clash,
        }))
    }

    /// Puts `save` back in the folder `attempt` works in, for it: every file, or none.
    async fn return_to(&self, attempt: &Attempt, mut save: Save) -> Result<(), RunsError> {
        let store = &self.inner.store;
        let folder = self.folder_of(attempt).await?;
        let git = self.git_on(&attempt.project_id, &folder).await?;
        let writes = store.writes(&attempt.id).await?;
        let scope = Scope::new(&writes).map_err(RunsError::BadScope)?;
        let (before, files) = self.look_at(&git, &save, &scope).await?;
        if !files.is_empty() {
            return Err(RunsError::SavedClash { files });
        }
        for (file, now) in save.files.iter_mut().zip(&before) {
            // Somebody took it out of the folder since: it goes back with the rest.
            if file.state == SavedState::Failed && !Self::in_place(file, now) {
                file.state = SavedState::Cleaned;
            }
        }
        let _claim = self.claim_writes(attempt, &save.paths()).await;
        if !store.begin_restore(&save, &attempt.id).await? {
            return Err(Self::taken());
        }
        let done = match Self::put_back(&git, &save, &before).await {
            Ok(()) => store.restored(&save, &attempt.id).await.map(|_| ()),
            Err(error) => Err(RunsError::Unavailable(error)),
        };
        if let Err(error) = done {
            let why = format!("the task's saved files could not be put back: {error}");
            let why = match self.undo_restore(attempt, &save).await {
                Ok(kept) if kept.is_empty() => why,
                Ok(kept) => format!(
                    "{why}; changed by somebody else meanwhile, so left as they are: {}",
                    kept.join(", ")
                ),
                Err(undo) if attempt.id == save.attempt => format!(
                    "{why}; those already put back could not be taken out again: {undo}. Asking \
                     again, or a restart of Shadows, takes them out first"
                ),
                Err(undo) => format!(
                    "{why}; those already put back could not be taken out again: {undo}. The \
                     task's files stay reserved until this attempt is stopped again or Shadows \
                     restarts"
                ),
            };
            return Err(RunsError::Unavailable(why));
        }
        if let Err(error) = git.drop_copy(save.attempt.as_str()).await {
            tracing::warn!(attempt = %save.attempt, %error, "runs.saved_ref_kept");
        }
        Ok(())
    }

    /// Writes each file of `save` as it was left, the staged content too. A file that is no
    /// longer as `before` saw it stops the return.
    async fn put_back(git: &Git, save: &Save, before: &[Standing]) -> Result<(), String> {
        let base = format!("{}^1", save.commit);
        let committed = git.entries_at(Some(&base), &save.paths()).await?;
        // A folder may go where a deleted file stands, so deletions go first.
        let mut order: Vec<usize> = (0..save.files.len()).collect();
        order.sort_by_key(|at| save.files[*at].standing.in_folder());
        for at in order {
            let file = &save.files[at];
            if file.state == SavedState::Failed {
                continue;
            }
            let path = &file.path;
            let now = git.standing(std::slice::from_ref(path)).await?;
            if now.first() != Some(&before[at]) {
                return Err(format!("{path} was changed meanwhile"));
            }
            if file.standing.in_folder() {
                git.write_file(&save.commit, path).await?;
                if let Some(bytes) = file.standing.bytes() {
                    git.write_bytes(path, bytes).await?;
                }
            } else {
                git.remove_file(path).await?;
            }
            if file.standing.staged() != committed.get(path) {
                git.stage_as(path, file.standing.staged()).await?;
            }
        }
        Ok(())
    }

    /// Takes a return that did not finish out of the folder: each path that holds the save's
    /// content or HEAD's, in the folder and staged, goes back to HEAD. One that holds anything
    /// else is somebody's: it is left as it is, and answered. `attempt` still holds the scope;
    /// on an error the save stays marked as being put back.
    pub(crate) async fn undo_restore(
        &self,
        attempt: &Attempt,
        save: &Save,
    ) -> Result<Vec<String>, RunsError> {
        let folder = self.folder_of(attempt).await?;
        let git = self.git_on(&attempt.project_id, &folder).await?;
        // A file the return found in its place was not put there by it.
        let mut files: Vec<&SavedEntry> = save
            .files
            .iter()
            .filter(|file| file.state != SavedState::Failed)
            .collect();
        // As in `clean`: an added file may stand where HEAD has a folder.
        files.sort_by_key(|file| file.change != FileChange::Added);
        let paths: Vec<String> = files.iter().map(|file| file.path.clone()).collect();
        let _claim = self.claim_writes(attempt, &paths).await;
        let read = async {
            let head = git.head().await;
            let committed = git.entries_at(head.as_deref(), &paths).await?;
            let as_head = git.folder_is(head.as_deref(), &paths).await?;
            let as_saved = git.folder_is(Some(&save.commit), &paths).await?;
            let now = git.standing(&paths).await?;
            Ok::<_, String>((committed, as_head, as_saved, now))
        };
        let (committed, as_head, as_saved, now) = read.await.map_err(RunsError::Unavailable)?;
        let (mut kept, mut failed) = (Vec::new(), Vec::new());
        for (at, file) in files.iter().enumerate() {
            let (path, staged) = (&file.path, now[at].staged());
            let head_staged = staged == committed.get(path);
            if as_head[at] && head_staged {
                continue;
            }
            let saved = as_saved[at] || now[at].as_in_folder(&file.standing);
            let ours = (as_head[at] || saved) && (head_staged || staged == file.standing.staged());
            if !ours {
                kept.push(path.clone());
            } else if let Err(error) = git.back_to_head(path).await {
                failed.push(format!("{path}: {error}"));
            }
        }
        if !failed.is_empty() {
            return Err(RunsError::Unavailable(failed.join("; ")));
        }
        self.inner.store.restore_undone(save, &attempt.id).await?;
        Ok(kept)
    }

    /// What an executor is told of files the person started it without.
    pub(crate) fn told_of_skipped(save: &Save) -> String {
        let files: Vec<String> = save
            .files
            .iter()
            .map(|file| match file.standing.in_folder() {
                true => file.path.clone(),
                false => format!("{} (deleted)", file.path),
            })
            .collect();
        format!(
            "Attempt {} of this task ended without a commit, and the person started you without \
             the files it left: {}. Work from the folder as it is. To read one of them as it was \
             left, run `git show {}:./<path>`.",
            save.number,
            files.join(", "),
            save.commit
        )
    }

    /// Claims `paths` as Shadows' own work while the answer lives and a little after, so no
    /// Planner is asked to explain what a save wrote. A folder of the attempt's own is no
    /// Planner's to explain.
    async fn claim_writes(&self, attempt: &Attempt, paths: &[String]) -> Claim {
        if attempt.workspace_id.is_some() {
            return Claim(None);
        }
        let paths: HashSet<String> = paths.iter().cloned().collect();
        let hold = self
            .inner
            .code
            .hold_claiming(&attempt.project_id, move |path| paths.contains(path))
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
