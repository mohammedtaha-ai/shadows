//! One job: finishing or taking back every step that was left half done.
//!
//! Each step writes its row before it changes anything, so the rows name all there is to look
//! at, and what the disk and Git hold now says which way each one goes.
use crate::Workspaces;
use crate::error::WorkspacesError;
use crate::model::{Held, Recovered, Workspace, WorkspaceId, WorkspaceState};
use crate::prepare::kept_name;
use crate::store::MoveState;

/// What a work whose checks a stop cut short says until somebody accepts it again.
const CHECKS_STOPPED: &str = "Shadows stopped while its checks ran, so nothing was applied";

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
                        for work in works {
                            found.failed.push(this.left(work, &error).await);
                        }
                    }
                }
            }
            for work in store.half_done(None).await? {
                let _lock = this.lock(&work.repository).await;
                let id = work.id.clone();
                match this.settle_work(&work).await {
                    Ok(true) => found.finished.push(id),
                    Ok(false) => found.taken_back.push(id),
                    Err(error) => found.failed.push(this.left(id, &error).await),
                }
            }
            for work in store.checking().await? {
                let message = CHECKS_STOPPED.to_string();
                this.hold(&work.id, Held::Failed { message }).await?;
            }
            for moving in store.left_prepared().await? {
                let _lock = this.lock(&moving.repository).await;
                // Older builds gave every prepared result a name in the person's Git.
                let name = kept_name(moving.id.as_str());
                Self::unnamed(&this.git(&moving.project_id, &moving.project_top), &name).await;
                if let Err(error) = this.let_go(&moving).await {
                    tracing::warn!(prepared = %moving.id, %error, "workspaces.prepared_left");
                }
            }
            Ok(found)
        })
        .await
    }

    /// Writes on a work's own row why its step is still half done, where the person looks.
    async fn left(&self, work: WorkspaceId, error: &WorkspacesError) -> (WorkspaceId, String) {
        let message = error.to_string();
        let reason = Held::Failed {
            message: message.clone(),
        };
        if let Err(error) = self.inner.store.say(&work, &reason).await {
            tracing::warn!(workspace = %work, %error, "workspaces.reason_not_kept");
        }
        (work, message)
    }

    /// Settles what an earlier step left in `repository`, whose lock the caller has. Refused
    /// while a move of the person's branch cannot be put back.
    pub(crate) async fn settle(&self, repository: &str) -> Result<(), WorkspacesError> {
        let store = &self.inner.store;
        for work in store.half_done(Some(repository)).await? {
            // Nothing is left behind there: a run has it, and brings it back.
            if self.is_lent(&work.id) {
                continue;
            }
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

    /// Finishes a deletion, settles the person's branch on its way into a work, brings back the
    /// files a stopped run left out, or takes back an opening nobody was told of. True when
    /// finished.
    async fn settle_work(&self, work: &Workspace) -> Result<bool, WorkspacesError> {
        if work.state == WorkspaceState::Opening {
            self.take_back_opening(work).await?;
            return Ok(false);
        }
        // Every other step begins with a whole folder, so this one is never beside another.
        if self.brought_back(work).await? {
            return Ok(false);
        }
        if let Some(bringing) = self.inner.store.bringing_in(&work.id).await? {
            return self.conclude_bring_in(work, &bringing).await;
        }
        if let Some(command) = self.inner.store.deleting(&work.id).await? {
            self.finish_delete(work, &command.context()).await?;
        }
        Ok(true)
    }
}
