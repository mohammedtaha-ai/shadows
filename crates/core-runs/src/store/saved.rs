//! The files an ended attempt left, as they were copied, cleaned and put back.
use super::{RunsStore, attempt_progress_in};
use crate::RunsError;
use crate::git::Standing;
use crate::model::{AttemptId, FileChange, SavedFile, SavedState, SavedWork};
use core_db::{Actor, Storage, StorageError};
use core_plans::WorkflowId;
use sqlx::SqliteConnection;

/// One file of a save: what the attempt did to it, both its hashes when it was read, and
/// what the cleaning did.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct SavedEntry {
    pub(crate) path: String,
    pub(crate) change: FileChange,
    #[serde(flatten)]
    pub(crate) standing: Standing,
    pub(crate) state: SavedState,
}

/// One attempt's copied files, not yet put back.
#[derive(Debug, Clone)]
pub(crate) struct Save {
    pub(crate) attempt: AttemptId,
    /// The attempt's number in its task.
    pub(crate) number: u32,
    pub(crate) commit: String,
    pub(crate) files: Vec<SavedEntry>,
    pub(crate) saved_at: String,
    /// The files recorded beside them that were never copied: they are not put back.
    beside: Vec<SavedEntry>,
}

/// The attempt's id and number, the copy, its files, when the attempt started and when they
/// were saved.
type SaveRow = (String, i64, String, String, String, String);

#[derive(sqlx::FromRow)]
struct Row {
    files_json: String,
    saved_at: String,
    restored_at: Option<String>,
    skipped_by: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(crate) struct RecordedSave {
    pub commit_sha: Option<String>,
    pub cleaned_at: Option<String>,
    pub files_json: String,
}

impl RunsStore {
    pub async fn recorded_save(&self, id: &AttemptId) -> Result<Option<RecordedSave>, RunsError> {
        Ok(sqlx::query_as(
            "SELECT commit_sha, cleaned_at, files_json FROM run_attempt_saved WHERE attempt_id=?",
        )
        .bind(id.as_str())
        .fetch_optional(self.storage.reader())
        .await?)
    }

    /// Whether the attempt still holds its scope.
    pub async fn holds_scope(&self, id: &AttemptId) -> Result<bool, RunsError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM run_attempts WHERE id=? AND released_at IS NULL)",
        )
        .bind(id.as_str())
        .fetch_one(self.storage.reader())
        .await?)
    }

    /// The saved work an attempt's read serves, as `conn` sees it.
    pub(super) async fn saved_work_in(
        conn: &mut SqliteConnection,
        id: &AttemptId,
    ) -> Result<Option<SavedWork>, RunsError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT files_json, saved_at, restored_at, skipped_by FROM run_attempt_saved
             WHERE attempt_id=?",
        )
        .bind(id.as_str())
        .fetch_optional(&mut *conn)
        .await?;
        row.map(|row| {
            let files: Vec<SavedEntry> = serde_json::from_str(&row.files_json)?;
            Ok(SavedWork {
                files: files
                    .into_iter()
                    .map(|file| SavedFile {
                        path: file.path,
                        state: file.state,
                    })
                    .collect(),
                saved_at: row.saved_at,
                restored_at: row.restored_at,
                skipped: row.skipped_by.is_some(),
            })
        })
        .transpose()
    }

    /// Records what the attempt left, before any copy is taken. A save an earlier daemon
    /// began without a copy is replaced.
    pub async fn begin_save(&self, id: &AttemptId, files: &[SavedEntry]) -> Result<(), RunsError> {
        let (id, files) = (id.clone(), serde_json::to_string(files)?);
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO run_attempt_saved (attempt_id, files_json, saved_at)
                         VALUES (?,?,?) ON CONFLICT (attempt_id) DO UPDATE SET
                         files_json=excluded.files_json, saved_at=excluded.saved_at",
                    )
                    .bind(id.as_str())
                    .bind(files)
                    .bind(Storage::now())
                    .execute(&mut *conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// The copy was taken: from here on nothing of the save can be lost.
    pub async fn save_copied(&self, id: &AttemptId, commit: &str) -> Result<(), RunsError> {
        let (id, commit) = (id.clone(), commit.to_string());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query("UPDATE run_attempt_saved SET commit_sha=? WHERE attempt_id=?")
                        .bind(commit)
                        .bind(id.as_str())
                        .execute(&mut *conn)
                        .await?;
                    Ok(())
                })
            })
            .await
    }

    /// Each file's result once the cleaning ended.
    pub async fn save_cleaned(
        &self,
        id: &AttemptId,
        files: &[SavedEntry],
    ) -> Result<(), RunsError> {
        let (id, files) = (id.clone(), serde_json::to_string(files)?);
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE run_attempt_saved SET files_json=?, cleaned_at=?
                         WHERE attempt_id=?",
                    )
                    .bind(files)
                    .bind(Storage::now())
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// Frees the scope of an attempt whose files were saved, and journals its progress in the
    /// same write: an open page then reads the save and that the task may start.
    pub async fn release_saved(&self, id: &AttemptId) -> Result<(), RunsError> {
        let (id, ts) = (id.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE run_attempts SET released_at=? WHERE id=? AND released_at IS NULL",
                    )
                    .bind(&ts)
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    attempt_progress_in(conn, &id, Actor::system(), &ts).await
                })
            })
            .await
    }

    /// The newest copy that no attempt took or skipped, of the task itself or a recorded
    /// ancestor.
    pub async fn newest_save(
        &self,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<Option<Save>, RunsError> {
        let mut read = (self.storage.reader().begin().await).map_err(StorageError::from)?;
        let mut newest: Option<SaveRow> = None;
        for (workflow, task) in Self::copies_in(&mut read, workflow, task).await? {
            let found: Option<SaveRow> = sqlx::query_as(
                "SELECT a.id, a.number, s.commit_sha, s.files_json, a.started_at, s.saved_at
                 FROM run_attempt_saved s JOIN run_attempts a ON a.id=s.attempt_id
                 WHERE a.workflow_id=? AND a.task=? AND a.released_at IS NOT NULL
                   AND s.commit_sha IS NOT NULL AND s.restored_at IS NULL
                   AND s.skipped_by IS NULL
                 ORDER BY a.started_at DESC, a.id DESC LIMIT 1",
            )
            .bind(workflow.as_str())
            .bind(i64::from(task))
            .fetch_optional(&mut *read)
            .await?;
            if let Some(found) = found
                && newest
                    .as_ref()
                    .is_none_or(|old| (&found.4, &found.0) > (&old.4, &old.0))
            {
                newest = Some(found);
            }
        }
        read.commit().await.map_err(StorageError::from)?;
        newest.map(Self::into_save).transpose()
    }

    /// The copy of what attempt `id` left, while no attempt took it, skipped it or is taking it.
    pub async fn save_of(&self, id: &AttemptId) -> Result<Option<Save>, RunsError> {
        let found: Option<SaveRow> = sqlx::query_as(
            "SELECT a.id, a.number, s.commit_sha, s.files_json, a.started_at, s.saved_at
             FROM run_attempt_saved s JOIN run_attempts a ON a.id=s.attempt_id
             WHERE s.attempt_id=? AND a.released_at IS NOT NULL AND s.commit_sha IS NOT NULL
               AND s.restored_at IS NULL AND s.skipped_by IS NULL AND s.restoring_by IS NULL",
        )
        .bind(id.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        found.map(Self::into_save).transpose()
    }

    /// Whether what attempt `id` left went back to the folder because the person asked: it is
    /// recorded as put back for that attempt itself, which no Start is.
    pub async fn put_back_by_person(&self, id: &AttemptId) -> Result<bool, RunsError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM run_attempt_saved
                           WHERE attempt_id=?1 AND restored_by=?1)",
        )
        .bind(id.as_str())
        .fetch_one(self.storage.reader())
        .await?)
    }

    /// The copy `by` began to put back and did not finish.
    pub async fn restoring(&self, by: &AttemptId) -> Result<Option<Save>, RunsError> {
        let found: Option<SaveRow> = sqlx::query_as(
            "SELECT a.id, a.number, s.commit_sha, s.files_json, a.started_at, s.saved_at
             FROM run_attempt_saved s JOIN run_attempts a ON a.id=s.attempt_id
             WHERE s.restoring_by=? AND s.commit_sha IS NOT NULL",
        )
        .bind(by.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        found.map(Self::into_save).transpose()
    }

    /// The files a Start of `by` put back, as the attempt before it had left them.
    pub async fn put_back_for(&self, by: &AttemptId) -> Result<Vec<SavedEntry>, RunsError> {
        let found: Option<String> = sqlx::query_scalar(
            "SELECT files_json FROM run_attempt_saved WHERE restored_by=?
             ORDER BY restored_at DESC, attempt_id DESC LIMIT 1",
        )
        .bind(by.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        let mut files: Vec<SavedEntry> = match found {
            Some(files) => serde_json::from_str(&files)?,
            None => Vec::new(),
        };
        files.retain(|file| file.state != SavedState::Unproven);
        Ok(files)
    }

    fn into_save((id, number, commit, files, _, saved_at): SaveRow) -> Result<Save, RunsError> {
        let recorded: Vec<SavedEntry> = serde_json::from_str(&files)?;
        let (beside, files) =
            (recorded.into_iter()).partition(|file| file.state == SavedState::Unproven);
        Ok(Save {
            attempt: AttemptId::from_recorded(id),
            number: u32::try_from(number)
                .map_err(|_| StorageError::Constraint("run_attempts number".into()))?,
            commit,
            files,
            saved_at,
            beside,
        })
    }

    /// Records that `by` is putting `save` back, before any file is touched. Answers whether
    /// the save was still free to take.
    pub async fn begin_restore(&self, save: &Save, by: &AttemptId) -> Result<bool, RunsError> {
        let (id, by) = (save.attempt.clone(), by.clone());
        let files: Vec<&SavedEntry> = save.files.iter().chain(&save.beside).collect();
        let files = serde_json::to_string(&files)?;
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let changed = sqlx::query(
                        "UPDATE run_attempt_saved SET restoring_by=?1, files_json=?3
                         WHERE attempt_id=?2 AND restoring_by IS NULL
                           AND restored_at IS NULL AND skipped_by IS NULL",
                    )
                    .bind(by.as_str())
                    .bind(id.as_str())
                    .bind(files)
                    .execute(&mut *conn)
                    .await?;
                    Self::told_of_save(conn, &id, changed.rows_affected()).await
                })
            })
            .await
    }

    /// Every file of `save` is back in the folder, for `by`.
    pub async fn restored(&self, save: &Save, by: &AttemptId) -> Result<bool, RunsError> {
        let (id, by) = (save.attempt.clone(), by.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let changed = sqlx::query(
                        "UPDATE run_attempt_saved
                         SET restored_by=?1, restored_at=?3, restoring_by=NULL
                         WHERE attempt_id=?2 AND restoring_by=?1",
                    )
                    .bind(by.as_str())
                    .bind(id.as_str())
                    .bind(Storage::now())
                    .execute(&mut *conn)
                    .await?;
                    Self::told_of_save(conn, &id, changed.rows_affected()).await
                })
            })
            .await
    }

    /// What `by` had put back of `save` is out of the folder again: the save is free to take.
    pub async fn restore_undone(&self, save: &Save, by: &AttemptId) -> Result<bool, RunsError> {
        let (id, by) = (save.attempt.clone(), by.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let changed = sqlx::query(
                        "UPDATE run_attempt_saved SET restoring_by=NULL
                         WHERE attempt_id=?2 AND restoring_by=?1",
                    )
                    .bind(by.as_str())
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    Self::told_of_save(conn, &id, changed.rows_affected()).await
                })
            })
            .await
    }

    /// The person started `by` without `save`, so no later start asks again.
    pub async fn skip_save(&self, save: &Save, by: &AttemptId) -> Result<bool, RunsError> {
        let (id, by) = (save.attempt.clone(), by.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let changed = sqlx::query(
                        "UPDATE run_attempt_saved SET skipped_by=?1
                         WHERE attempt_id=?2 AND restoring_by IS NULL AND restored_at IS NULL",
                    )
                    .bind(by.as_str())
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    Self::told_of_save(conn, &id, changed.rows_affected()).await
                })
            })
            .await
    }

    /// Journals the progress of the attempt whose save changed, so an open page reads what
    /// became of its files. Answers whether it did change.
    async fn told_of_save(
        conn: &mut SqliteConnection,
        id: &AttemptId,
        changed: u64,
    ) -> Result<bool, RunsError> {
        if changed == 1 {
            attempt_progress_in(conn, id, Actor::system(), &Storage::now()).await?;
        }
        Ok(changed == 1)
    }

    /// Holds the next save between its copy and its cleaning.
    #[cfg(feature = "test-support")]
    pub fn gate_cleaning(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        Self::set_gate(&self.clean_gate)
    }

    #[cfg(feature = "test-support")]
    pub async fn wait_to_clean(&self) {
        Self::wait_at(&self.clean_gate).await;
    }
}
