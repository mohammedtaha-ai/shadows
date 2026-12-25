//! One job: the person's taking of a work into their own hands. Its folder and state stay as
//! they are; the caller stops its agent first.
use core_db::CommandContext;

use crate::Workspaces;
use crate::error::WorkspacesError;
use crate::model::{Workspace, WorkspaceId};

impl Workspaces {
    fn taking(command: String, id: &WorkspaceId) -> CommandContext {
        let params = serde_json::json!({ "workspace": id });
        CommandContext::user(command, "workspace.take_over", params)
    }

    /// Whether this very command took the work over before: then a newer agent in it stays.
    pub async fn taken_over(
        &self,
        command: String,
        id: &WorkspaceId,
    ) -> Result<bool, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        let ctx = Self::taking(command, id);
        let done = self.inner.store.replay(&ctx, &work.project_id).await?;
        Ok(done.is_some())
    }

    /// Writes that the person took over a work that still goes on.
    pub async fn take_over(
        &self,
        command: String,
        id: &WorkspaceId,
    ) -> Result<Workspace, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        let ctx = Self::taking(command, id);
        self.inner.store.take_over(&ctx, &work).await?;
        self.inner.store.get(id).await
    }
}
