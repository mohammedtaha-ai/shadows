//! Thread records accessed inside another owner's transaction or read snapshot.
use crate::{
    PlanningThread, ThreadEntry, ThreadEntryId, ThreadEntryKind, ThreadId, Threads, TurnContext,
};
use core_db::StorageError;
use core_projects::{ProjectId, Projects};
use sqlx::SqliteConnection;
use std::path::{Path, PathBuf};

impl Threads {
    /// Historical metadata, including a removed thread.
    pub async fn get_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
    ) -> Result<PlanningThread, StorageError> {
        super::ThreadsStore::load_thread(conn, thread).await
    }

    /// The project of a retained thread, including a removed one.
    pub async fn project_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
    ) -> Result<ProjectId, StorageError> {
        let project: String =
            sqlx::query_scalar("SELECT project_id FROM planning_thread WHERE id=?")
                .bind(thread.as_str())
                .fetch_optional(conn)
                .await?
                .ok_or(StorageError::NotFound("planning_thread"))?;
        Ok(ProjectId::from_recorded(project))
    }

    pub async fn is_live_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
    ) -> Result<bool, StorageError> {
        let live: Option<i64> =
            sqlx::query_scalar("SELECT 1 FROM planning_thread WHERE id=? AND removed_at IS NULL")
                .bind(thread.as_str())
                .fetch_optional(conn)
                .await?;
        Ok(live.is_some())
    }

    pub async fn require_live_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
    ) -> Result<(), StorageError> {
        if Self::is_live_in(conn, thread).await? {
            Ok(())
        } else {
            Err(StorageError::NotFound("planning_thread"))
        }
    }

    /// Facts for an opening or a turn, read from the caller's snapshot.
    pub async fn turn_context_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
    ) -> Result<TurnContext, StorageError> {
        let row = Self::get_in(conn, thread).await?;
        if row.removed_at.is_some() {
            return Err(StorageError::NotFound("planning_thread"));
        }
        type Session = (Option<String>, Option<String>, Option<String>);
        let (session, fork_session, own): Session = sqlx::query_as(
            "SELECT harness_session_id,fork_session_id,folder FROM planning_thread WHERE id=?",
        )
        .bind(thread.as_str())
        .fetch_one(&mut *conn)
        .await?;
        let project_id = row.project_id;
        let project = Projects::get_in(conn, &project_id).await?;
        Ok(TurnContext {
            profile: row.profile,
            apart: own.is_some(),
            folder: own.or(project.directory).map(PathBuf::from),
            harness_session_id: session,
            harness: row.harness,
            project_id,
            fork_session_id: fork_session,
            kind: row.kind,
            design_origin: row.design_origin,
            design_offer_id: row.design_offer_id,
        })
    }

    /// Gives the thread a folder of its own to run in, before its first session opens. The same
    /// folder again changes nothing; another one, or any once a session has opened, is refused,
    /// because a CLI finds a session only from the folder it began in.
    pub async fn set_folder_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        folder: &Path,
    ) -> Result<(), StorageError> {
        let refused = |why: &str| StorageError::Constraint(format!("the thread's folder {why}"));
        let folder = (folder.to_str().filter(|_| folder.is_absolute()))
            .ok_or_else(|| refused("is not an absolute path in Unicode"))?;
        let (now, begun): (Option<String>, bool) = sqlx::query_as(
            "SELECT folder, next_entry_ordinal > 1 OR harness_session_id IS NOT NULL
             FROM planning_thread WHERE id=? AND removed_at IS NULL",
        )
        .bind(thread.as_str())
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(StorageError::NotFound("planning_thread"))?;
        match now {
            Some(now) if now == folder => return Ok(()),
            Some(_) => return Err(refused("is set already")),
            None if begun => return Err(refused("is fixed: the conversation has begun")),
            None => {}
        }
        sqlx::query("UPDATE planning_thread SET folder=? WHERE id=?")
            .bind(folder)
            .bind(thread.as_str())
            .execute(conn)
            .await?;
        Ok(())
    }

    pub async fn list_for_profile_in(
        conn: &mut SqliteConnection,
        slug: &str,
    ) -> Result<Vec<PlanningThread>, StorageError> {
        super::ThreadsStore::profile_threads(conn, slug, true).await
    }
}

impl super::ThreadsStore {
    pub(super) async fn profile_threads(
        conn: &mut SqliteConnection,
        slug: &str,
        include_hidden: bool,
    ) -> Result<Vec<PlanningThread>, StorageError> {
        let rows: Vec<super::thread::ThreadRow> = sqlx::query_as(
            "SELECT id,project_id,title,status,created_at,harness_kind,
                    forked_from_thread,removed_at,profile,kind,design_parent_thread_id,
                    design_offer_id,agent_role,scope_revision,design_targets AS targets
             FROM planning_thread WHERE profile=? AND removed_at IS NULL
               AND kind='planning'
               AND (? OR hidden = 0)
             ORDER BY created_at DESC,id DESC",
        )
        .bind(slug)
        .bind(include_hidden)
        .fetch_all(conn)
        .await?;
        rows.into_iter()
            .map(super::ThreadsStore::into_thread)
            .collect()
    }
}

impl crate::Threads {
    /// The immutable card stored with an entry; a missing or null card keeps SQL's error.
    pub async fn card_in(
        conn: &mut SqliteConnection,
        entry: &ThreadEntryId,
    ) -> Result<String, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT card_json FROM thread_entry WHERE id=?")
                .bind(entry.as_str())
                .fetch_one(conn)
                .await?,
        )
    }

    /// Replaces the card of an entry of `thread`, inside the caller's
    /// transaction: a question's card records the person's choice.
    pub async fn set_card_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        entry: &ThreadEntryId,
        card: &serde_json::Value,
    ) -> Result<(), StorageError> {
        let changed = sqlx::query("UPDATE thread_entry SET card_json=? WHERE id=? AND thread_id=?")
            .bind(serde_json::to_string(card)?)
            .bind(entry.as_str())
            .bind(thread.as_str())
            .execute(conn)
            .await?
            .rows_affected();
        if changed == 0 {
            return Err(StorageError::NotFound("thread_entry"));
        }
        Ok(())
    }

    /// User entries retain operation provenance, even when copied by a fork.
    pub async fn user_operations_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
    ) -> Result<Vec<String>, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT operation_id FROM thread_entry
             WHERE thread_id=? AND kind='UserMessage' AND operation_id IS NOT NULL
             ORDER BY ordinal DESC",
        )
        .bind(thread.as_str())
        .fetch_all(conn)
        .await?)
    }

    /// First completed turn wins the durable session id.
    pub async fn record_harness_session_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        session: &str,
    ) -> Result<bool, StorageError> {
        Ok(sqlx::query(
            "UPDATE planning_thread SET harness_session_id=?
                       WHERE id=? AND harness_session_id IS NULL",
        )
        .bind(session)
        .bind(thread.as_str())
        .execute(conn)
        .await?
        .rows_affected()
            == 1)
    }

    /// The harness lacks `expired`: `session`, opened in its place,
    /// becomes the session later turns resume. Only while `expired` is still
    /// the recorded one, so a racing replacement is never overwritten.
    pub async fn replace_harness_session_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        expired: &str,
        session: &str,
    ) -> Result<bool, StorageError> {
        Ok(sqlx::query(
            "UPDATE planning_thread SET harness_session_id=?
                       WHERE id=? AND harness_session_id=?",
        )
        .bind(session)
        .bind(thread.as_str())
        .bind(expired)
        .execute(conn)
        .await?
        .rows_affected()
            == 1)
    }
}

impl Threads {
    /// The harness of a retained thread in the requested project.
    pub async fn harness_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        project: &ProjectId,
    ) -> Result<String, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT harness_kind FROM planning_thread WHERE id=? AND project_id=?",
        )
        .bind(thread.as_str())
        .bind(project.as_str())
        .fetch_one(conn)
        .await?)
    }
    /// The person's latest message in the opaque turn reference: an entry by
    /// an executor, or anyone but the person, is never the request.
    pub async fn request_entry_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        turn: &str,
    ) -> Result<Option<ThreadEntryId>, StorageError> {
        let id: Option<String> = sqlx::query_scalar(
            "SELECT id FROM thread_entry WHERE thread_id=? AND operation_id=? AND \
            kind='UserMessage' AND author_kind='User' ORDER BY ordinal DESC LIMIT 1",
        )
        .bind(thread.as_str())
        .bind(turn)
        .fetch_optional(conn)
        .await?;
        Ok(id.map(ThreadEntryId::from_stored))
    }
    /// The latest `most` entries of `kind` in `thread`, the last one first.
    pub async fn latest_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        kind: ThreadEntryKind,
        most: u32,
    ) -> Result<Vec<ThreadEntry>, StorageError> {
        let rows: Vec<super::entry::EntryRow> = sqlx::query_as(
            "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                    created_at, operation_id, card_json, attachments_json
             FROM thread_entry WHERE thread_id=? AND kind=? ORDER BY ordinal DESC LIMIT ?",
        )
        .bind(thread.as_str())
        .bind(kind.as_str())
        .bind(most)
        .fetch_all(conn)
        .await?;
        rows.into_iter()
            .map(super::ThreadsStore::into_entry)
            .collect()
    }
    /// Immutable entry provenance in the caller's snapshot.
    pub async fn entry_in(
        conn: &mut SqliteConnection,
        id: &ThreadEntryId,
    ) -> Result<(ThreadId, i64), StorageError> {
        let (thread, ordinal): (String, i64) =
            sqlx::query_as("SELECT thread_id,ordinal FROM thread_entry WHERE id=?")
                .bind(id.as_str())
                .fetch_optional(conn)
                .await?
                .ok_or(StorageError::NotFound("thread_entry"))?;
        Ok((ThreadId::from_stored(thread), ordinal))
    }

    /// The turns told in a conversation up to one of its entries, that entry's own among them.
    /// A turn a fork copied keeps its id, so what happened in it is still found.
    pub async fn operations_until_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        ordinal: i64,
    ) -> Result<Vec<String>, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT operation_id FROM thread_entry
             WHERE thread_id=? AND ordinal<=? AND operation_id IS NOT NULL
             GROUP BY operation_id ORDER BY MIN(ordinal)",
        )
        .bind(thread.as_str())
        .bind(ordinal)
        .fetch_all(conn)
        .await?)
    }

    /// The turns of a conversation that had begun when an entry of another one was written.
    pub async fn operations_when_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        entry: &ThreadEntryId,
    ) -> Result<Vec<String>, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT operation_id FROM thread_entry
             WHERE thread_id=? AND operation_id IS NOT NULL
               AND created_at <= (SELECT created_at FROM thread_entry WHERE id=?)
             GROUP BY operation_id ORDER BY MIN(ordinal)",
        )
        .bind(thread.as_str())
        .bind(entry.as_str())
        .fetch_all(conn)
        .await?)
    }
}

impl Threads {
    pub async fn fork_operation_in(
        conn: &mut SqliteConnection,
        source: &ThreadId,
        at: &ThreadEntryId,
    ) -> Result<Option<String>, StorageError> {
        sqlx::query_scalar("SELECT operation_id FROM thread_entry WHERE id=? AND thread_id=?")
            .bind(at.as_str())
            .bind(source.as_str())
            .fetch_optional(conn)
            .await?
            .ok_or(StorageError::NotFound("thread_entry"))
    }
}

impl Threads {
    /// A project's live threads prevent removal, checked in the removal transaction.
    pub async fn has_live_project_threads_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<bool, StorageError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM planning_thread WHERE project_id = ? AND removed_at IS NULL",
        )
        .bind(project.as_str())
        .fetch_one(conn)
        .await?;
        Ok(count > 0)
    }
}
