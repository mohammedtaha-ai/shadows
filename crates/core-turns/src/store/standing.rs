//! One job: the queries behind a read of every project at once, each over all conversations.
use crate::TurnsError;
use crate::model::QuestionId;
use crate::standing::OpenQuestion;
use core_threads::{ThreadEntryId, ThreadId, Threads};
use std::collections::{HashMap, HashSet};

impl super::TurnsStore {
    pub async fn open_questions(&self) -> Result<Vec<OpenQuestion>, TurnsError> {
        let mut read = self.storage.reader().begin().await?;
        let rows: Vec<(String, String, String, String, String)> = sqlx::query_as(
            "SELECT id, thread_id, entry_id, question, asked_at
               FROM person_question WHERE chosen IS NULL ORDER BY asked_at, id",
        )
        .fetch_all(&mut *read)
        .await?;
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let entries: Vec<ThreadEntryId> = rows
            .iter()
            .map(|row| ThreadEntryId::from_recorded(row.2.clone()))
            .collect();
        let mut past: HashSet<ThreadEntryId> = HashSet::new();
        for entry in Threads::person_wrote_after_in(&mut read, &entries).await? {
            // A guarded change waits for its own answer, whatever is written after it.
            if Self::change_asked_in(&mut read, &entry).await?.is_none() {
                past.insert(entry);
            }
        }
        read.commit().await?;
        Ok(rows
            .into_iter()
            .zip(entries)
            .filter(|(_, entry)| !past.contains(entry))
            .map(|((id, thread, _, question, asked_at), _)| OpenQuestion {
                id: QuestionId::from_stored(id),
                thread_id: ThreadId::from_recorded(thread),
                question,
                asked_at,
            })
            .collect())
    }

    pub async fn queued_counts(&self) -> Result<HashMap<ThreadId, u32>, TurnsError> {
        let rows: Vec<(String, u32)> = sqlx::query_as(
            "SELECT thread_id, COUNT(*) FROM queued_message
              WHERE COALESCE(json_extract(notice_json, '$.waits'), 0) = 0
              GROUP BY thread_id ORDER BY thread_id",
        )
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(thread, count)| (ThreadId::from_recorded(thread), count))
            .collect())
    }
}
