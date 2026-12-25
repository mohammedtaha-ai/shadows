//! Project standards: the library of structures, the one each project uses, and its additions.

mod changes;
mod exceptions;
mod model;
mod shipped;
mod store;
mod validation;

use core_projects::{ProjectId, Projects};
mod error;
use core_db::{CommandContext, Storage};
pub use error::StandardsError;
pub use exceptions::{ExceptionEnd, ExceptionGrant, ExceptionState, StructureException};
pub use model::{
    AdditionalPart, BaseStandards, EffectiveStandards, LayerRef, LayerSpec, NewerVersion,
    OfferedStructure, PartKind, Presence, StandardRule, StandardsAdditions,
    StandardsAdditionsVersion, StandardsPin, Structure, StructureChoice, StructureContent,
    StructureEntry, StructureName, StructureUser, StructureVersion, StructureVersionNote,
};
use std::sync::Arc;
use store::StandardsStore;

#[derive(Clone)]
pub struct Standards {
    store: StandardsStore,
    projects: Projects,
}

impl Standards {
    pub fn new(storage: Arc<Storage>, projects: Projects) -> Self {
        Self {
            store: StandardsStore::new(storage),
            projects,
        }
    }

    /// Writes the shipped versions the library does not hold yet. Before anything is served.
    pub async fn start(&self) -> Result<(), StandardsError> {
        let projects = self.projects.list().await?;
        let projects = projects.into_iter().map(|project| project.id).collect();
        Ok(self.store.ship(Self::shipped(), projects).await?)
    }

    /// The library, with the projects that use each structure. AYLUL's own project is not one
    /// the person built, so it is left out.
    pub async fn structures(&self) -> Result<Vec<StructureEntry>, StandardsError> {
        let mut projects = self.projects.list().await?;
        projects.retain(|project| !project.assistant);
        Ok(self.store.library(&projects).await?)
    }

    /// One structure at `number`, or at its newest version.
    pub async fn structure(
        &self,
        id: &str,
        number: Option<i64>,
    ) -> Result<Structure, StandardsError> {
        Ok(self.store.structure(id, number).await?)
    }

    /// The person moves the project to one version of one structure. The map stays as it is:
    /// `Design::project_structure` says what of it no longer fits.
    pub async fn choose_structure(
        &self,
        command_id: String,
        project: &ProjectId,
        structure: String,
        number: i64,
    ) -> Result<(), StandardsError> {
        let params = serde_json::json!({
            "project": project, "structure_id": structure, "number": number,
        });
        let ctx = CommandContext::user(command_id, "ProjectStructureChoose", params);
        let version = StructureVersion {
            id: structure,
            number,
        };
        Ok(self.store.choose(&ctx, project, &version).await?)
    }

    /// The latest project additions, refusing an unknown or removed project.
    pub async fn current(
        &self,
        project: &ProjectId,
    ) -> Result<Option<StandardsAdditionsVersion>, StandardsError> {
        Ok(self.store.current(project).await?)
    }

    pub async fn standards(
        &self,
        project: &ProjectId,
    ) -> Result<EffectiveStandards, StandardsError> {
        Ok(self.store.effective(project).await?)
    }

    pub async fn save_standards_additions(
        &self,
        command_id: String,
        project: &ProjectId,
        content: StandardsAdditions,
    ) -> Result<StandardsAdditionsVersion, StandardsError> {
        let params = serde_json::json!({"project": project, "content": content});
        let ctx = CommandContext::user(command_id, "StandardsAdditionsSave", params);
        self.store
            .save_standards_additions(&ctx, project, &content)
            .await
            .map_err(|error| match error {
                core_db::StorageError::Constraint(message) => {
                    StandardsError::InvalidAdditions(message)
                }
                other => other.into(),
            })
    }
}
