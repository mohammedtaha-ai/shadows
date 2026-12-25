//! What startup does with attempts an earlier daemon left behind.
use super::RunsStore;
use crate::{AttemptId, RunsError};
use core_db::{Actor, Storage};
use core_operations::OperationId;
use core_threads::ThreadId;

impl RunsStore {
    /// Notices whose durable enqueue has not yet succeeded.
    pub async fn due_notices(&self) -> Result<Vec<crate::AttemptId>, RunsError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM run_attempts WHERE notice_due=1 AND notice_sent_at IS NULL
             ORDER BY ended_at, id",
        )
        .fetch_all(self.storage.reader())
        .await?;
        Ok(ids
            .into_iter()
            .map(crate::AttemptId::from_recorded)
            .collect())
    }

    /// The committed attempt with a folder of its own whose agent turn `operation` was: its own
    /// turn, or its answer to a question.
    pub async fn committed_apart(
        &self,
        operation: &OperationId,
    ) -> Result<Option<AttemptId>, RunsError> {
        let id: Option<String> = sqlx::query_scalar(
            "SELECT id FROM run_attempts
             WHERE workspace_id IS NOT NULL AND state = 'committed' AND (operation_id = ?1
               OR id IN (SELECT attempt_id FROM run_agent_messages WHERE operation_id = ?1))
             ORDER BY id LIMIT 1",
        )
        .bind(operation.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        Ok(id.map(AttemptId::from_recorded))
    }

    /// The accepted attempts of done tasks that worked in a folder of their own and hold their
    /// scope no more: what a daemon that stopped may not have sent on yet.
    pub async fn accepted_apart_done(&self) -> Result<Vec<AttemptId>, RunsError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT a.id FROM run_attempts a JOIN run_task_marks m
               ON m.workflow_id = a.workflow_id AND m.version = a.version AND m.task = a.task
             WHERE m.done = 1 AND a.workspace_id IS NOT NULL AND a.state = 'committed'
               AND a.released_at IS NOT NULL
               AND a.number = (SELECT MAX(b.number) FROM run_attempts b
                               WHERE b.workflow_id = a.workflow_id AND b.version = a.version
                                 AND b.task = a.task AND b.state = 'committed')
             ORDER BY a.started_at, a.id",
        )
        .fetch_all(self.storage.reader())
        .await?;
        Ok(ids.into_iter().map(AttemptId::from_recorded).collect())
    }

    /// Every `Running` attempt's grant is revoked and the attempt becomes
    /// `Interrupted`: an accepted report is the only way to `Committed`, and
    /// none came. Capture only the scopes present in this write. A new Start after
    /// startup must never be treated as an interrupted attempt.
    pub async fn settle_running(&self) -> Result<(u32, Vec<AttemptId>), RunsError> {
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let running: Vec<(String, String)> = sqlx::query_as(
                        "SELECT id, thread_id FROM run_attempts
                         WHERE state = 'running' ORDER BY started_at, id",
                    )
                    .fetch_all(&mut *conn)
                    .await?;
                    for (_, thread) in &running {
                        core_grants::Grants::revoke_thread_grants_in(
                            conn,
                            &ThreadId::from_recorded(thread.clone()),
                            Actor::system(),
                            &ts,
                        )
                        .await?;
                    }
                    sqlx::query(
                        "UPDATE run_attempts SET state = 'interrupted', ended_at = ?,
                         notice_due = CASE WHEN conflict_json IS NULL THEN 1 ELSE 0 END
                         WHERE state = 'running'",
                    )
                    .bind(&ts)
                    .execute(&mut *conn)
                    .await?;
                    for (id, _) in &running {
                        let id = crate::AttemptId::from_recorded(id.clone());
                        super::attempt_progress_in(conn, &id, Actor::system(), &ts).await?;
                    }
                    sqlx::query(
                        "UPDATE run_attempts SET released_at = ?
                         WHERE released_at IS NULL AND state <> 'committed'
                           AND commit_sha IS NOT NULL",
                    )
                    .bind(&ts)
                    .execute(&mut *conn)
                    .await?;
                    // Also a return the person asked for, cut short: its attempt ended before.
                    let pending: Vec<String> = sqlx::query_scalar(
                        "SELECT id FROM run_attempts WHERE (released_at IS NULL
                         AND state <> 'committed' AND commit_sha IS NULL)
                         OR id IN (SELECT attempt_id FROM run_attempt_saved
                                   WHERE restoring_by = attempt_id)
                         ORDER BY started_at, id",
                    )
                    .fetch_all(&mut *conn)
                    .await?;
                    Ok((
                        u32::try_from(running.len()).unwrap_or(u32::MAX),
                        pending.into_iter().map(AttemptId::from_recorded).collect(),
                    ))
                })
            })
            .await
    }
}
