//! The conversation that carries a plan version on.
use core_db::Storage;
use core_plans::WorkflowId;
use core_threads::ThreadId;

use super::RunsStore;
use crate::RunsError;

impl RunsStore {
    /// `thread` carries `workflow` on from now.
    pub async fn conduct(&self, workflow: &WorkflowId, thread: &ThreadId) -> Result<(), RunsError> {
        let (workflow, thread) = (workflow.clone(), thread.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO run_conductor (workflow_id, thread_id, at) VALUES (?,?,?)
                         ON CONFLICT (workflow_id) DO UPDATE
                           SET thread_id=excluded.thread_id, at=excluded.at
                         WHERE thread_id<>excluded.thread_id",
                    )
                    .bind(workflow.as_str())
                    .bind(thread.as_str())
                    .bind(Storage::now())
                    .execute(&mut *conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// The conversation that carries `workflow` on, while it is not removed.
    pub async fn conductor(&self, workflow: &WorkflowId) -> Result<Option<ThreadId>, RunsError> {
        let thread: Option<String> = sqlx::query_scalar(
            "SELECT c.thread_id FROM run_conductor c JOIN planning_thread t ON t.id=c.thread_id
             WHERE c.workflow_id=? AND t.removed_at IS NULL",
        )
        .bind(workflow.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        Ok(thread.map(ThreadId::from_recorded))
    }
}
