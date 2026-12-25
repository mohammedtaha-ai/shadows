//! One job: combining results with the person's branch, aside.
//!
//! Git combines them without a folder, so a conflict is known before anything is made. Each work
//! is one merge commit of its own, so each can be taken back alone.
use std::path::{Path, PathBuf};

use core_projects::ProjectId;

use crate::error::WorkspacesError;
use crate::git::{Git, GitError, Merged};
use crate::model::{ChangedFile, Held, Prepared, PreparedId, Preparing};
use crate::model::{ProjectFolder, Workspace, WorkspaceId, WorkspaceState};
use crate::seam::Step;
use crate::store::{Move, MoveKind, MoveState, MoveStep};
use crate::{Workspaces, short};

/// Git keeps a commit nothing names for two weeks; the person's own cleaning can take it sooner.
pub(crate) const CLEANED: &str = "Git has cleaned it away";

/// What names a commit made aside while a branch moves to it, and at no other time: every Git
/// program of the person's lists what has a name.
pub(crate) fn kept_name(id: &str) -> String {
    format!("refs/shadows/prepared/{id}")
}

impl Prepared {
    fn of(moving: Move, files: Vec<ChangedFile>) -> Self {
        Self {
            takes: moving.works(),
            id: moving.id,
            project_id: moving.project_id,
            branch: moving.branch,
            head: moving.head,
            commit: moving.commit,
            tree: moving.tree,
            files,
        }
    }
}

impl Workspaces {
    /// What `prepare` takes for `works`: them and every waiting work they stand on, the oldest
    /// first.
    pub async fn taken_with(
        &self,
        works: &[WorkspaceId],
    ) -> Result<Vec<Workspace>, WorkspacesError> {
        self.under(works, false).await
    }

    /// Combines `works`, and every waiting work they stand on, with the branch checked out in
    /// the project. What the person did by hand in them is committed first, as theirs.
    pub async fn prepare(
        &self,
        project: &ProjectId,
        works: &[WorkspaceId],
    ) -> Result<Preparing, WorkspacesError> {
        if works.is_empty() {
            return Err(WorkspacesError::Invalid("name a work to take".into()));
        }
        let (this, works) = (self.clone(), works.to_vec());
        let project = self.project(project).await?;
        Self::whole(async move {
            let place = this.git(&project.id, &project.folder).place().await?;
            let _lock = this.lock(&place.common).await;
            this.settle_or_warn(&place.common).await;
            let git = this.git(&project.id, &place.top);
            let (branch, head) = tokio::join!(git.branch(), git.commit("HEAD"));
            let branch = branch?.ok_or(WorkspacesError::NoBranch)?;
            let head = head?.ok_or(WorkspacesError::NoCommit)?;
            for id in &works {
                let work = this.inner.store.get(id).await?;
                if work.project_id != project.id {
                    let why = "a work belongs to another project".to_string();
                    return Err(WorkspacesError::Invalid(why));
                }
                if work.state != WorkspaceState::Ready {
                    let (found, wanted) = (work.state, "accepted");
                    return Err(WorkspacesError::WrongState { found, wanted });
                }
            }
            let (mut commit, mut tree) = (head.clone(), None);
            let mut steps = Vec::new();
            for work in this.under(&works, false).await? {
                let work = this.take_up(&work).await?;
                let result = work.result.clone().unwrap_or_default();
                // Asked at once: starting Git is most of their time.
                let (reached, merged, subject) = tokio::join!(
                    git.reaches(&commit, &result),
                    git.combine(&commit, &result, None),
                    git.subject(&result)
                );
                if reached? {
                    let (work, commit, over) = (work.id, None, None);
                    steps.push(MoveStep {
                        work,
                        result,
                        commit,
                        over,
                    });
                    continue;
                }
                let merged = match merged? {
                    Merged::Clean(tree) => tree,
                    Merged::Conflict(clash) => {
                        let files = clash.names();
                        let reason = Held::Conflict {
                            files: files.clone(),
                        };
                        for id in &works {
                            this.hold(id, reason.clone()).await?;
                        }
                        let work = work.id;
                        return Ok(Preparing::Conflict { work, files });
                    }
                };
                let (work_id, subject) = (work.id, subject?);
                let message = format!("Take work {}: {subject}", short(work_id.as_str()));
                commit = git
                    .record(&merged, &[&commit, &result], &message, None)
                    .await?;
                tree = Some(merged);
                steps.push(MoveStep {
                    work: work_id,
                    result,
                    commit: Some(commit.clone()),
                    over: None,
                });
            }
            let new = Move {
                id: PreparedId::generate(),
                project_id: project.id.clone(),
                kind: MoveKind::Apply,
                repository: place.common.clone(),
                project_top: place.top.to_string_lossy().into_owned(),
                branch,
                tree: match tree {
                    Some(tree) => tree,
                    None => git.tree(&commit).await?,
                },
                head,
                commit,
                steps,
                new_folders: Vec::new(),
                line_ends: Vec::new(),
                folder: None,
                command: None,
                state: MoveState::Prepared,
            };
            this.inner.store.insert_move(&new).await?;
            let files = git.changed(&new.head, &new.commit).await?;
            let takes = new.works();
            for id in &takes {
                // They combine now, whatever stood in the way before.
                let reason = this.inner.store.get(id).await?.reason;
                if matches!(reason, Some(Held::Conflict { .. })) {
                    let from = &[WorkspaceState::Ready];
                    let to = WorkspaceState::Ready;
                    this.inner.store.shift(id, from, to, None, None).await?;
                }
            }
            Ok(Preparing::Ready {
                prepared: Prepared::of(new, files),
            })
        })
        .await
    }

    /// A combined result that still waits to be applied.
    pub async fn prepared(&self, id: &PreparedId) -> Result<Prepared, WorkspacesError> {
        let moving = self.inner.store.get_move(id).await?;
        if moving.state != MoveState::Prepared || moving.kind != MoveKind::Apply {
            let why = "it is not waiting any more".to_string();
            return Err(WorkspacesError::PrepareAgain(why));
        }
        let git = self.git(&moving.project_id, &moving.project_top);
        Self::still_there(&git, &moving).await?;
        let files = git.changed(&moving.head, &moving.commit).await?;
        Ok(Prepared::of(moving, files))
    }

    async fn still_there(git: &Git, moving: &Move) -> Result<(), WorkspacesError> {
        match git.commit(&moving.commit).await? {
            Some(_) => Ok(()),
            None => Err(WorkspacesError::PrepareAgain(CLEANED.into())),
        }
    }

    /// A throwaway folder with the combined files, for their checks; made at the first ask. It
    /// goes when the result is applied or dropped.
    pub async fn prepared_folder(&self, id: &PreparedId) -> Result<PathBuf, WorkspacesError> {
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let moving = this.inner.store.get_move(&id).await?;
            let _lock = this.lock(&moving.repository).await;
            let moving = this.inner.store.get_move(&id).await?;
            if moving.state != MoveState::Prepared {
                let why = "it is not waiting any more".to_string();
                return Err(WorkspacesError::PrepareAgain(why));
            }
            let person = this.git(&moving.project_id, &moving.project_top);
            // Every work of a move is one project's, at one place in the repository.
            let prefix = match moving.steps.first() {
                Some(step) => this.inner.store.get(&step.work).await?.prefix,
                None => String::new(),
            };
            let prefix = prefix.trim_end_matches('/');
            if let Some(top) = &moving.folder {
                let folder = Path::new(top).join(prefix);
                if folder.is_dir() {
                    return Ok(folder);
                }
            }
            Self::still_there(&person, &moving).await?;
            let top = this.near(moving.project_id.as_str())?;
            let top = top.join(short(id.as_str()));
            if std::fs::symlink_metadata(&top).is_ok() {
                let why = format!("`{}` is there already", top.display());
                return Err(WorkspacesError::CannotOpen(why));
            }
            let text = top.to_string_lossy().into_owned();
            this.inner.store.set_move_folder(&id, Some(&text)).await?;
            let made = person
                .with_their_long_paths()
                .add_worktree(&text, &moving.commit, None)
                .await;
            if let Err(error) = made {
                this.drop_folder(&moving, &text).await?;
                return Err(match error {
                    GitError::Failed { message, .. } => WorkspacesError::CannotOpen(message),
                    other => other.into(),
                });
            }
            this.inner.seam.reached(Step::PreparedFolderMade).await;
            let folder = top.join(prefix);
            let project = ProjectFolder {
                id: moving.project_id.clone(),
                folder: Path::new(&moving.project_top).join(prefix),
            };
            this.carry_into(&project, &folder).await?;
            Ok(folder)
        })
        .await
    }

    /// Its checks are over: the folder `prepared_folder` made goes, the result stays.
    pub async fn leave_folder(&self, id: &PreparedId) -> Result<(), WorkspacesError> {
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let moving = this.inner.store.get_move(&id).await?;
            let _lock = this.lock(&moving.repository).await;
            let moving = this.inner.store.get_move(&id).await?;
            match &moving.folder {
                Some(folder) => this.drop_folder(&moving, folder).await,
                None => Ok(()),
            }
        })
        .await
    }

    /// Nobody will apply it: it waits no more, and its folder goes.
    pub async fn discard(&self, id: &PreparedId) -> Result<(), WorkspacesError> {
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let moving = this.inner.store.get_move(&id).await?;
            let _lock = this.lock(&moving.repository).await;
            this.let_go(&this.inner.store.get_move(&id).await?).await
        })
        .await
    }

    /// Removes what was made only for this move. One that is applying is not touched.
    pub(crate) async fn let_go(&self, moving: &Move) -> Result<(), WorkspacesError> {
        if moving.state == MoveState::Applying {
            return Ok(());
        }
        self.inner.store.drop_move(&moving.id).await?;
        if let Some(folder) = &moving.folder {
            self.drop_folder(moving, folder).await?;
        }
        Ok(())
    }

    async fn drop_folder(&self, moving: &Move, folder: &str) -> Result<(), WorkspacesError> {
        self.remove_folder(
            &moving.project_id,
            &moving.project_top,
            &moving.repository,
            folder,
        )
        .await?;
        self.inner.store.set_move_folder(&moving.id, None).await
    }
}
