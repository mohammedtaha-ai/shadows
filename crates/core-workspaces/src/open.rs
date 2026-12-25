//! One job: opening the folder and branch of one work.
//!
//! The row is written before anything is made, so a start after a crash knows what was being
//! made and takes it back. Nobody is told of a folder before its row says open.
use std::path::{Path, PathBuf};

use core_projects::ProjectId;

use crate::error::WorkspacesError;
use crate::folder;
use crate::git::{Git, GitError, Merged, Place, Unsaved};
use crate::model::{
    CannotCarry, Opened, ProjectFolder, WorkOwner, Workspace, WorkspaceId, WorkspaceState,
};
use crate::seam::Step;
use crate::store::NewWorkspace;
use crate::{Workspaces, short};

/// How much of a conversation's id names its folder: paths stay short on Windows.
const THREAD_NAMED: usize = 12;

/// A path of the repository as the project names it, whose own folder is `prefix` in there.
fn below<'a>(prefix: &str, path: &'a str) -> Option<&'a str> {
    path.strip_prefix(prefix).filter(|path| !path.is_empty())
}

impl Workspaces {
    /// The owner's workspace, made when it has none that is still going on. It starts from the
    /// commit checked out in the project and the results of `stands_on`, and of what those
    /// stand on. Refused, with nothing left behind, when it cannot be made whole.
    pub async fn open(
        &self,
        project: &ProjectId,
        owner: &WorkOwner,
        stands_on: &[WorkspaceId],
    ) -> Result<Opened, WorkspacesError> {
        let (this, project) = (self.clone(), self.project(project).await?);
        let (owner, stands_on) = (owner.clone(), stands_on.to_vec());
        Self::whole(async move {
            let git = this.git(&project.id, &project.folder);
            // First, for with settings Git cannot read it answers nothing else either.
            git.accepted().await?;
            let place = git.place().await?;
            let _lock = this.lock(&place.common).await;
            this.settle_or_warn(&place.common).await;
            this.open_locked(&project, &place, &owner, &stands_on).await
        })
        .await
    }

    async fn open_locked(
        &self,
        project: &ProjectFolder,
        place: &Place,
        owner: &WorkOwner,
        stands_on: &[WorkspaceId],
    ) -> Result<Opened, WorkspacesError> {
        let found = self.inner.store.of_owner(owner).await?;
        if let Some(live) = found.into_iter().find(|work| work.state.live()) {
            if !Path::new(&live.folder).is_dir() {
                return Err(WorkspacesError::FolderGone(live.folder));
            }
            self.must_be_ours(&live)?;
            self.whole_again(&live).await?;
            return self.opened(project, live).await;
        }
        let git = self.git(&project.id, &place.top);
        let head = git.commit("HEAD").await?.ok_or(WorkspacesError::NoCommit)?;
        let base = self.base(&git, &head, stands_on).await?;
        let id = self.make(project, place, owner, stands_on, &base).await?;
        let work = self.inner.store.get(&id).await?;
        self.opened(project, work).await
    }

    /// The commit a work starts from: `head` with every result it stands on.
    pub(crate) async fn base(
        &self,
        git: &Git,
        head: &str,
        stands_on: &[WorkspaceId],
    ) -> Result<String, WorkspacesError> {
        let mut base = head.to_string();
        for work in self.under(stands_on, true).await? {
            let Some(result) = &work.result else {
                let works = vec![work.id];
                return Err(WorkspacesError::NotReady { works });
            };
            if git.reaches(&base, result).await? {
                continue;
            }
            if git.reaches(result, &base).await? {
                base = result.clone();
                continue;
            }
            base = match git.combine(&base, result, None).await? {
                Merged::Conflict(clash) => {
                    let (work, files) = (work.id, clash.names());
                    return Err(WorkspacesError::BaseConflict { work, files });
                }
                Merged::Clean(tree) => {
                    let message = format!("Base: take work {}", short(work.id.as_str()));
                    git.record(&tree, &[&base, result], &message, None).await?
                }
            };
        }
        Ok(base)
    }

    /// The works of `ids` and all they stand on, the oldest first: each comes after what it
    /// stands on, because a work only ever stands on works made before it. With `applied`,
    /// those that are in the person's branch already are among them.
    pub(crate) async fn under(
        &self,
        ids: &[WorkspaceId],
        applied: bool,
    ) -> Result<Vec<Workspace>, WorkspacesError> {
        let mut found: Vec<Workspace> = Vec::new();
        let mut next: Vec<WorkspaceId> = ids.to_vec();
        while let Some(id) = next.pop() {
            if found.iter().any(|work| work.id == id) {
                continue;
            }
            let work = self.inner.store.get(&id).await?;
            next.extend(work.stands_on.iter().cloned());
            found.push(work);
        }
        found.sort_by_key(|work| work.number);
        let named = |wanted: fn(&Workspace) -> bool| -> Vec<WorkspaceId> {
            let works = found.iter().filter(|work| wanted(work));
            works.map(|work| work.id.clone()).collect()
        };
        let works = named(|work| {
            matches!(
                work.state,
                WorkspaceState::Rejected | WorkspaceState::Undone
            ) || (work.state == WorkspaceState::Deleted && !work.in_branch())
        });
        if !works.is_empty() {
            return Err(WorkspacesError::TakenOut { works });
        }
        let works = named(|work| {
            work.deleting
                || matches!(
                    work.state,
                    WorkspaceState::Opening | WorkspaceState::Open | WorkspaceState::Applying
                )
        });
        if !works.is_empty() {
            return Err(WorkspacesError::NotReady { works });
        }
        found.retain(|work| applied || work.state == WorkspaceState::Ready);
        Ok(found)
    }

    async fn make(
        &self,
        project: &ProjectFolder,
        place: &Place,
        owner: &WorkOwner,
        stands_on: &[WorkspaceId],
        base: &str,
    ) -> Result<WorkspaceId, WorkspacesError> {
        let git = self.git(&project.id, &place.top);
        let near = match owner {
            WorkOwner::Thread { thread_id } => self.thread_folder(&project.id, thread_id)?,
            WorkOwner::Task { .. } => self.near(project.id.as_str())?,
        };
        let real = |path: &Path| dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if real(&near).starts_with(real(&place.top)) {
            // Git, the project's search and its watcher would take the work for the person's.
            let why = "Shadows keeps its data inside the project's own folder".to_string();
            return Err(WorkspacesError::CannotOpen(why));
        }
        // A folder that is there already is somebody else's: another name is taken.
        let (id, top, branch) = loop {
            let id = WorkspaceId::generate();
            let top = near.join(short(id.as_str()));
            let branch = format!("shadows/{}", short(id.as_str()));
            let free = std::fs::symlink_metadata(&top).is_err()
                && std::fs::symlink_metadata(folder::aside(&top)).is_err();
            if free && git.commit(&format!("refs/heads/{branch}")).await?.is_none() {
                break (id, top, branch);
            }
        };
        let text = |path: &Path| {
            let text = path.to_str().map(str::to_string);
            text.ok_or_else(|| WorkspacesError::Invalid("a folder's name is not UTF-8".into()))
        };
        self.inner
            .store
            .insert(NewWorkspace {
                id: &id,
                project: &project.id,
                owner,
                stands_on,
                repository: &place.common,
                project_top: &text(&place.top)?,
                prefix: &place.prefix,
                top: &text(&top)?,
                branch: &branch,
                base,
            })
            .await?;
        let work = self.inner.store.get(&id).await?;
        self.inner.seam.reached(Step::OpenRecorded).await;
        if let Err(error) = self.fill(project, &work).await {
            // What stopped it is the answer; what cannot be cleaned now is cleaned later.
            if let Err(left) = self.take_back_opening(&work).await {
                tracing::warn!(workspace = %id, error = %left, "workspaces.opening_left");
            }
            return Err(error);
        }
        self.inner.seam.reached(Step::FolderMade).await;
        let from = &[WorkspaceState::Opening];
        self.inner
            .store
            .shift(&id, from, WorkspaceState::Open, None, None)
            .await?;
        Ok(id)
    }

    /// The folder this project's workspaces are in, outside the project.
    pub(crate) fn near(&self, project: &str) -> Result<PathBuf, WorkspacesError> {
        Self::made(self.inner.root.join(short(project)))
    }

    /// The folder every work of one conversation is in, there before the first of them: its
    /// session is told once, at its start, where it may write, and must reach no other work.
    pub fn thread_folder(
        &self,
        project: &ProjectId,
        thread: &str,
    ) -> Result<PathBuf, WorkspacesError> {
        Self::thread_folder_in(&self.inner.root, project, thread)
    }

    /// `thread_folder` for whoever is built before this service, by the `root` it is given.
    pub fn thread_folder_in(
        root: &Path,
        project: &ProjectId,
        thread: &str,
    ) -> Result<PathBuf, WorkspacesError> {
        let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
        if thread.is_empty() || !thread.chars().all(plain) {
            return Err(WorkspacesError::Invalid(
                "a conversation's id has letters, digits and `-` only".into(),
            ));
        }
        let end = &thread[thread.len().saturating_sub(THREAD_NAMED)..];
        let root = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
        Self::made(root.join(short(project.as_str())).join(format!("t-{end}")))
    }

    fn made(folder: PathBuf) -> Result<PathBuf, WorkspacesError> {
        match std::fs::create_dir_all(&folder) {
            Ok(()) => Ok(folder),
            Err(error) => Err(WorkspacesError::CannotOpen(format!(
                "`{}`: {error}",
                folder.display()
            ))),
        }
    }

    async fn fill(&self, project: &ProjectFolder, work: &Workspace) -> Result<(), WorkspacesError> {
        let git = self
            .git(&work.project_id, &work.project_top)
            .with_their_long_paths();
        git.add_worktree(&work.top, &work.base, Some(&work.branch))
            .await
            .map_err(|error| match error {
                GitError::Failed { message, .. } => WorkspacesError::CannotOpen(message),
                other => other.into(),
            })?;
        self.carry_into(project, Path::new(&work.folder)).await
    }

    /// Makes the project's place in a new checkout, with copies of the ignored files the person
    /// named. One that Git does not ignore is not copied: it would become the agent's work.
    pub(crate) async fn carry_into(
        &self,
        project: &ProjectFolder,
        to: &Path,
    ) -> Result<(), WorkspacesError> {
        std::fs::create_dir_all(to)
            .map_err(|error| WorkspacesError::CannotOpen(error.to_string()))?;
        let wanted = self.carry(&project.id).await?;
        let ignored = self
            .git(&project.id, &project.folder)
            .ignored(&wanted)
            .await?;
        let paths: Vec<String> = wanted.into_iter().filter(|p| ignored.contains(p)).collect();
        let (from, to) = (project.folder.clone(), to.to_path_buf());
        let failed = folder::blocking(move || folder::copy_all(&from, &to, &paths)).await;
        let failed = failed.map_err(WorkspacesError::CannotOpen)?;
        if !failed.is_empty() {
            tracing::warn!(count = failed.len(), "workspaces.carry_failed");
        }
        Ok(())
    }

    /// The workspace with what is not in it, as the two folders stand now.
    /// Which of these files of the project a work opened now would not have as they are, asked
    /// before one is opened. Refused where `open` is, and makes nothing.
    pub async fn cannot_carry(
        &self,
        project: &ProjectId,
        paths: &[String],
    ) -> Result<CannotCarry, WorkspacesError> {
        let git = self.git(project, &self.project(project).await?.folder);
        git.accepted().await?;
        let prefix = git.place().await?.prefix;
        let (head, listed) = tokio::join!(git.commit("HEAD"), git.unsaved(true));
        head?.ok_or(WorkspacesError::NoCommit)?;
        let listed = listed?;
        let mut cannot = CannotCarry::default();
        for path in paths {
            let whole = format!("{prefix}{path}");
            // Git names an ignored folder, and a repository inside, once for all below it.
            let of_it = |listed: &&Unsaved| {
                listed.path == whole
                    || (listed.path.ends_with('/') && whole.starts_with(&listed.path))
            };
            match listed.iter().find(of_it) {
                Some(listed) if listed.ignored() => cannot.ignored.push(path.clone()),
                Some(_) => cannot.unsaved.push(path.clone()),
                None => {}
            }
        }
        Ok(cannot)
    }

    async fn opened(
        &self,
        project: &ProjectFolder,
        workspace: Workspace,
    ) -> Result<Opened, WorkspacesError> {
        let git = self.git(&project.id, &project.folder);
        let (mut unseen, mut missing) = (Vec::new(), Vec::new());
        for one in git.unsaved(true).await? {
            let Some(path) = below(&workspace.prefix, &one.path) else {
                continue;
            };
            let path = path.to_string();
            if !one.ignored() {
                unseen.push(path);
            } else if std::fs::symlink_metadata(Path::new(&workspace.folder).join(&path)).is_err() {
                missing.push(path);
            }
        }
        let submodules = git.submodules(&workspace.base).await?;
        Ok(Opened {
            workspace,
            unseen,
            missing,
            submodules,
        })
    }

    /// Removes a folder and branch that never opened, and their row. The branch has only the
    /// base; one that has more is not ours to remove.
    pub(crate) async fn take_back_opening(&self, work: &Workspace) -> Result<(), WorkspacesError> {
        self.remove_folder(
            &work.project_id,
            &work.project_top,
            &work.repository,
            &work.top,
        )
        .await?;
        let git = self.git(&work.project_id, &work.project_top);
        let branch = format!("refs/heads/{}", work.branch);
        match git.commit(&branch).await? {
            Some(at) if at == work.base => git.drop_ref(&branch, &at).await?,
            Some(_) => {
                tracing::warn!(workspace = %work.id, "workspaces.opening_branch_moved");
            }
            None => {}
        }
        self.inner.store.forget(&work.id).await
    }

    /// Removes the checkout at `top` from the disk and from Git's list. A folder that is not
    /// the one Shadows made there is left as it is.
    pub(crate) async fn remove_folder(
        &self,
        project: &ProjectId,
        project_top: &str,
        repository: &str,
        top: &str,
    ) -> Result<(), WorkspacesError> {
        let (at, common) = (PathBuf::from(top), repository.to_string());
        let removed = folder::blocking(move || {
            // Git makes the folder just before it writes what links it: an empty one is ours.
            let _ = std::fs::remove_dir(&at);
            if std::fs::symlink_metadata(&at).is_ok() {
                if !Git::is_worktree(&at, &common) {
                    return Err(None);
                }
                folder::move_aside(&at).map_err(Some)?;
            }
            folder::remove_aside(&at).map_err(Some)
        });
        match removed.await.map_err(WorkspacesError::Git)? {
            Ok(()) => {}
            Err(None) => {
                tracing::warn!(folder = top, "workspaces.folder_not_ours");
                return Ok(());
            }
            Err(Some(error)) => {
                tracing::warn!(folder = top, %error, "workspaces.folder_in_use");
                return Err(WorkspacesError::FolderInUse(top.to_string()));
            }
        }
        Ok(self.git(project, project_top).forget_worktree(top).await?)
    }

    /// Refuses a folder that is there but is not the checkout Shadows made.
    pub(crate) fn must_be_ours(&self, work: &Workspace) -> Result<(), WorkspacesError> {
        match Git::is_worktree(Path::new(&work.top), &work.repository) {
            true => Ok(()),
            false => Err(WorkspacesError::NotOurFolder(work.top.clone())),
        }
    }
}
