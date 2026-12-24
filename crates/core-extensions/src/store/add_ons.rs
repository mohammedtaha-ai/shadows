//! SQL for a project's add-on choices.
use super::ExtensionsStore;
use crate::{AddOnChoice, ExtensionsError};
use core_db::{CommandContext, Storage, StorageError};
use core_projects::{ProjectId, Projects};
use std::collections::BTreeMap;

impl ExtensionsStore {
    /// Whether the project is AYLUL's own, and its choices by add-on.
    pub(crate) async fn add_on_choices(
        &self,
        project: &ProjectId,
    ) -> Result<(bool, BTreeMap<String, AddOnChoice>), ExtensionsError> {
        let mut read = self.storage.reader().begin().await?;
        let assistant = match Projects::get_in(&mut read, project).await {
            Ok(project) => project.assistant,
            Err(StorageError::NotFound(_)) => return Err(ExtensionsError::NotFound),
            Err(error) => return Err(error.into()),
        };
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT add_on_id, roles_json, settings_json FROM project_add_on
             WHERE project_id = ? ORDER BY add_on_id",
        )
        .bind(project.as_str())
        .fetch_all(&mut *read)
        .await?;
        let mut choices = BTreeMap::new();
        for (id, roles, settings) in rows {
            let choice = AddOnChoice {
                roles: serde_json::from_str(&roles)?,
                settings: serde_json::from_str(&settings)?,
            };
            choices.insert(id, choice);
        }
        Ok((assistant, choices))
    }

    pub(crate) async fn set_add_on(
        &self,
        command: CommandContext,
        project: &ProjectId,
        id: &str,
        choice: &AddOnChoice,
    ) -> Result<(), ExtensionsError> {
        let (project, id) = (project.clone(), id.to_owned());
        let roles = serde_json::to_string(&choice.roles)?;
        let settings = serde_json::to_string(&choice.settings)?;
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let scope = ("Project", project.as_str());
                    if CommandContext::classify(conn, &command, scope.0, scope.1)
                        .await?
                        .is_some()
                    {
                        return Ok(());
                    }
                    Projects::require_live_in(conn, &project).await?;
                    let now = Storage::now();
                    sqlx::query(
                        "INSERT INTO project_add_on
                           (project_id, add_on_id, roles_json, settings_json, updated_at)
                         VALUES (?, ?, ?, ?, ?)
                         ON CONFLICT (project_id, add_on_id) DO UPDATE SET
                           roles_json = excluded.roles_json,
                           settings_json = excluded.settings_json,
                           updated_at = excluded.updated_at",
                    )
                    .bind(project.as_str())
                    .bind(&id)
                    .bind(roles)
                    .bind(settings)
                    .bind(&now)
                    .execute(&mut *conn)
                    .await?;
                    CommandContext::record_command(
                        conn, &command, scope.0, scope.1, "AddOn", &id, &now,
                    )
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    pub(crate) async fn add_on_stamp(
        &self,
        project: &ProjectId,
    ) -> Result<String, ExtensionsError> {
        let latest: Option<String> =
            sqlx::query_scalar("SELECT MAX(updated_at) FROM project_add_on WHERE project_id = ?")
                .bind(project.as_str())
                .fetch_one(self.storage.reader())
                .await?;
        Ok(latest.unwrap_or_default())
    }
}
