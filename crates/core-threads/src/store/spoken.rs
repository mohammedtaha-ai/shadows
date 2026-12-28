//! One job: the words of a live call as entries of its conversation: keeping them, and telling
//! an agent those it has not heard.
use core_db::{Actor, CommandContext, Storage, StorageError, Tx};

use crate::model::{
    CallSpeaker, NewThreadEntry, ThreadEntry, ThreadEntryKind, ThreadId, ThreadKind,
};
use crate::{Threads, ThreadsError};

/// The most of one utterance that is kept.
const LONGEST: usize = 8_000;

impl Threads {
    /// Keeps what was said aloud on a live call in `thread`: "thread.spoken", params
    /// { "thread", "by", "text" }. It starts no turn.
    pub async fn keep_spoken(
        &self,
        command_id: String,
        thread: &ThreadId,
        by: CallSpeaker,
        text: &str,
    ) -> Result<(), ThreadsError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(ThreadsError::InvalidCommand("Nothing was said.".into()));
        }
        let text: String = text.chars().take(LONGEST).collect();
        let ctx = CommandContext::user(
            command_id,
            "thread.spoken",
            serde_json::json!({ "thread": thread, "by": by, "text": text }),
        );
        let thread = thread.clone();
        self.store
            .storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let scope = thread.as_str();
                    if CommandContext::classify(conn, &ctx, "Thread", scope)
                        .await?
                        .is_some()
                    {
                        return Ok(());
                    }
                    Self::require_live_in(conn, &thread).await?;
                    if Self::get_in(conn, &thread).await?.kind != ThreadKind::Planning {
                        return Err(ThreadsError::InvalidCommand(
                            "This conversation takes no calls.".into(),
                        ));
                    }
                    let ts = Storage::now();
                    let person = Actor::user(&ctx.principal_id);
                    let author = match by {
                        CallSpeaker::Person => person.clone(),
                        CallSpeaker::Voice => Actor {
                            kind: "Voice".into(),
                            id: "live-call".into(),
                        },
                    };
                    let entry = NewThreadEntry {
                        kind: ThreadEntryKind::Spoken,
                        author,
                        body: &text,
                        refs: &[],
                        card: None,
                        operation_id: None,
                    };
                    let entry = Self::append_entry_in(conn, &thread, entry, &ts).await?;
                    if by == CallSpeaker::Person {
                        Self::title_from_first_message_in(
                            conn, &thread, &entry.id, &text, person, &ts,
                        )
                        .await?;
                    }
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Thread",
                        scope,
                        "ThreadEntry",
                        entry.id.as_str(),
                        &ts,
                    )
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// The newest `limit` words said aloud after the entry at `after` and before the one at
    /// `before`, oldest first.
    pub async fn spoken_between_in(
        conn: &mut Tx,
        thread: &ThreadId,
        after: i64,
        before: i64,
        limit: u32,
    ) -> Result<Vec<ThreadEntry>, StorageError> {
        let rows: Vec<super::entry::EntryRow> = sqlx::query_as(
            "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                    created_at, operation_id, card_json, attachments_json
             FROM thread_entry WHERE thread_id=? AND kind='Spoken' AND ordinal>? AND ordinal<?
             ORDER BY ordinal DESC LIMIT ?",
        )
        .bind(thread.as_str())
        .bind(after)
        .bind(before)
        .bind(limit)
        .fetch_all(conn)
        .await?;
        rows.into_iter()
            .rev()
            .map(super::ThreadsStore::into_entry)
            .collect()
    }
}
