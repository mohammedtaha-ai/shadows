//! One job: the folders sessions opened in, with when each lasting answer there was first seen.
use super::{ProjectId, ProjectsStore};
use core_db::StorageError;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

impl ProjectsStore {
    pub(crate) async fn session_folders(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<PathBuf>, StorageError> {
        let folders: Vec<String> = sqlx::query_scalar(
            "SELECT folder FROM session_folder WHERE project_id = ? ORDER BY folder",
        )
        .bind(project.as_str())
        .fetch_all(self.storage.reader())
        .await?;
        Ok(folders.into_iter().map(PathBuf::from).collect())
    }

    /// When each answer in `folder` was first seen, by its rule's digest.
    pub(crate) async fn seen_permissions(
        &self,
        folder: &Path,
    ) -> Result<BTreeMap<String, String>, StorageError> {
        let stored: Option<String> =
            sqlx::query_scalar("SELECT permissions_seen FROM session_folder WHERE folder = ?")
                .bind(folder.to_string_lossy())
                .fetch_optional(self.storage.reader())
                .await?;
        Ok(stored
            .map(|stored| serde_json::from_str(&stored))
            .transpose()?
            .unwrap_or_default())
    }

    /// Writes only when something changed: a session opening is no news by itself.
    pub(crate) async fn keep_seen_permissions(
        &self,
        project: Option<&ProjectId>,
        folder: &Path,
        seen: BTreeMap<String, String>,
    ) -> Result<(), StorageError> {
        let folder = folder.to_string_lossy().into_owned();
        let seen = serde_json::to_string(&seen)?;
        let known: Option<String> =
            sqlx::query_scalar("SELECT permissions_seen FROM session_folder WHERE folder = ?")
                .bind(&folder)
                .fetch_optional(self.storage.reader())
                .await?;
        if known.as_ref() == Some(&seen) {
            return Ok(());
        }
        let project = project.map(|project| project.as_str().to_owned());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO session_folder (folder, project_id, permissions_seen)
                         VALUES (?,?,?) ON CONFLICT (folder) DO UPDATE
                         SET project_id = excluded.project_id,
                             permissions_seen = excluded.permissions_seen",
                    )
                    .bind(folder)
                    .bind(project)
                    .bind(seen)
                    .execute(conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// The person took one answer out of a file that held `was`: that content is accepted no
    /// more, nor is `shown`, which they saw the answer in. `now`, the file without it, is
    /// accepted when `was` was.
    pub(crate) async fn accepted_without(
        &self,
        project: &ProjectId,
        shown: Option<String>,
        was: Option<String>,
        now: Option<String>,
    ) -> Result<(), StorageError> {
        let project = project.clone();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    let mut files = super::kept_settings(conn, &project).await?.accepted;
                    let carried = was.is_some_and(|was| files.remove(&was));
                    let ended = shown.is_some_and(|shown| files.remove(&shown));
                    if !carried && !ended {
                        return Ok(());
                    }
                    files.extend(now.filter(|_| carried));
                    sqlx::query("UPDATE project SET accepted_settings = ? WHERE id = ?")
                        .bind(serde_json::to_string(&files)?)
                        .bind(project.as_str())
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .await
    }
}
