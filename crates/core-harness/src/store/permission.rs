//! Replayable records of the person's answers to permission requests, and of taking one back.
use super::HarnessStore;
use crate::{HarnessError, PermissionAnswer};
use core_db::{CommandContext, Storage};
use core_threads::ThreadId;

impl HarnessStore {
    pub(crate) async fn permission_replay(
        &self,
        command: &CommandContext,
        thread: &ThreadId,
    ) -> Result<Option<PermissionAnswer>, HarnessError> {
        let mut conn = self.storage.reader().acquire().await?;
        CommandContext::classify(&mut conn, command, "Thread", thread.as_str())
            .await?
            .map(|json| serde_json::from_str(&json).map_err(Into::into))
            .transpose()
    }

    pub(crate) async fn record_permission_answer(
        &self,
        command: CommandContext,
        answer: PermissionAnswer,
    ) -> Result<(PermissionAnswer, bool), HarnessError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if let Some(json) = CommandContext::classify(
                        conn,
                        &command,
                        "Thread",
                        answer.thread_id.as_str(),
                    )
                    .await?
                    {
                        return Ok((serde_json::from_str(&json)?, false));
                    }
                    CommandContext::record_command(
                        conn,
                        &command,
                        "Thread",
                        answer.thread_id.as_str(),
                        "PermissionAnswer",
                        &serde_json::to_string(&answer)?,
                        &Storage::now(),
                    )
                    .await?;
                    Ok((answer, true))
                })
            })
            .await
    }

    /// Whether this very command already took the permission back.
    pub(crate) async fn permission_withdrawn(
        &self,
        command: &CommandContext,
    ) -> Result<bool, HarnessError> {
        let mut conn = self.storage.reader().acquire().await?;
        let done = CommandContext::classify(&mut conn, command, "Global", "").await?;
        Ok(done.is_some())
    }

    pub(crate) async fn record_withdrawal(
        &self,
        command: CommandContext,
        id: &str,
    ) -> Result<(), HarnessError> {
        let id = id.to_owned();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    // Two of the same at once took the same one back.
                    if CommandContext::classify(conn, &command, "Global", "")
                        .await?
                        .is_none()
                    {
                        CommandContext::record_command(
                            conn,
                            &command,
                            "Global",
                            "",
                            "Permission",
                            &id,
                            &Storage::now(),
                        )
                        .await?;
                    }
                    Ok(())
                })
            })
            .await
    }
}
