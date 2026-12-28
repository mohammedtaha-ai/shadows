//! Project standards: the library of structures, the version each project uses, and the
//! project's own additions on top.

mod diff;
mod exceptions;
mod file;
mod library;
mod model;
mod proposals;
mod shipped;
mod store;
mod validation;

use core_projects::ProjectId;
mod error;
use core_db::{CommandContext, Storage};
pub use error::StandardsError;
pub use exceptions::{ExceptionInput, ExceptionState, StructureException};
pub use library::{
    NewerVersion, ProjectStructure, Structure, StructureChange, StructureChoice, StructureCreate,
    StructureName, StructureSave, StructureSummary, StructureUser, StructureVersion, VersionRef,
};
pub use model::{
    AdditionalPart, BaseStandards, EffectiveStandards, Enforce, Held, LayerRef, LayerSpec,
    PartKind, Presence, StandardRule, StandardsAdditions, StandardsAdditionsVersion,
    StructureContent, StructureRef,
};
pub use proposals::{StructureProposal, StructureProposalStatus, StructurePropose};
use std::sync::Arc;
use store::StandardsStore;

#[derive(Clone)]
pub struct Standards {
    store: StandardsStore,
    /// Set once the shipped versions are written.
    shipped: Arc<tokio::sync::OnceCell<()>>,
}

impl Standards {
    pub fn new(storage: Arc<Storage>) -> Self {
        Self {
            store: StandardsStore::new(storage),
            shipped: Arc::default(),
        }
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
        let mut tx = self.store.storage.reader().begin().await?;
        Ok(Self::effective_in(&mut tx, project).await?)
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
