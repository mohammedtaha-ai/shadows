//! SQL for the projects an agent may read.
use super::AgentsStore;
use crate::{AgentsError, ReadableProjects};
use core_db::StorageError;
use core_projects::{ProjectId, Projects};
use sqlx::SqliteConnection;

impl AgentsStore {
    pub(crate) async fn readable_projects(
        &self,
        slug: &str,
    ) -> Result<ReadableProjects, AgentsError> {
        let mut snapshot = self.storage.reader().begin().await?;
        Self::readable_in(&mut snapshot, slug).await
    }

    pub(crate) async fn readable_in(
        conn: &mut SqliteConnection,
        slug: &str,
    ) -> Result<ReadableProjects, AgentsError> {
        let revision = Self::readable_revision_in(conn, slug).await?;
        let mut project_ids = Vec::new();
        for id in Self::chosen_in(conn, slug).await? {
            if Projects::is_live_in(conn, &id).await? {
                project_ids.push(id);
            }
        }
        Ok(ReadableProjects {
            project_ids,
            revision,
        })
    }

    /// Puts `projects`, sorted and without repeats, in the place of the agent's choice.
    pub(crate) async fn choose_readable_in(
        conn: &mut SqliteConnection,
        slug: &str,
        expected_revision: i64,
        projects: &[ProjectId],
    ) -> Result<(), AgentsError> {
        let current = Self::readable_revision_in(conn, slug).await?;
        if current != expected_revision {
            return Err(StorageError::RevisionConflict {
                current,
                summary: "readable projects".into(),
            }
            .into());
        }
        if Self::chosen_in(conn, slug).await? == projects {
            return Ok(());
        }
        Self::forget_readable_in(conn, slug).await?;
        for project in projects {
            // Agents' own conversations live in the assistant's project: it is none to read.
            if Projects::get_in(conn, project).await?.assistant {
                return Err(AgentsError::Invalid("not a project to read".into()));
            }
            sqlx::query("INSERT INTO aylul_agent_project (agent_slug, project_id) VALUES (?, ?)")
                .bind(slug)
                .bind(project.as_str())
                .execute(&mut *conn)
                .await?;
        }
        sqlx::query("UPDATE aylul_agent SET projects_revision=projects_revision+1 WHERE slug=?")
            .bind(slug)
            .execute(conn)
            .await?;
        Ok(())
    }

    pub(crate) async fn forget_readable_in(
        conn: &mut SqliteConnection,
        slug: &str,
    ) -> Result<(), AgentsError> {
        sqlx::query("DELETE FROM aylul_agent_project WHERE agent_slug=?")
            .bind(slug)
            .execute(conn)
            .await?;
        Ok(())
    }

    async fn readable_revision_in(
        conn: &mut SqliteConnection,
        slug: &str,
    ) -> Result<i64, AgentsError> {
        sqlx::query_scalar(
            "SELECT projects_revision FROM aylul_agent WHERE slug=? AND deleted_at IS NULL",
        )
        .bind(slug)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| AgentsError::NotFound(slug.into()))
    }

    async fn chosen_in(
        conn: &mut SqliteConnection,
        slug: &str,
    ) -> Result<Vec<ProjectId>, AgentsError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT project_id FROM aylul_agent_project WHERE agent_slug=? ORDER BY project_id",
        )
        .bind(slug)
        .fetch_all(conn)
        .await?;
        Ok(ids.into_iter().map(ProjectId::from_recorded).collect())
    }
}
