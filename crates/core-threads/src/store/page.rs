//! Keyset scans over one read snapshot. The index on (thread_id, ordinal)
//! supports either direction without counting skipped rows. Every read goes
//! through the `thread_entry_projected` view, which holds the one projection.
use super::{ThreadsStore, entry::EntryRow};
use crate::{EntryPage, EntryWindow, ThreadEntry, ThreadEntryId, ThreadId};
use core_db::StorageError;

impl ThreadsStore {
    pub(in super::super) async fn projected(
        &self,
        thread: &ThreadId,
        entry: &ThreadEntryId,
    ) -> Result<ThreadEntry, StorageError> {
        let row: EntryRow = sqlx::query_as(
            "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                    created_at, operation_id, card_json, attachments_json
               FROM thread_entry_projected WHERE thread_id = ? AND id = ?",
        )
        .bind(thread.as_str())
        .bind(entry.as_str())
        .fetch_optional(self.storage.reader())
        .await?
        .ok_or(StorageError::NotFound("thread_entry"))?;
        Self::into_entry(row)
    }
    pub(in super::super) async fn page(
        &self,
        thread: &ThreadId,
        window: EntryWindow,
        limit: i64,
    ) -> Result<EntryPage, StorageError> {
        let mut tx = self.storage.reader().begin().await?;
        let id = thread.as_str();
        // A removed thread keeps its row, so its retained history stays readable.
        let head_ordinal: Option<i64> = sqlx::query_scalar(
            "SELECT (SELECT ordinal FROM thread_entry WHERE thread_id = ?
                       ORDER BY ordinal DESC LIMIT 1)
               FROM planning_thread WHERE id = ?",
        )
        .bind(id)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StorageError::NotFound("planning_thread"))?;
        let rows: Vec<EntryRow> = if let Some(target) = window.around {
            // Scan right first, including the target. The left side fills any unused space.
            let mut right: Vec<EntryRow> = sqlx::query_as(
                "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                        created_at, operation_id, card_json, attachments_json
                   FROM thread_entry_projected WHERE thread_id = ? AND ordinal >= ?
                  ORDER BY ordinal LIMIT ?",
            )
            .bind(id)
            .bind(target)
            .bind(limit)
            .fetch_all(&mut *tx)
            .await?;
            if right.first().map(|r| r.2) != Some(target) {
                return Err(StorageError::NotFound("thread_entry"));
            }
            let mut left: Vec<EntryRow> = sqlx::query_as(
                "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                        created_at, operation_id, card_json, attachments_json
                   FROM thread_entry_projected WHERE thread_id = ? AND ordinal < ?
                  ORDER BY ordinal DESC LIMIT ?",
            )
            .bind(id)
            .bind(target)
            .bind((limit / 2).max(limit - right.len() as i64))
            .fetch_all(&mut *tx)
            .await?;
            left.reverse();
            right.truncate(limit as usize - left.len());
            left.append(&mut right);
            left
        } else if let Some(after) = window.after {
            sqlx::query_as(
                "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                        created_at, operation_id, card_json, attachments_json
                   FROM thread_entry_projected WHERE thread_id = ? AND ordinal > ?
                  ORDER BY ordinal LIMIT ?",
            )
            .bind(id)
            .bind(after)
            .bind(limit)
            .fetch_all(&mut *tx)
            .await?
        } else {
            let mut rows = if let Some(before) = window.before {
                sqlx::query_as(
                    "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body,
                            refs_json, created_at, operation_id, card_json, attachments_json
                       FROM thread_entry_projected WHERE thread_id = ? AND ordinal < ?
                      ORDER BY ordinal DESC LIMIT ?",
                )
                .bind(id)
                .bind(before)
                .bind(limit)
                .fetch_all(&mut *tx)
                .await?
            } else {
                sqlx::query_as(
                    "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body,
                            refs_json, created_at, operation_id, card_json, attachments_json
                       FROM thread_entry_projected WHERE thread_id = ?
                      ORDER BY ordinal DESC LIMIT ?",
                )
                .bind(id)
                .bind(limit)
                .fetch_all(&mut *tx)
                .await?
            };
            rows.reverse();
            rows
        };
        let has_older = if let Some(row) = rows.first() {
            sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM thread_entry WHERE thread_id=? AND ordinal < ?)",
            )
            .bind(id)
            .bind(row.2)
            .fetch_one(&mut *tx)
            .await?
        } else {
            window.after.is_some() && head_ordinal.is_some()
        };
        let has_newer = rows
            .last()
            .map_or(window.before.is_some() && head_ordinal.is_some(), |r| {
                Some(r.2) < head_ordinal
            });
        tx.commit().await?;
        let items = rows
            .into_iter()
            .map(Self::into_entry)
            .collect::<Result<_, _>>()?;
        Ok(EntryPage {
            items,
            has_older,
            has_newer,
            head_ordinal,
        })
    }
}
