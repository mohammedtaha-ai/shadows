//! Project lifecycle effects that span the registration and indexing owners.
mod error;
mod store;

use codebase::Codebase;
use core_db::{CommandContext, Storage};
use core_projects::{Project, ProjectId, Projects};
pub use error::ProjectLifecycleError;
use project_environment::Environment;
use std::sync::Arc;
use store::ProjectLifecycleStore;

#[derive(Clone)]
pub struct ProjectLifecycle {
    store: ProjectLifecycleStore,
    projects: Projects,
    code: Codebase,
    environment: Environment,
}

impl ProjectLifecycle {
    pub fn new(
        storage: Arc<Storage>,
        projects: Projects,
        code: Codebase,
        environment: Environment,
    ) -> Self {
        Self {
            store: ProjectLifecycleStore::with_storage(storage),
            projects,
            code,
            environment,
        }
    }

    /// Registers the project; only a sent message makes it active in the index.
    pub async fn create(
        &self,
        command_id: String,
        slug: &str,
        name: &str,
        directory: &str,
    ) -> Result<Project, ProjectLifecycleError> {
        let project = self
            .projects
            .create(command_id, slug, name, directory)
            .await?;
        Ok(project)
    }

    /// Commit removal before stopping its index worker; a replay returns the retained row.
    pub async fn remove(
        &self,
        command_id: String,
        project: &ProjectId,
    ) -> Result<Project, ProjectLifecycleError> {
        let ctx = CommandContext::user(
            command_id,
            "project.remove",
            serde_json::json!({ "project": project }),
        );
        let removed = self.store.remove(&ctx, project).await?;
        let (code, environment) = (self.code.clone(), self.environment.clone());
        let gone = project.clone();
        // A client disconnect after commit must not leave the worker or a command running.
        let _ = tokio::spawn(async move {
            code.forget(&gone).await;
            environment.forget(&gone).await;
        })
        .await;
        Ok(removed)
    }
}
