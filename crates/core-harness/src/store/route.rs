//! The provider each session ran on, and the model each role starts on.
use super::HarnessStore;
use crate::{HarnessError, Role, RoleModel};
use core_db::{CommandContext, Storage, StorageError};
use core_projects::ProjectId;
use core_threads::ThreadId;
use sqlx::SqliteConnection;

type RoleRow = (String, String, Option<String>, String);

impl HarnessStore {
    /// Keeps that `session` runs on `provider`.
    pub(crate) async fn keep_session_provider(
        &self,
        session: &str,
        provider: &str,
    ) -> Result<(), StorageError> {
        let (session, provider) = (session.to_owned(), provider.to_owned());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO provider_session (session_id, provider_slug, created_at)
                         VALUES (?,?,?) ON CONFLICT (session_id) DO NOTHING",
                    )
                    .bind(&session)
                    .bind(&provider)
                    .bind(Storage::now())
                    .execute(&mut *conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    pub(crate) async fn session_provider(
        &self,
        session: &str,
    ) -> Result<Option<String>, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT provider_slug FROM provider_session WHERE session_id = ?")
                .bind(session)
                .fetch_optional(self.storage.reader())
                .await?,
        )
    }

    /// The model of the thread's latest turn.
    pub(crate) async fn last_model(
        &self,
        thread: &ThreadId,
    ) -> Result<Option<String>, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT i.requested_model FROM agent_invocation i
             JOIN operation o ON o.id = i.operation_id
             JOIN thread_entry e ON e.operation_id = o.id AND e.thread_id = o.thread_id
             WHERE o.thread_id = ? ORDER BY e.ordinal DESC LIMIT 1",
        )
        .bind(thread.as_str())
        .fetch_optional(self.storage.reader())
        .await?)
    }

    /// The project's model for `role`, or the general one.
    pub(crate) async fn role_model(
        &self,
        project: &ProjectId,
        role: Role,
    ) -> Result<Option<RoleModel>, StorageError> {
        let mut conn = self.storage.reader().acquire().await?;
        let found = Self::role_model_in(&mut conn, project, role).await?;
        Ok(found.map(|(choice, _)| choice))
    }

    pub(crate) async fn role_model_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        role: Role,
    ) -> Result<Option<(RoleModel, String)>, StorageError> {
        for project in [Some(project.as_str()), None] {
            if let Some(found) = role_row(conn, project, role).await? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    pub(crate) async fn role_models_of(
        &self,
        project: Option<&ProjectId>,
    ) -> Result<[Option<RoleModel>; 3], StorageError> {
        let mut conn = self.storage.reader().acquire().await?;
        let project = project.map(ProjectId::as_str);
        let mut found = [None, None, None];
        for (slot, role) in found
            .iter_mut()
            .zip([Role::Planner, Role::Designer, Role::Executor])
        {
            *slot = role_row(&mut conn, project, role)
                .await?
                .map(|(choice, _)| choice);
        }
        Ok(found)
    }

    pub(crate) async fn set_role_model(
        &self,
        command: CommandContext,
        project: Option<ProjectId>,
        role: Role,
        choice: Option<RoleModel>,
    ) -> Result<(), HarnessError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let target = project.as_ref().map_or("", ProjectId::as_str);
                    if CommandContext::classify(conn, &command, "RoleModel", target)
                        .await?
                        .is_some()
                    {
                        return Ok(());
                    }
                    if let Some(project) = &project {
                        core_projects::Projects::require_live_in(conn, project).await?;
                    }
                    let ts = Storage::now();
                    sqlx::query("DELETE FROM role_model WHERE project_id IS ? AND role = ?")
                        .bind(project.as_ref().map(ProjectId::as_str))
                        .bind(role.as_str())
                        .execute(&mut *conn)
                        .await?;
                    if let Some(choice) = &choice {
                        sqlx::query(
                            "INSERT INTO role_model
                               (project_id, role, harness_kind, model, effort, updated_at)
                             VALUES (?,?,?,?,?,?)",
                        )
                        .bind(project.as_ref().map(ProjectId::as_str))
                        .bind(role.as_str())
                        .bind(&choice.harness)
                        .bind(&choice.model)
                        .bind(&choice.effort)
                        .bind(&ts)
                        .execute(&mut *conn)
                        .await?;
                    }
                    CommandContext::record_command(
                        conn,
                        &command,
                        "RoleModel",
                        target,
                        "RoleModel",
                        role.as_str(),
                        &ts,
                    )
                    .await?;
                    Ok(())
                })
            })
            .await
    }
}

/// The choice and when it was made.
async fn role_row(
    conn: &mut SqliteConnection,
    project: Option<&str>,
    role: Role,
) -> Result<Option<(RoleModel, String)>, StorageError> {
    let row: Option<RoleRow> = sqlx::query_as(
        "SELECT harness_kind, model, effort, updated_at FROM role_model
         WHERE project_id IS ? AND role = ?",
    )
    .bind(project)
    .bind(role.as_str())
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|(harness, model, effort, at)| {
        let choice = RoleModel {
            harness,
            model,
            effort,
        };
        (choice, at)
    }))
}
