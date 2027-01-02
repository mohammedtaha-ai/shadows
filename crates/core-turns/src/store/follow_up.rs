//! One job: recording a turn the agent began by itself, with no message.
//!
//! Its command is named after the one that began the turn before it, so whoever follows that
//! name (an attempt and its usage) finds this turn too.
use core_db::{Actor, CommandContext, Storage, StorageError};
use core_harness::Harness;
use core_operations::Operations;
use core_runtime::RuntimeInstanceId;
use core_threads::{NewThreadEntry, ThreadEntryKind, ThreadId, Threads};
use sqlx::SqliteConnection;

use crate::TurnsError;
use crate::model::OperationId;

const SCOPE: &str = "Thread";
/// Between the name of the turn that led to it and its own id.
const ON: &str = "-on-";

impl super::TurnsStore {
    /// The `Pending` turn, its line in the conversation and its invocation, which repeats that of
    /// the turn before it. `ThreadBusy` while that one still records its ending.
    pub(crate) async fn start_follow_up(
        &self,
        thread: &ThreadId,
        runtime: &RuntimeInstanceId,
        why: &str,
    ) -> Result<OperationId, TurnsError> {
        let (thread, runtime) = (thread.clone(), runtime.clone());
        let (why, ts) = (why.to_owned(), Storage::now());
        let (op, transition) = self
            .storage
            .write_txn_as::<_, _, TurnsError>(move |conn| {
                Box::pin(async move {
                    Threads::require_live_in(conn, &thread).await?;
                    if Operations::has_open_in(conn, &thread).await? {
                        return Err(TurnsError::ThreadBusy);
                    }
                    let turns = Operations::list_operations_for_thread_in(conn, &thread).await?;
                    let before = (turns.into_iter().next())
                        .ok_or(StorageError::NotFound("the turn before this one"))?;
                    let op = OperationId::generate();
                    let transition =
                        Operations::insert_pending_in(conn, &op, &thread, &runtime, &ts).await?;
                    let entry = Threads::append_entry_in(
                        conn,
                        &thread,
                        NewThreadEntry {
                            kind: ThreadEntryKind::WentOn,
                            author: Actor::system(),
                            body: &why,
                            refs: &[],
                            card: None,
                            operation_id: Some(op.as_str()),
                        },
                        &ts,
                    )
                    .await?;
                    Harness::repeat_invocation_in(conn, before.id.as_str(), op.as_str(), &ts)
                        .await?;
                    let name = Self::follow_ups_of_in(conn, &thread, &before.id).await?;
                    let id = format!("{name}{op}");
                    let command =
                        CommandContext::user(id, "turn.went_on", serde_json::json!({ "why": why }));
                    let outcome = serde_json::json!({
                        "operation_id": op.as_str(), "entry_id": entry.id.as_str(),
                    })
                    .to_string();
                    CommandContext::record_command(
                        conn,
                        &command,
                        SCOPE,
                        thread.as_str(),
                        "Operation",
                        &outcome,
                        &ts,
                    )
                    .await?;
                    Ok((op, transition))
                })
            })
            .await?;
        transition.log();
        Ok(op)
    }

    /// What the command of every turn that follows `turn` by itself begins with.
    async fn follow_ups_of_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        turn: &OperationId,
    ) -> Result<String, StorageError> {
        let name: Option<String> = sqlx::query_scalar(
            "SELECT command_id FROM command_record
              WHERE command_scope_kind=? AND command_scope_key=?
                AND command_kind IN ('turn.start','turn.went_on')
                AND json_extract(outcome_ref,'$.operation_id')=?
              ORDER BY command_id LIMIT 1",
        )
        .bind(SCOPE)
        .bind(thread.as_str())
        .bind(turn.as_str())
        .fetch_optional(conn)
        .await?;
        let name = name.unwrap_or_else(|| turn.to_string());
        let first = name.split(ON).next().unwrap_or(&name);
        Ok(format!("{first}{ON}"))
    }

    /// The newest turn the agent began by itself after `turn`, as its continuation.
    pub(crate) async fn went_on_after(
        &self,
        thread: &ThreadId,
        turn: &OperationId,
    ) -> Result<Option<OperationId>, StorageError> {
        let mut conn = self.storage.reader().begin().await?;
        let name = Self::follow_ups_of_in(&mut conn, thread, turn).await?;
        let newest = Operations::list_operations_for_thread_in(&mut conn, thread).await?;
        for later in newest.into_iter().take_while(|later| &later.id != turn) {
            let own: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM command_record
                  WHERE command_scope_kind=? AND command_scope_key=?
                    AND command_kind='turn.went_on' AND command_id=?)",
            )
            .bind(SCOPE)
            .bind(thread.as_str())
            .bind(format!("{name}{}", later.id))
            .fetch_one(&mut *conn)
            .await?;
            if own {
                return Ok(Some(later.id));
            }
        }
        Ok(None)
    }
}
