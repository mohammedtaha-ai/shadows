//! One job: what the journal holds of a project or of a conversation's turns, read back later.
use super::{EventRow, EventsStore, StoredEvent};
use crate::EventCursor;
use core_db::StorageError;
use core_projects::ProjectId;
use core_threads::ThreadId;
use std::collections::HashMap;

impl EventsStore {
    /// When each named project last had an event of one of `kinds`. Read from each project's
    /// newest event back, so it costs what stands after the answer.
    pub async fn last_of(
        &self,
        projects: &[&ProjectId],
        kinds: &[&str],
    ) -> Result<HashMap<String, String>, StorageError> {
        let rows: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT p.value,
                    (SELECT e.created_at FROM durable_event e
                      WHERE e.project_id = p.value
                        AND e.kind IN (SELECT value FROM json_each(?))
                      ORDER BY e.seq DESC LIMIT 1)
               FROM json_each(?) p
              ORDER BY p.key",
        )
        .bind(serde_json::to_string(kinds)?)
        .bind(serde_json::to_string(projects)?)
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(project, at)| Some((project, at?)))
            .collect())
    }

    /// What events of `kind` carry that were recorded in one of `operations`, or in `thread`
    /// while no turn was known to run: the oldest first.
    pub async fn recorded_in(
        &self,
        thread: &ThreadId,
        operations: &[String],
        kind: &str,
    ) -> Result<Vec<String>, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT payload_json FROM durable_event
              WHERE kind = ?
                AND (operation_id IN (SELECT value FROM json_each(?))
                     OR (thread_id = ? AND operation_id IS NULL))
              ORDER BY seq",
        )
        .bind(kind)
        .bind(serde_json::to_string(operations)?)
        .bind(thread.as_str())
        .fetch_all(self.storage.reader())
        .await?)
    }

    /// A project's events of `kinds` after `after` and up to `upto`, the newest first.
    pub async fn recorded(
        &self,
        project: &ProjectId,
        (after, upto): (EventCursor, EventCursor),
        kinds: &[&str],
        limit: i64,
    ) -> Result<Vec<StoredEvent>, StorageError> {
        let rows: Vec<EventRow> = sqlx::query_as(
            "SELECT seq, kind, operation_id, thread_id, payload_json, created_at
               FROM durable_event
              WHERE project_id = ? AND seq > ? AND seq <= ?
                AND kind IN (SELECT value FROM json_each(?))
              ORDER BY seq DESC
              LIMIT ?",
        )
        .bind(project.as_str())
        .bind(after.0)
        .bind(upto.0)
        .bind(serde_json::to_string(kinds)?)
        .bind(limit)
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows.into_iter().map(Self::stored).collect())
    }
}
