//! One job: the person's no to a result. It deletes nothing.
use core_db::CommandContext;

use crate::Workspaces;
use crate::error::WorkspacesError;
use crate::model::{Workspace, WorkspaceId};

impl Workspaces {
    /// Rejects a work. Works still going on that stand on it could never be applied without
    /// it: they are named, or rejected with it when `include_dependents`. Answers every work
    /// that is rejected now by this.
    pub async fn reject(
        &self,
        command: String,
        id: &WorkspaceId,
        include_dependents: bool,
    ) -> Result<Vec<WorkspaceId>, WorkspacesError> {
        let params = serde_json::json!({ "workspace": id, "dependents": include_dependents });
        let ctx = CommandContext::user(command, "workspace.reject", params);
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let store = &this.inner.store;
            let work = store.get(&id).await?;
            let _lock = this.lock(&work.repository).await;
            this.settle_or_warn(&work.repository).await;
            if let Some(done) = store.replay(&ctx, &work.project_id).await? {
                return Ok(serde_json::from_str(&done)?);
            }
            let works = this.live_above(&id).await?.into_iter();
            let mut works: Vec<WorkspaceId> = works.map(|other| other.id).collect();
            if !works.is_empty() && !include_dependents {
                return Err(WorkspacesError::StoodOn { works });
            }
            works.insert(0, id);
            store.reject(&ctx, &work.project_id, works.clone()).await?;
            Ok(works)
        })
        .await
    }

    /// The works still going on that stand on `id`: a rejection of it names them.
    pub async fn live_above(&self, id: &WorkspaceId) -> Result<Vec<Workspace>, WorkspacesError> {
        let mut works = self.above(id).await?;
        works.retain(|work| work.state.live());
        Ok(works)
    }

    /// Every work that stands on `id`, directly or through another, the oldest first.
    pub(crate) async fn above(&self, id: &WorkspaceId) -> Result<Vec<Workspace>, WorkspacesError> {
        let mut found: Vec<Workspace> = Vec::new();
        let mut next = vec![id.clone()];
        while let Some(id) = next.pop() {
            for work in self.inner.store.standing_on(&id).await? {
                if !found.iter().any(|known| known.id == work.id) {
                    next.push(work.id.clone());
                    found.push(work);
                }
            }
        }
        found.sort_by_key(|work| work.number);
        Ok(found)
    }
}
