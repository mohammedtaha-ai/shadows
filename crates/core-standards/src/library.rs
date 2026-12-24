//! The library's values and service entry points: structures, their versions and the one a
//! project uses.

use crate::{
    Enforce, Standards, StandardsError, StructureContent, StructureRef, file, shipped, validation,
};
use core_db::CommandContext;
use core_projects::{ProjectId, Projects};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureUser {
    pub project_id: ProjectId,
    pub name: String,
    pub number: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureSummary {
    pub id: String,
    pub name: String,
    pub about: String,
    pub shipped: bool,
    pub latest: i64,
    /// How many part kinds and layers its latest version has.
    pub parts: usize,
    pub layers: usize,
    pub used_by: Vec<StructureUser>,
    pub archived: bool,
    /// The structure it was copied from. A project whose work has begun may move only to a copy
    /// of its own.
    pub made_from: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureVersion {
    pub number: i64,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Structure {
    pub id: String,
    pub name: String,
    pub about: String,
    pub shipped: bool,
    pub archived: bool,
    /// Oldest first.
    pub versions: Vec<StructureVersion>,
    /// The version `content` is.
    pub number: i64,
    pub content: StructureContent,
    /// The structure version this one was written from.
    #[schema(required = true)]
    pub made_from: Option<StructureRef>,
}

/// One version of one structure, as a request names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, schemars::JsonSchema)]
pub struct VersionRef {
    pub id: String,
    pub number: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StructureCreate {
    pub name: String,
    #[serde(default)]
    pub about: String,
    pub content: StructureContent,
    #[serde(default)]
    pub from: Option<VersionRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StructureSave {
    pub expected_latest: i64,
    #[serde(default)]
    pub note: String,
    pub content: StructureContent,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct StructureChange {
    pub name: Option<String>,
    pub about: Option<String>,
    pub archived: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureName {
    pub id: String,
    pub name: String,
}

/// A later version of the structure a project uses, and what differs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewerVersion {
    pub number: i64,
    pub changes: Vec<String>,
}

/// The structure a project uses, and how strictly it is held to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProjectStructure {
    pub structure: StructureName,
    pub number: i64,
    pub latest: i64,
    #[schema(required = true)]
    pub newer: Option<NewerVersion>,
    pub enforce: Enforce,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StructureChoice {
    pub structure_id: String,
    pub number: i64,
    pub enforce: Enforce,
}

/// Checks a content a person or an agent wrote, once it is spelled one way.
pub(crate) fn checked(mut content: StructureContent) -> Result<StructureContent, StandardsError> {
    content.normalise();
    content.check().map_err(StandardsError::Invalid)?;
    Ok(content)
}

impl Standards {
    /// Writes the shipped versions this database does not have yet. The daemon calls it as it
    /// starts, so a project keeps the Full it had before a newer one came; every method here
    /// that reads the library calls it too, and it does its work once.
    pub async fn ship(&self) -> Result<(), StandardsError> {
        self.shipped
            .get_or_try_init(|| self.store.ship(shipped::all()))
            .await?;
        Ok(())
    }

    /// Every structure: the shipped ones first, then the person's, oldest first.
    pub async fn structures(&self) -> Result<Vec<StructureSummary>, StandardsError> {
        self.ship().await?;
        let projects = Projects::new(self.store.storage.clone())
            .list()
            .await
            .map_err(|error| core_db::StorageError::Unavailable(error.to_string()))?;
        let names = projects
            .into_iter()
            .filter(|project| !project.assistant)
            .map(|project| (project.id, project.name))
            .collect();
        self.store.structures(names).await
    }

    /// One structure at one version, its latest when none is named.
    pub async fn structure(
        &self,
        id: &str,
        number: Option<i64>,
    ) -> Result<Structure, StandardsError> {
        self.ship().await?;
        self.store.structure(id, number).await
    }

    pub async fn create_structure(
        &self,
        command_id: String,
        mut new: StructureCreate,
    ) -> Result<Structure, StandardsError> {
        self.ship().await?;
        let ctx = CommandContext::user(command_id, "StructureCreate", json!(new));
        new.name = validation::name(&new.name).map_err(StandardsError::Invalid)?;
        new.about = validation::about(&new.about).map_err(StandardsError::Invalid)?;
        new.content = checked(new.content)?;
        self.store.create(ctx, new).await
    }

    /// A new version of the person's structure. A shipped one is not changed: its copy, with
    /// the change, joins the library, and that copy is what this answers.
    pub async fn save_structure_version(
        &self,
        command_id: String,
        id: &str,
        mut save: StructureSave,
    ) -> Result<Structure, StandardsError> {
        self.ship().await?;
        let ctx = CommandContext::user(
            command_id,
            "StructureVersionSave",
            json!({"id": id, "save": save}),
        );
        save.note = validation::about(&save.note).map_err(StandardsError::Invalid)?;
        save.content = checked(save.content)?;
        self.store.save_version(ctx, id.to_owned(), save).await
    }

    pub async fn change_structure(
        &self,
        command_id: String,
        id: &str,
        mut change: StructureChange,
    ) -> Result<Structure, StandardsError> {
        self.ship().await?;
        let ctx = CommandContext::user(
            command_id,
            "StructureChange",
            json!({"id": id, "change": change}),
        );
        if let Some(name) = &mut change.name {
            *name = validation::name(name).map_err(StandardsError::Invalid)?;
        }
        if let Some(about) = &mut change.about {
            *about = validation::about(about).map_err(StandardsError::Invalid)?;
        }
        self.store.change(ctx, id.to_owned(), change).await
    }

    /// One version as a file: its name and its YAML.
    pub async fn export_structure(
        &self,
        id: &str,
        number: Option<i64>,
    ) -> Result<(String, String), StandardsError> {
        let structure = self.structure(id, number).await?;
        let yaml = file::export(&structure.name, &structure.about, &structure.content)
            .map_err(StandardsError::Invalid)?;
        Ok((structure.name, yaml))
    }

    /// Adds a file's structure to the library, under a free name when its own is taken.
    pub async fn import_structure(
        &self,
        command_id: String,
        yaml: &str,
    ) -> Result<Structure, StandardsError> {
        self.ship().await?;
        let ctx = CommandContext::user(command_id, "StructureImport", json!({"yaml": yaml}));
        let imported = file::import(yaml).map_err(StandardsError::Invalid)?;
        let new = StructureCreate {
            name: validation::name(&imported.name).map_err(StandardsError::Invalid)?,
            about: validation::about(&imported.about).map_err(StandardsError::Invalid)?,
            content: checked(imported.content)?,
            from: None,
        };
        self.store.import(ctx, new).await
    }

    pub async fn project_structure(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectStructure, StandardsError> {
        self.ship().await?;
        self.store.project_structure(project).await
    }

    /// Chooses a project's structure version, or how strictly it is held. A structure is chosen
    /// at the start: once the project is `settled` (`Runs::structure_settled`), only versions of its own structure, and
    /// structures made from it, are taken.
    pub async fn choose_structure(
        &self,
        command_id: String,
        project: &ProjectId,
        choice: StructureChoice,
        settled: bool,
    ) -> Result<ProjectStructure, StandardsError> {
        self.ship().await?;
        let ctx = CommandContext::user(
            command_id,
            "ProjectStructureChoose",
            json!({"project": project, "choice": choice}),
        );
        self.store
            .choose(ctx, project.clone(), choice, settled)
            .await
    }
}
