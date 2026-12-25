//! One job: the words of an answer that no entry holds yet, kept against a sudden stop.

use crate::model::OperationId;
use core_db::{Actor, Storage, StorageError, Tx};
use core_threads::{NewThreadEntry, ThreadEntry, ThreadEntryKind, ThreadId, Threads};

impl super::TurnsStore {
    /// Writes over what was kept of `turn` before: an agent says one thing at a time.
    pub(crate) async fn keep_words(
        &self,
        turn: &OperationId,
        thread: &ThreadId,
        agent: Actor,
        words: String,
    ) -> Result<(), StorageError> {
        let (turn, thread, ts) = (turn.clone(), thread.clone(), Storage::now());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO unfinished_words
                            (operation_id, thread_id, author_id, body, kept_at)
                         VALUES (?,?,?,?,?)
                         ON CONFLICT (operation_id)
                            DO UPDATE SET body = excluded.body, kept_at = excluded.kept_at",
                    )
                    .bind(turn.as_str())
                    .bind(thread.as_str())
                    .bind(agent.id)
                    .bind(words)
                    .bind(ts)
                    .execute(&mut *conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// For the transaction that writes them as an entry.
    pub(crate) async fn forget_words_in(
        conn: &mut Tx,
        turn: &OperationId,
    ) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM unfinished_words WHERE operation_id = ?")
            .bind(turn.as_str())
            .execute(&mut *conn)
            .await?;
        Ok(())
    }

    /// Every answer that a program which stopped suddenly left unfinished becomes its agent's
    /// entry, marked as cut. For a start, before any turn of its own begins.
    pub(crate) async fn recover_words_in(conn: &mut Tx, ts: &str) -> Result<(), StorageError> {
        let left: Vec<(String, String, String, String, String)> = sqlx::query_as(
            "SELECT operation_id, thread_id, author_id, body, kept_at FROM unfinished_words
              ORDER BY kept_at, operation_id",
        )
        .fetch_all(&mut *conn)
        .await?;
        for (turn, thread, agent, body, kept_at) in left {
            let author = Actor {
                kind: "Agent".into(),
                id: agent,
            };
            Threads::append_entry_in(
                conn,
                &ThreadId::from_recorded(thread),
                NewThreadEntry {
                    kind: ThreadEntryKind::AgentMessage,
                    author,
                    body: &body,
                    refs: &[],
                    card: Some(&ThreadEntry::cut_card(&kept_at)),
                    operation_id: Some(&turn),
                },
                ts,
            )
            .await?;
            Self::forget_words_in(conn, &OperationId::from_recorded(turn)).await?;
        }
        Ok(())
    }
}
