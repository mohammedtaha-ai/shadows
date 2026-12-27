//! One job: removing a workspace's folder and branch, once what only they hold is kept.
//!
//! Every step can be done again: a start after a crash goes on from whatever is left.
use std::path::{Path, PathBuf};

use core_db::CommandContext;

use crate::error::WorkspacesError;
use crate::folder;
use crate::git::Git;
use crate::model::{Deleted, Workspace, WorkspaceId, WorkspaceState};
use crate::seam::Step;
use crate::{Workspaces, short};

/// Where a deleted work is kept, in the project's own repository.
fn kept_ref(id: &WorkspaceId) -> String {
    format!("refs/shadows/kept/{id}")
}

fn deletion(command: String, id: &WorkspaceId, review: Option<String>) -> CommandContext {
    let mut params = serde_json::json!({ "workspace": id, "accept_not_kept": review.is_some() });
    if let Some(review) = review {
        params["loss_review"] = review.into();
    }
    CommandContext::user(command, "workspace.delete", params)
}

impl Workspaces {
    /// Deletes a workspace. Its uncommitted files, and its commits the person's branch does not
    /// have, are kept under a reference the answer names. Files Git ignores, and repositories
    /// made inside, cannot be kept. Consent is scoped to a specific preview.
    pub async fn delete(
        &self,
        command: String,
        id: &WorkspaceId,
        loss_review: Option<String>,
    ) -> Result<Deleted, WorkspacesError> {
        let ctx = deletion(command, id, loss_review);
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let store = &this.inner.store;
            let repository = store.get(&id).await?.repository;
            let _lock = this.lock(&repository).await;
            this.settle_or_warn(&repository).await;
            let work = store.get(&id).await?;
            store.replay(&ctx, &work.project_id).await?;
            if let Some(deleted) = work.deleted {
                return Ok(deleted);
            }
            if matches!(
                work.state,
                WorkspaceState::Opening | WorkspaceState::Applying
            ) {
                let (found, wanted) = (work.state, "deleted");
                return Err(WorkspacesError::WrongState { found, wanted });
            }
            if matches!(work.state, WorkspaceState::Open | WorkspaceState::Ready) {
                let works = this.above(&id).await?.into_iter();
                let works: Vec<WorkspaceId> = works
                    .filter(|other| other.state.live())
                    .map(|other| other.id)
                    .collect();
                if !works.is_empty() {
                    return Err(WorkspacesError::StoodOn { works });
                }
            }
            if std::fs::symlink_metadata(&work.top).is_ok() {
                this.must_be_ours(&work)?;
                this.whole_again(&work).await?;
                this.check_loss(&work, &ctx).await?;
            }
            store.begin_delete(&id, &ctx).await?;
            this.inner.seam.reached(Step::DeleteRecorded).await;
            this.finish_delete(&work, &ctx).await?;
            let deleted = store.get(&id).await?.deleted;
            deleted.ok_or_else(|| WorkspacesError::Git("the work is not deleted".into()))
        })
        .await
    }

    async fn check_loss(
        &self,
        work: &Workspace,
        ctx: &CommandContext,
    ) -> Result<(), WorkspacesError> {
        let (_, files) = self.uncommitted(work).await?;
        if !files.is_empty() {
            let review = Self::loss_review(work, &files).await?;
            let expected = deletion(ctx.command_id.clone(), &work.id, review);
            if expected.request_fingerprint != ctx.request_fingerprint {
                return Err(WorkspacesError::NotKept { files });
            }
        }
        Ok(())
    }

    /// Goes on with a deletion that has begun, from wherever it was left.
    pub(crate) async fn finish_delete(
        &self,
        work: &Workspace,
        ctx: &CommandContext,
    ) -> Result<(), WorkspacesError> {
        let store = &self.inner.store;
        let person = self.git(&work.project_id, &work.project_top);
        let top = PathBuf::from(&work.top);
        let there = std::fs::symlink_metadata(&top).is_ok();
        let kept = person.commit(&kept_ref(&work.id)).await?;
        // With the folder out of its place, what it held was kept before.
        if there || kept.is_none() {
            self.keep_all(work, &person, there).await?;
        }
        self.inner.seam.reached(Step::WorkKept).await;
        if there {
            self.must_be_ours(work)?;
            // A background writer or an interrupted deletion may have left
            // new ignored files since the person confirmed the preview.
            if let Err(error) = self.check_loss(work, ctx).await {
                self.stop_delete(work, &person).await?;
                return Err(error);
            }
            let from = top.clone();
            let moved = folder::blocking(move || folder::move_aside(&from)).await;
            if let Err(error) = moved.map_err(WorkspacesError::Git)? {
                tracing::warn!(workspace = %work.id, %error, "workspaces.folder_in_use");
                self.stop_delete(work, &person).await?;
                return Err(WorkspacesError::FolderInUse(work.top.clone()));
            }
        }
        self.inner.seam.reached(Step::FolderAside).await;
        let removed = folder::blocking(move || folder::remove_aside(&top)).await;
        if let Err(error) = removed.map_err(WorkspacesError::Git)? {
            // The work is kept and out of the way; the rest goes at the next step or start.
            tracing::warn!(workspace = %work.id, %error, "workspaces.folder_in_use");
            return Err(WorkspacesError::FolderInUse(work.top.clone()));
        }
        person.forget_worktree(&work.top).await?;
        self.inner.seam.reached(Step::FolderGone).await;
        self.drop_branch(work, &person).await?;
        store.finish_delete(work, ctx).await
    }

    /// Keeps under one reference every file and commit that only this workspace has, and writes
    /// on its row how many there were.
    async fn keep_all(
        &self,
        work: &Workspace,
        person: &Git,
        there: bool,
    ) -> Result<(), WorkspacesError> {
        let tip = person
            .commit(&format!("refs/heads/{}", work.branch))
            .await?;
        let (mut last, mut files) = (tip.clone(), 0);
        if there {
            self.must_be_ours(work)?;
            let git = self.git(&work.project_id, &work.top);
            let by = git.person().await;
            let message = format!("Kept from work {}", short(work.id.as_str()));
            if let Some((commit, held)) = git.snapshot(tip.as_deref(), &message, &by).await? {
                (last, files) = (Some(commit), held);
            }
        }
        let head = person.commit("HEAD").await?;
        let not: Vec<&str> = [Some(work.base.as_str()), head.as_deref()]
            .into_iter()
            .flatten()
            .collect();
        // The commit the files are kept in is not one of the work's.
        let mut own: Vec<String> = tip.into_iter().collect();
        if there {
            own.extend(self.git(&work.project_id, &work.top).commit("HEAD").await?);
        }
        let own: Vec<&str> = own.iter().map(String::as_str).collect();
        let commits = match own.is_empty() {
            true => 0,
            false => person.count(&own, &not).await?,
        };
        let name = kept_ref(&work.id);
        let kept_ref = match last {
            Some(commit) if files > 0 || person.count(&[&commit], &not).await? > 0 => {
                person.set_ref(&name, &commit, None).await?;
                Some(name)
            }
            _ => None,
        };
        let kept = Deleted {
            files,
            commits,
            kept_ref,
        };
        self.inner.store.kept(&work.id, &kept).await
    }

    /// The folder stays, so nothing needs to be kept elsewhere: the work is as it was.
    async fn stop_delete(&self, work: &Workspace, person: &Git) -> Result<(), WorkspacesError> {
        let name = kept_ref(&work.id);
        if let Some(at) = person.commit(&name).await? {
            person.drop_ref(&name, &at).await?;
        }
        let nothing = Deleted {
            files: 0,
            commits: 0,
            kept_ref: None,
        };
        self.inner.store.kept(&work.id, &nothing).await?;
        self.inner.store.stop_delete(&work.id).await
    }

    /// Removes the work's branch, only when all it holds is somewhere else and nobody has it
    /// checked out.
    async fn drop_branch(&self, work: &Workspace, person: &Git) -> Result<(), WorkspacesError> {
        let branch = format!("refs/heads/{}", work.branch);
        let Some(tip) = person.commit(&branch).await? else {
            return Ok(());
        };
        let mut held = vec![work.base.clone()];
        for name in ["HEAD".to_string(), kept_ref(&work.id)] {
            held.extend(person.commit(&name).await?);
        }
        let held: Vec<&str> = held.iter().map(String::as_str).collect();
        if person.count(&[&tip], &held).await? > 0 {
            let why = format!("the branch `{}` holds work that is not kept", work.branch);
            return Err(WorkspacesError::Git(why));
        }
        if person.checked_out(&branch).await? {
            tracing::warn!(branch = work.branch, "workspaces.branch_checked_out");
            return Ok(());
        }
        Ok(person.drop_ref(&branch, &tip).await?)
    }

    /// Whether the folder of a work is there, and is the one Shadows made.
    pub(crate) fn has_folder(work: &Workspace) -> bool {
        Git::is_worktree(Path::new(&work.top), &work.repository)
    }
}
