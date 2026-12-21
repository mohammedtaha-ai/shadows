//! The files an ended attempt left, as they were copied, cleaned and put back.
use super::{RunsStore, attempt_progress_in};
use crate::RunsError;
use crate::git::Standing;
use crate::model::{AttemptId, FileChange, SavedFile, SavedState, SavedWork};
use core_db::{Actor, Storage};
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

#[derive(sqlx::FromRow)]
struct Row {
    files_json: String,
    saved_at: String,
    restored_at: Option<String>,
    skipped_by: Option<String>,
}

impl RunsStore {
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
