//! One job: the thread facts a read of every project at once needs, in one query each.
use crate::{ThreadBrief, ThreadEntryId, ThreadId, ThreadKind, Threads, ThreadsError};
use core_db::StorageError;
use core_projects::ProjectId;
use sqlx::SqliteConnection;

impl Threads {
    /// Every live thread of every project: conversations, an agent group's member threads
    /// and the threads executors run in.
    pub async fn briefs(&self) -> Result<Vec<ThreadBrief>, ThreadsError> {
        type Row = (String, String, String, String, Option<String>, bool);
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id, project_id, title, kind, profile, COALESCE(agent_role = 'ui_ux', 0)
               FROM planning_thread WHERE removed_at IS NULL ORDER BY id",
        )
        .fetch_all(self.store.storage.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, project, title, kind, profile, designer)| ThreadBrief {
                    id: ThreadId::from_stored(id),
                    project_id: ProjectId::from_recorded(project),
                    title,
                    kind: ThreadKind::from_stored(&kind),
                    profile,
                    designer,
                },
            )
            .collect())
    }

    /// Which of `entries` the person has written after, in the same conversation.
    pub async fn person_wrote_after_in(
        conn: &mut SqliteConnection,
        entries: &[ThreadEntryId],
    ) -> Result<Vec<ThreadEntryId>, StorageError> {
        let ids: Vec<&str> = entries.iter().map(ThreadEntryId::as_str).collect();
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT e.id FROM thread_entry e
              WHERE e.id IN (SELECT value FROM json_each(?))
                AND EXISTS (SELECT 1 FROM thread_entry l
                             WHERE l.thread_id = e.thread_id AND l.ordinal > e.ordinal
                               AND l.kind = 'UserMessage' AND l.author_kind = 'User')
              ORDER BY e.id",
        )
        .bind(serde_json::to_string(&ids)?)
        .fetch_all(conn)
        .await?;
        Ok(ids.into_iter().map(ThreadEntryId::from_stored).collect())
    }
}
