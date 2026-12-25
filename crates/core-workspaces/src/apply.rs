//! One job: moving the person's branch to a commit made aside, whole or not at all.
//!
//! What would stop Git is looked for first, while nothing has changed. The row then says
//! applying, Git moves the branch, and only what the repository holds afterwards says whether
//! it did: never Git's exit, and never what was meant to happen.
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use core_db::{CommandContext, Storage};
use serde::Serialize;

use crate::Workspaces;
use crate::error::WorkspacesError;
use crate::folder;
use crate::git::{Change, Entry, Git};
use crate::model::{AcceptedOver, ApplyOutcome, Held, PreparedId, WorkspaceId};
use crate::prepare::prepared_ref;
use crate::seam::Step;
use crate::store::{Move, MoveKind, MoveState};

/// Whether two names that differ only in case are one file here.
const ONE_CASE: bool = cfg!(any(windows, target_os = "macos"));

/// What stops the move is told as this when nothing better is known after a restart.
const STOPPED: &str = "Shadows stopped before this was finished, so nothing was applied";

/// One file a move changes on the disk.
pub(crate) struct Touched<'a> {
    pub(crate) path: &'a str,
    pub(crate) old: Option<&'a Entry>,
    /// The name it has afterwards: another only when a rename changes nothing but the case.
    pub(crate) new: Option<&'a str>,
}

/// The files of `changes` on the disk. Where case does not tell names apart, a file renamed
/// only in case is one file.
pub(crate) fn touched(changes: &[Change]) -> Vec<Touched<'_>> {
    let folded = |change: &Change| match ONE_CASE {
        true => change.path.to_lowercase(),
        false => change.path.clone(),
    };
    let files = || changes.iter().filter(|change| change.on_disk());
    let added: HashMap<String, &str> = files()
        .filter(|change| change.old.is_none())
        .map(|change| (folded(change), change.path.as_str()))
        .collect();
    let gone: BTreeSet<String> = files()
        .filter(|change| change.new.is_none())
        .map(&folded)
        .collect();
    files()
        .filter(|change| change.old.is_some() || !gone.contains(&folded(change)))
        .map(|change| Touched {
            path: &change.path,
            old: change.old.as_ref(),
            new: match &change.new {
                Some(_) => Some(&change.path),
                None => added.get(&folded(change)).copied(),
            },
        })
        .collect()
}

/// The person's word over checks that did not pass on a prepared result.
#[derive(Debug, Clone, Serialize)]
pub struct Despite {
    /// Why it is taken all the same, in one line.
    pub reason: String,
    /// The checks that did not pass, by the work they judge.
    pub checks: Vec<(WorkspaceId, Vec<String>)>,
}

/// The longest reason that fits a line of a commit's record.
const REASON: usize = 300;

impl Despite {
    /// Refused without a reason, or without a check it is over.
    fn checked(mut self) -> Result<Self, WorkspacesError> {
        let invalid = |why: &str| Err(WorkspacesError::Invalid(why.into()));
        self.reason = self.reason.trim().to_string();
        if self.reason.is_empty() {
            return invalid("say why it is accepted over its checks");
        }
        if self.reason.chars().any(char::is_control) || self.reason.chars().count() > REASON {
            return invalid("the reason is one line of at most 300 characters");
        }
        if self.checks.iter().all(|(_, checks)| checks.is_empty()) {
            return invalid("no check stands against it");
        }
        Ok(self)
    }
}

impl Workspaces {
    /// Moves the person's branch to a prepared result. Refused when the branch is not where it
    /// was then. Held, with nothing changed, when the person's uncommitted work or another
    /// program is in the way; the same prepared result can then be applied again.
    pub async fn apply(
        &self,
        command: String,
        id: &PreparedId,
    ) -> Result<ApplyOutcome, WorkspacesError> {
        let params = serde_json::json!({ "prepared": id });
        let ctx = CommandContext::user(command, "workspace.apply", params);
        self.apply_as(ctx, id, None).await
    }

    /// `apply` over checks that did not pass on this very result, by the person's own word. The
    /// word goes into the commit's message and stays on each work, also once it is undone.
    pub async fn apply_despite(
        &self,
        command: String,
        id: &PreparedId,
        despite: Despite,
    ) -> Result<ApplyOutcome, WorkspacesError> {
        let despite = despite.checked()?;
        let params = serde_json::json!({ "prepared": id, "despite": despite });
        let ctx = CommandContext::user(command, "workspace.apply", params);
        self.apply_as(ctx, id, Some(despite)).await
    }

    async fn apply_as(
        &self,
        ctx: CommandContext,
        id: &PreparedId,
        despite: Option<Despite>,
    ) -> Result<ApplyOutcome, WorkspacesError> {
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let store = &this.inner.store;
            let project = store.get_move(&id).await?.project_id;
            let _lock = this.lock(&store.get_move(&id).await?.repository).await;
            // A step of this very command that a crash cut short is finished here.
            this.settle(&store.get_move(&id).await?.repository).await?;
            let mut moving = match store.replay(&ctx, &project).await? {
                Some(done) => store.get_move(&PreparedId::from_recorded(done)).await?,
                None => store.get_move(&id).await?,
            };
            match moving.state {
                MoveState::Applied => {}
                MoveState::Prepared if moving.kind == MoveKind::Apply => {
                    if let Some(despite) = &despite {
                        moving = this.sign(moving, despite).await?;
                    }
                    if let Some(reason) = this.move_branch(&moving, &ctx).await? {
                        return Ok(ApplyOutcome::Held { reason });
                    }
                }
                _ => {
                    let why = "it is not waiting any more".to_string();
                    return Err(WorkspacesError::PrepareAgain(why));
                }
            }
            Ok(ApplyOutcome::Applied {
                works: moving.works(),
                commit: moving.commit,
            })
        })
        .await
    }

    /// The prepared result with the person's word in the message of its last commit: the same
    /// files and parents, so what was checked is what is applied.
    async fn sign(&self, mut moving: Move, despite: &Despite) -> Result<Move, WorkspacesError> {
        let at = Storage::now();
        let mut names = BTreeSet::new();
        for (work, checks) in &despite.checks {
            let taken = moving.steps.iter_mut().find(|step| step.work == *work);
            let step = taken.ok_or_else(|| {
                WorkspacesError::Invalid("a check is of a work this does not take".into())
            })?;
            names.extend(checks.iter().map(String::as_str));
            step.over = (!checks.is_empty()).then(|| AcceptedOver {
                checks: checks.clone(),
                reason: despite.reason.clone(),
                at: at.clone(),
            });
        }
        let last = moving.steps.iter().rposition(|step| step.commit.is_some());
        // None when the branch has every file already: then there is no commit to write it in.
        if let Some(last) = last {
            let git = self.git(&moving.project_top);
            let before = moving.steps[..last].iter().rev();
            let before = before.filter_map(|step| step.commit.as_ref()).next();
            let parents = [
                before.unwrap_or(&moving.head).as_str(),
                moving.steps[last].result.as_str(),
            ];
            let subject = git.subject(&moving.commit).await?;
            let names = Vec::from_iter(names).join(", ");
            let message = format!(
                "{subject}\n\nAccepted over checks that did not pass: {names}\nReason: {}",
                despite.reason
            );
            let commit = git.record(&moving.tree, &parents, &message, None).await?;
            git.set_ref(&prepared_ref(&moving.id), &commit, None)
                .await?;
            moving.steps[last].commit = Some(commit.clone());
            moving.commit = commit;
        }
        self.inner.store.sign_move(&moving).await?;
        Ok(moving)
    }

    /// Moves the branch, or answers what is in the way. The caller has the repository's lock.
    pub(crate) async fn move_branch(
        &self,
        moving: &Move,
        ctx: &CommandContext,
    ) -> Result<Option<Held>, WorkspacesError> {
        let git = self.git(&moving.project_top);
        if let Some(moved) = Self::moved(&git, moving).await? {
            self.let_go(moving).await?;
            return Err(WorkspacesError::PrepareAgain(moved.into()));
        }
        let changes = git.between(&moving.head, &moving.commit).await?;
        if let Some(reason) = Self::in_the_way(&git, moving, &changes).await? {
            if moving.kind == MoveKind::Apply {
                for work in moving.works() {
                    self.hold(&work, reason.clone()).await?;
                }
            }
            return Ok(Some(reason));
        }
        let new = changes.iter().filter(|change| change.new.is_some());
        let new = new.map(|change| change.path.as_str());
        let new_folders = folder::missing_folders(Path::new(&moving.project_top), new);
        let store = &self.inner.store;
        store.begin_move(moving, ctx, &new_folders).await?;
        self.inner.seam.reached(Step::MoveRecorded).await;
        let said = git.fast_forward(&moving.commit).await.err();
        if said.is_none() {
            self.inner.seam.reached(Step::BranchMoved).await;
        }
        let moving = store.get_move(&moving.id).await?;
        self.conclude(&moving, said.map(|error| error.to_string()))
            .await
    }

    /// How the person's branch is not where it was when this was made.
    async fn moved(git: &Git, moving: &Move) -> Result<Option<&'static str>, WorkspacesError> {
        if git.branch().await?.as_ref() != Some(&moving.branch) {
            return Ok(Some("another branch is checked out"));
        }
        if git.commit("HEAD").await?.as_ref() != Some(&moving.head) {
            return Ok(Some("it does not end at the same commit"));
        }
        Ok(None)
    }

    /// What would stop the move, or be lost by it: the person's work first, then programs that
    /// hold a file.
    async fn in_the_way(
        git: &Git,
        moving: &Move,
        changes: &[Change],
    ) -> Result<Option<Held>, WorkspacesError> {
        let files = Self::edits(git, moving, changes).await?;
        if !files.is_empty() {
            return Ok(Some(Held::YourEdits { files }));
        }
        let old = touched(changes).into_iter().filter(|t| t.old.is_some());
        let old: Vec<String> = old.map(|touched| touched.path.to_string()).collect();
        let top = Path::new(&moving.project_top).to_path_buf();
        let files = folder::blocking(move || folder::in_use(&top, old)).await;
        let files = files.map_err(WorkspacesError::Git)?;
        Ok((!files.is_empty()).then_some(Held::FilesInUse { files }))
    }

    /// The person's uncommitted work where the move writes: an edit, a removal, something
    /// staged, a file Git does not know or ignores. Git's own look misses two of them: it
    /// brings a file they removed back without a word, and a mark in the index can hide an edit.
    async fn edits(
        git: &Git,
        moving: &Move,
        changes: &[Change],
    ) -> Result<Vec<String>, WorkspacesError> {
        let top = Path::new(&moving.project_top);
        let touched = touched(changes);
        let old = touched.iter().filter(|t| t.old.is_some()).map(|t| t.path);
        let old: Vec<&str> = old.collect();
        let mut found: BTreeSet<String> = git
            .differing(&moving.head, &old)
            .await?
            .into_iter()
            .collect();
        let paths: Vec<&str> = changes.iter().map(|change| change.path.as_str()).collect();
        let staged = git.staged(&paths).await?;
        for change in changes {
            if staged.get(&change.path) != change.old.as_ref() {
                found.insert(change.path.clone());
            }
        }
        let going = |path: &str| (touched.iter()).any(|t| t.path == path && t.new.is_none());
        for new in touched.iter().filter(|t| t.old.is_none()) {
            match std::fs::symlink_metadata(top.join(new.path)) {
                // A folder gives way when Git knows all that is in it and takes it away.
                Ok(there) if there.is_dir() => found.extend(git.others(new.path).await?),
                Ok(_) => {
                    found.insert(new.path.to_string());
                }
                Err(_) => {
                    // A file, or a link that leads elsewhere, where a folder is needed.
                    let above = new.path.match_indices('/').map(|(at, _)| &new.path[..at]);
                    let blocks = |at: &&str| {
                        let there = std::fs::symlink_metadata(top.join(at));
                        there.is_ok_and(|there| !there.is_dir()) && !going(at)
                    };
                    found.extend(above.into_iter().find(blocks).map(str::to_string));
                }
            }
        }
        Ok(found.into_iter().collect())
    }

    /// Settles a move whose row says applying by what the branch holds: done when it holds the
    /// commit, else every file put back and the works waiting again, with the reason.
    pub(crate) async fn conclude(
        &self,
        moving: &Move,
        said: Option<String>,
    ) -> Result<Option<Held>, WorkspacesError> {
        let git = self.git(&moving.project_top);
        let holds = match git.commit(&moving.branch).await? {
            Some(tip) => git.reaches(&tip, &moving.commit).await?,
            None => false,
        };
        if holds {
            let command = moving.command.as_ref().ok_or_else(|| {
                WorkspacesError::Git("a move that began has no command on its row".into())
            })?;
            let store = &self.inner.store;
            store.finish_move(moving, &command.context()).await?;
            // The branch holds the commit now: what was made to prepare it can go, or later.
            let moved = store.get_move(&moving.id).await?;
            if let Err(error) = self.let_go(&moved).await {
                tracing::warn!(prepared = %moving.id, %error, "workspaces.prepared_left");
            }
            return Ok(None);
        }
        let files = self.put_back(&git, moving).await?;
        if !files.is_empty() {
            return Err(WorkspacesError::Unfinished { files });
        }
        let changes = git.between(&moving.head, &moving.commit).await?;
        let reason = match Self::in_the_way(&git, moving, &changes).await? {
            Some(reason) => reason,
            None => Held::Failed {
                message: said.unwrap_or_else(|| STOPPED.into()),
            },
        };
        self.inner.store.take_back_move(moving, &reason).await?;
        if moving.kind == MoveKind::Undo {
            self.let_go(&self.inner.store.get_move(&moving.id).await?)
                .await?;
        }
        Ok(Some(reason))
    }

    /// The branch did not move, yet some of its files may be the move's. Those, and only those,
    /// become again what the branch has. Answers the ones a program still holds.
    async fn put_back(&self, git: &Git, moving: &Move) -> Result<Vec<String>, WorkspacesError> {
        let top = Path::new(&moving.project_top);
        let mut changes = git.between(&moving.head, &moving.commit).await?;
        // What the person has checked out since then holds is theirs, not this move's.
        let paths: Vec<&str> = changes.iter().map(|change| change.path.as_str()).collect();
        let now = git.entries("HEAD", &paths).await?;
        changes.retain(|change| now.get(&change.path) == change.old.as_ref());

        for half in Self::half_changed(git, moving, &changes).await? {
            if half.old.is_none()
                && !blocked(top, half.path)
                && let Err(error) = std::fs::remove_file(top.join(half.path))
            {
                tracing::warn!(file = half.path, %error, "workspaces.put_back_failed");
            }
        }
        for made in moving.new_folders.iter().rev() {
            // Only an empty one goes.
            let _ = std::fs::remove_dir(top.join(made));
        }
        let old = Self::half_changed(git, moving, &changes).await?;
        // Git would remove a whole folder that stands where it writes a file.
        let old = (old.iter()).filter(|half| half.old.is_some() && !blocked(top, half.path));
        let old: Vec<&str> = old.map(|half| half.path).collect();
        if let Err(error) = git.write_files(&moving.head, &old).await {
            tracing::warn!(%error, "workspaces.put_back_failed");
        }
        let paths: Vec<&str> = changes.iter().map(|change| change.path.as_str()).collect();
        let staged = git.staged(&paths).await?;
        // A file written again can have other line ends, so another size than its entry
        // remembers, and Git would call it changed for that alone: its entry is set anew too.
        let is_back = |change: &&Change| match staged.get(&change.path) {
            entry if entry == change.new.as_ref() => true,
            entry => entry == change.old.as_ref() && old.contains(&change.path.as_str()),
        };
        let mut back: Vec<(&str, Option<&Entry>)> = changes
            .iter()
            .filter(is_back)
            .map(|change| (change.path.as_str(), change.old.as_ref()))
            .collect();
        // A name can go from file to folder: what leaves makes room for what comes.
        back.sort_by_key(|(_, entry)| entry.is_some());
        git.set_index(&back).await?;
        let left = Self::half_changed(git, moving, &changes).await?;
        Ok(left.iter().map(|half| half.path.to_string()).collect())
    }

    /// The files a stopped move left as its own: its new content, the beginning of it, or
    /// nothing where the old file was. Any other content is the person's.
    async fn half_changed<'a>(
        git: &Git,
        moving: &Move,
        changes: &'a [Change],
    ) -> Result<Vec<Touched<'a>>, WorkspacesError> {
        let top = Path::new(&moving.project_top);
        let touched = touched(changes);
        let old: Vec<&str> = (touched.iter().filter(|t| t.old.is_some()))
            .map(|t| t.path)
            .collect();
        let new: Vec<&str> = touched.iter().filter_map(|t| t.new).collect();
        let not_old = git.differing(&moving.head, &old).await?;
        let not_new = git.differing(&moving.commit, &new).await?;
        let mut half = Vec::new();
        for one in touched {
            let at = top.join(one.path);
            let there = std::fs::symlink_metadata(&at).is_ok_and(|found| !found.is_dir());
            let as_it_was = match one.old {
                Some(_) => there && !not_old.contains(one.path),
                None => !there,
            };
            let is_half = match one.new {
                _ if as_it_was => false,
                _ if !there => true,
                Some(new) if !not_new.contains(new) => true,
                Some(new) => {
                    let whole = git.as_written(&moving.commit, new).await?;
                    let found = std::fs::read(&at).ok();
                    found.is_some_and(|found| whole.starts_with(&found))
                }
                None => false,
            };
            if is_half {
                half.push(one);
            }
        }
        Ok(half)
    }
}

/// Whether something other than the file itself stands where `path` is written: a folder of its
/// name, or a file or link where a folder above it was.
fn blocked(top: &Path, path: &str) -> bool {
    let is = |at: &str, folder: bool| {
        let found = std::fs::symlink_metadata(top.join(at));
        found.is_ok_and(|found| found.is_dir() == folder)
    };
    is(path, true)
        || path
            .match_indices('/')
            .any(|(at, _)| is(&path[..at], false))
}
