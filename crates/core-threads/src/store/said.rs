//! One job: the conversations a person can open, and what was written in one.
use super::ThreadsStore;
use crate::{SaidBy, ThreadId};
use core_db::StorageError;
use core_projects::ProjectId;

/// A conversation as a search meets it.
pub(crate) struct Talk {
    pub(crate) id: ThreadId,
    pub(crate) project_id: ProjectId,
    pub(crate) title: String,
    pub(crate) agent: Option<String>,
    pub(crate) last_at: String,
    /// A fork holds copies of what its source says, up to here; 0 when the source is gone.
    copied: i64,
}

pub(crate) struct Message {
    pub(crate) ordinal: i64,
    pub(crate) by: SaidBy,
    pub(crate) at: String,
    pub(crate) body: String,
}

impl ThreadsStore {
    /// The one last written in first, from the last message's time and the id `from` names on.
    pub(crate) async fn talks(
        &self,
        from: Option<(&str, &str)>,
    ) -> Result<Vec<Talk>, StorageError> {
        type Row = (String, String, String, Option<String>, String, i64);
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT t.id, t.project_id, t.title, t.profile, last.created_at,
                    COALESCE((SELECT at.ordinal FROM planning_thread source
                                JOIN thread_entry at ON at.id = t.forked_from_entry
                               WHERE source.id = t.forked_from_thread
                                 AND source.removed_at IS NULL), 0)
               FROM planning_thread t
               JOIN thread_entry last
                 ON last.thread_id = t.id AND last.ordinal = t.next_entry_ordinal - 1
              WHERE t.removed_at IS NULL AND t.hidden = 0 AND t.kind = 'planning'
                AND (?1 IS NULL OR last.created_at < ?1 OR (last.created_at = ?1 AND t.id >= ?2))
              ORDER BY last.created_at DESC, t.id",
        )
        .bind(from.map(|(at, _)| at))
        .bind(from.map(|(_, id)| id))
        .fetch_all(self.storage.reader())
        .await?;
        let talk = |(id, project, title, agent, last_at, copied)| Talk {
            id: ThreadId::from_stored(id),
            project_id: ProjectId::from_recorded(project),
            title,
            agent,
            last_at,
            copied,
        };
        Ok(rows.into_iter().map(talk).collect())
    }

    /// At most `most` of the talk's own messages before `before`, newest first.
    pub(crate) async fn messages(
        &self,
        talk: &Talk,
        before: i64,
        most: i64,
    ) -> Result<Vec<Message>, StorageError> {
        let rows: Vec<(i64, bool, String, String)> = sqlx::query_as(
            "SELECT ordinal, kind = 'UserMessage', created_at, body FROM thread_entry
              WHERE thread_id = ? AND ordinal > ? AND ordinal < ?
                AND ((kind = 'UserMessage' AND author_kind = 'User') OR kind = 'AgentMessage')
              ORDER BY ordinal DESC LIMIT ?",
        )
        .bind(talk.id.as_str())
        .bind(talk.copied)
        .bind(before)
        .bind(most)
        .fetch_all(self.storage.reader())
        .await?;
        let message = |(ordinal, person, at, body)| Message {
            ordinal,
            by: if person {
                SaidBy::Person
            } else {
                SaidBy::Agent
            },
            at,
            body,
        };
        Ok(rows.into_iter().map(message).collect())
    }
}
