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

    /// Keeps the settings accepted as they are after the person took one answer out of them.
    pub(crate) async fn still_accepted(
        &self,
        project: &ProjectId,
        files: Vec<String>,
    ) -> Result<(), StorageError> {
        let project = project.clone();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE project SET accepted_settings = ?
                         WHERE id = ? AND accepted_settings IS NOT NULL",
                    )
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
