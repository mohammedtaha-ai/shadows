//! What a run has out of a work's folder, from before the first file goes until the last is back.
use core_db::Storage;

use super::Store;
use crate::error::WorkspacesError;
use crate::model::WorkspaceId;
use crate::without::TakenOut;

impl Store {
    pub(crate) async fn take_out(
        &self,
        id: &WorkspaceId,
        taken: &TakenOut,
    ) -> Result<(), WorkspacesError> {
        let (id, taken) = (id.clone(), serde_json::to_string(taken)?);
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO workspace_without (workspace_id, taken_json, taken_at)
                         VALUES (?, ?, ?)",
                    )
                    .bind(id.as_str())
                    .bind(taken)
                    .bind(Storage::now())
                    .execute(conn)
                    .await?;
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    pub(crate) async fn taken_out(
        &self,
        id: &WorkspaceId,
    ) -> Result<Option<TakenOut>, WorkspacesError> {
        let text: Option<String> =
            sqlx::query_scalar("SELECT taken_json FROM workspace_without WHERE workspace_id = ?")
                .bind(id.as_str())
                .fetch_optional(self.storage.reader())
                .await?;
        Ok(text.map(|text| serde_json::from_str(&text)).transpose()?)
    }

    pub(crate) async fn brought_back(&self, id: &WorkspaceId) -> Result<(), WorkspacesError> {
        let id = id.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query("DELETE FROM workspace_without WHERE workspace_id = ?")
                        .bind(id.as_str())
                        .execute(conn)
                        .await?;
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }
}
