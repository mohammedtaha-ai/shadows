//! Thread removal commits before live cancellation, so a new turn cannot race it.
use super::{OwnWork, StopOutcome, Turns};
use crate::TurnsError;
use core_db::CommandContext;
use core_threads::{PlanningThread, ThreadId};
impl Turns {
    /// Remove first, then stop the turn, then close its adapter.
    pub async fn remove_thread(
        &self,
        command_id: String,
        thread: &ThreadId,
    ) -> Result<PlanningThread, TurnsError> {
        let c = CommandContext::user(
            command_id,
            "thread.remove",
            serde_json::json!({ "thread_id": thread }),
        );
        let removed = self.store.remove_thread(&c, thread).await?;
        match self.stop_running(thread).await {
            Ok(StopOutcome::TerminationFailed) => {
                tracing::error!(thread_id = %thread, "thread.remove_stop_failed");
            }
            Err(error) => {
                tracing::error!(%error, thread_id = %thread, "thread.remove_stop_failed");
            }
            Ok(_) => {}
        }
        if let Err(error) = self.sessions.close_session(thread).await {
            tracing::error!(%error, thread_id = %thread, "thread.remove_close_failed");
        }
        // A change of its own that waits still waits for the person; a permission does not.
        if let Err(error) = self.workspaces.work_ended(&OwnWork::owner_of(thread)).await {
            tracing::error!(%error, thread_id = %thread, "thread.remove_permission_left");
        }
        Ok(removed)
    }
}
