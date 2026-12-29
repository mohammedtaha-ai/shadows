//! One job: who runs on what — the model each role starts on, for one project or for all.
use crate::store::HarnessStore;
use crate::{Harness, HarnessError};
use core_db::{CommandContext, StorageError};
use core_projects::ProjectId;
use shadows_agent::policy;
use sqlx::SqliteConnection;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Planner,
    Designer,
    Executor,
}

impl Role {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Planner => "planner",
            Self::Designer => "designer",
            Self::Executor => "executor",
        }
    }
}

/// A CLI and one model of its catalog. `effort` is null for a model that offers none.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct RoleModel {
    pub harness: String,
    pub model: String,
    #[schema(required)]
    pub effort: Option<String>,
}

/// What each role starts on; null where nothing was chosen.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct RoleModels {
    #[schema(required)]
    pub planner: Option<RoleModel>,
    #[schema(required)]
    pub designer: Option<RoleModel>,
    #[schema(required)]
    pub executor: Option<RoleModel>,
}

impl Harness {
    /// The choices made for `project` itself, or the general ones without a project.
    pub async fn role_models(
        &self,
        project: Option<&ProjectId>,
    ) -> Result<RoleModels, HarnessError> {
        let [planner, designer, executor] = self.store.role_models_of(project).await?;
        Ok(RoleModels {
            planner,
            designer,
            executor,
        })
    }

    /// Saves, or with no `choice` clears, what `role` starts on. A choice must be in the
    /// CLI's catalog now. A conversation or an attempt that exists keeps what it runs on.
    pub async fn set_role_model(
        &self,
        command_id: String,
        project: Option<ProjectId>,
        role: Role,
        choice: Option<RoleModel>,
    ) -> Result<RoleModels, HarnessError> {
        if let Some(choice) = &choice {
            self.check_offered(choice).await?;
        }
        let command = CommandContext::user(
            command_id,
            "role_model.set",
            serde_json::json!({"project": project, "role": role, "choice": choice}),
        );
        self.store
            .set_role_model(command, project.clone(), role, choice)
            .await?;
        self.role_models(project.as_ref()).await
    }

    async fn check_offered(&self, choice: &RoleModel) -> Result<(), HarnessError> {
        let refused = |what: &str, id: &str| HarnessError::SettingNotOffered {
            what: what.into(),
            id: id.into(),
            detail: None,
        };
        if !policy::EXECUTOR_HARNESSES.contains(&choice.harness.as_str()) {
            return Err(refused("harness", &choice.harness));
        }
        let catalog = self.catalog(&choice.harness).await?;
        let model = catalog
            .models
            .iter()
            .find(|model| model.id == choice.model)
            .ok_or_else(|| refused("model", &choice.model))?;
        match &choice.effort {
            None if model.efforts.is_empty() => Ok(()),
            Some(effort) if model.efforts.iter().any(|e| e.enabled && e.id == *effort) => Ok(()),
            effort => Err(refused("effort", effort.as_deref().unwrap_or("none"))),
        }
    }

    /// The executor a task without a choice of its own starts on and when it was chosen, in
    /// the caller's read.
    pub async fn default_executor_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Option<(RoleModel, String)>, StorageError> {
        HarnessStore::role_model_in(conn, project, Role::Executor).await
    }
}
