//! Which projects an agent may read: none until the person names them.
use crate::store::{AgentsStore, COMMAND_SCOPE};
use crate::{Agents, AgentsError};
use core_db::CommandContext;
use core_projects::ProjectId;

/// The projects an agent may read, as the person chose them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct ReadableProjects {
    /// By id; a project the person removed is no longer among them.
    pub project_ids: Vec<ProjectId>,
    /// What the next change names as the choice it was made over.
    pub revision: i64,
}

impl Agents {
    /// The projects a live agent may read now.
    pub async fn readable_projects(&self, slug: &str) -> Result<ReadableProjects, AgentsError> {
        self.store.readable_projects(slug).await
    }

    /// Replaces the projects a live agent may read. A choice made over an older one is refused
    /// with the revision to read again, so two windows never undo each other.
    pub async fn choose_readable_projects(
        &self,
        command_id: String,
        slug: &str,
        expected_revision: i64,
        mut project_ids: Vec<ProjectId>,
    ) -> Result<ReadableProjects, AgentsError> {
        project_ids.sort_by(|left, right| left.as_str().cmp(right.as_str()));
        project_ids.dedup();
        let command = CommandContext::user(
            command_id,
            "agent.readable_projects",
            serde_json::json!({
                "slug": slug, "expected_revision": expected_revision, "project_ids": project_ids
            }),
        );
        let slug = slug.to_owned();
        self.store
            .write(move |conn| {
                Box::pin(async move {
                    let (scope, key) = COMMAND_SCOPE;
                    if CommandContext::classify(conn, &command, scope, key)
                        .await?
                        .is_none()
                    {
                        AgentsStore::choose_readable_in(
                            conn,
                            &slug,
                            expected_revision,
                            &project_ids,
                        )
                        .await?;
                        AgentsStore::record_in(conn, &command, &slug).await?;
                    }
                    AgentsStore::readable_in(conn, &slug).await
                })
            })
            .await
    }
}
