//! One job: taking an applied result back out of the person's branch, with one new commit.
use core_db::CommandContext;

use crate::error::WorkspacesError;
use crate::git::Merged;
use crate::model::{Held, PreparedId, UndoOutcome, Workspace, WorkspaceId, WorkspaceState};
use crate::store::{Move, MoveKind, MoveState, MoveStep};
use crate::{Workspaces, short};

impl Workspaces {
    /// Adds a commit that takes the work's result back, and leaves everything after it. The
    /// same things hold it back as an apply, and what came later may conflict with it.
    pub async fn undo(
        &self,
        command: String,
        id: &WorkspaceId,
    ) -> Result<UndoOutcome, WorkspacesError> {
        let params = serde_json::json!({ "workspace": id });
        let ctx = CommandContext::user(command, "workspace.undo", params);
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let store = &this.inner.store;
            let work = store.get(&id).await?;
            let _lock = this.lock(&work.repository).await;
            this.settle(&work.repository).await?;
            if let Some(done) = store.replay(&ctx, &work.project_id).await? {
                let done = store.get_move(&PreparedId::from_recorded(done)).await?;
                return Ok(undone(&done));
            }
            let work = store.get(&id).await?;
            // Its folder may be deleted by now: the commit is in the branch all the same.
            let is_applied = |work: &Workspace| match work.state {
                WorkspaceState::Applied => true,
                WorkspaceState::Deleted => work.applied_commit.is_some(),
                _ => false,
            };
            if !is_applied(&work) {
                let (found, wanted) = (work.state, "undone");
                return Err(WorkspacesError::WrongState { found, wanted });
            }
            let applied = work.applied_commit.clone();
            let applied = applied.ok_or(WorkspacesError::NotOurMerge)?;
            let works = this.above(&id).await?.into_iter();
            let works: Vec<WorkspaceId> = works.filter(is_applied).map(|other| other.id).collect();
            if !works.is_empty() {
                return Err(WorkspacesError::StoodOn { works });
            }
            let git = this.git(&work.project_top);
            let branch = git.branch().await?.ok_or(WorkspacesError::NoBranch)?;
            let head = git.commit("HEAD").await?.ok_or(WorkspacesError::NoCommit)?;
            if !git.reaches(&head, &applied).await? {
                return Err(WorkspacesError::NotInBranch);
            }
            // The branch as it was before the result came, seen from the result: the way back.
            let before = git.commit(&format!("{applied}^1")).await?;
            let before = before.ok_or(WorkspacesError::NotOurMerge)?;
            let tree = match git.combine(&head, &before, Some(&applied)).await? {
                Merged::Clean(tree) => tree,
                Merged::Conflict(files) => {
                    let reason = Held::Conflict { files };
                    return Ok(UndoOutcome::Held { reason });
                }
            };
            let commit = if tree == git.tree(&head).await? {
                head.clone()
            } else {
                let result = work.result.as_deref().unwrap_or(&applied);
                let subject = git.subject(result).await?;
                let message = format!("Undo work {}: {subject}", short(id.as_str()));
                git.record(&tree, &[&head], &message, None).await?
            };
            let moving = Move {
                id: PreparedId::generate(),
                project_id: work.project_id.clone(),
                kind: MoveKind::Undo,
                repository: work.repository.clone(),
                project_top: work.project_top.clone(),
                branch,
                head,
                commit,
                tree,
                steps: vec![MoveStep {
                    work: id,
                    result: work.result.clone().unwrap_or_default(),
                    commit: Some(applied),
                    over: None,
                }],
                new_folders: Vec::new(),
                folder: None,
                command: None,
                state: MoveState::Prepared,
            };
            this.keep_prepared(&git, &moving).await?;
            match this.move_branch(&moving, &ctx).await? {
                None => Ok(undone(&moving)),
                Some(reason) => {
                    // The next try is made anew, on the branch as it is then.
                    this.let_go(&store.get_move(&moving.id).await?).await?;
                    Ok(UndoOutcome::Held { reason })
                }
            }
        })
        .await
    }
}

fn undone(moving: &Move) -> UndoOutcome {
    let commit = (moving.commit != moving.head).then(|| moving.commit.clone());
    UndoOutcome::Undone { commit }
}
