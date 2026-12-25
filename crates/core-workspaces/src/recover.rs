//! One job: finishing or taking back every step that was left half done.
//!
//! Each step writes its row before it changes anything, so the rows name all there is to look
//! at, and what the disk and Git hold now says which way each one goes.
use crate::Workspaces;
use crate::error::WorkspacesError;
use crate::model::{Recovered, Workspace, WorkspaceState};
use crate::store::MoveState;

impl Workspaces {
    /// Called once at a start, before anything else here: a result prepared before it has
    /// nobody waiting for it and is let go. One that cannot be settled now, such as on a drive
    /// that is not there, is named and tried again at the next command or start.
    pub async fn recover(&self) -> Result<Recovered, WorkspacesError> {
        let this = self.clone();
        Self::whole(async move {
            let store = &this.inner.store;
            let mut found = Recovered::default();
            for moving in store.applying(None).await? {
                let _lock = this.lock(&moving.repository).await;
                let moving = store.get_move(&moving.id).await?;
                if moving.state != MoveState::Applying {
                    continue;
                }
                let works = moving.works();
                match this.conclude(&moving, None).await {
                    Ok(None) => found.finished.extend(works),
                    Ok(Some(_)) => found.taken_back.extend(works),
                    Err(error) => {
                        let error = error.to_string();
                        let named = works.into_iter().map(|work| (work, error.clone()));
                        found.failed.extend(named);
                    }
                }
            }
            for work in store.half_done(None).await? {
                let _lock = this.lock(&work.repository).await;
                let id = work.id.clone();
                match this.settle_work(&work).await {
                    Ok(true) => found.finished.push(id),
                    Ok(false) => found.taken_back.push(id),
                    Err(error) => found.failed.push((id, error.to_string())),
                }
            }
            for moving in store.left_prepared().await? {
                let _lock = this.lock(&moving.repository).await;
                if let Err(error) = this.let_go(&moving).await {
                    tracing::warn!(prepared = %moving.id, %error, "workspaces.prepared_left");
                }
            }
            Ok(found)
        })
        .await
    }

    /// Settles what an earlier step left in `repository`, whose lock the caller has. Refused
    /// while a move of the person's branch cannot be put back.
    pub(crate) async fn settle(&self, repository: &str) -> Result<(), WorkspacesError> {
        let store = &self.inner.store;
        for work in store.half_done(Some(repository)).await? {
            if let Err(error) = self.settle_work(&work).await {
                tracing::warn!(workspace = %work.id, %error, "workspaces.half_done");
            }
        }
        for moving in store.applying(Some(repository)).await? {
            self.conclude(&moving, None).await?;
        }
        Ok(())
    }

    /// `settle` before a step that a stuck move does not stand in the way of.
    pub(crate) async fn settle_or_warn(&self, repository: &str) {
        if let Err(error) = self.settle(repository).await {
            tracing::warn!(%error, "workspaces.half_done");
        }
    }

    /// Finishes a deletion, or takes back an opening nobody was told of. True when finished.
    async fn settle_work(&self, work: &Workspace) -> Result<bool, WorkspacesError> {
        if work.state == WorkspaceState::Opening {
            self.take_back_opening(work).await?;
            return Ok(false);
        }
        if let Some(command) = self.inner.store.deleting(&work.id).await? {
            self.finish_delete(work, &command.context()).await?;
        }
        Ok(true)
    }
}
