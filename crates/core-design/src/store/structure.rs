//! The project's structure and its map, read in one snapshot.
use super::DesignStore;
use super::map_versions::{MapRow, MapVersionsRows};
use crate::structure::{Misfit, ProjectStructure, StructureOption};
use crate::{DesignError, PartContent, ProjectId, StorageError};
use core_standards::{EffectiveStandards, Standards, StructureException};
use sqlx::SqliteConnection;

/// What of a project a structure is held against.
struct Held {
    rows: Vec<MapRow>,
    contents: Vec<PartContent>,
    waived: Vec<String>,
    mapped: bool,
    exceptions: Vec<StructureException>,
}

impl Held {
    async fn load(conn: &mut SqliteConnection, project: &ProjectId) -> Result<Self, StorageError> {
        let rows = MapVersionsRows::rows(conn, project).await?;
        let contents = MapVersionsRows::contents(&rows)?;
        let waived = MapVersionsRows::waived(conn, project).await?;
        let map: Option<i64> =
            sqlx::query_scalar("SELECT map_revision FROM design_workspace WHERE project_id=?")
                .bind(project.as_str())
                .fetch_optional(&mut *conn)
                .await?;
        Ok(Self {
            rows,
            contents,
            waived,
            mapped: map.unwrap_or(0) > 0,
            exceptions: Standards::exceptions_in(conn, project).await?,
        })
    }

    fn against(&self, standards: &EffectiveStandards) -> Vec<Misfit> {
        let parts = MapVersionsRows::views(&self.rows, &self.contents);
        Misfit::between(
            &parts,
            self.mapped,
            &self.waived,
            standards,
            &self.exceptions,
        )
    }
}

impl DesignStore {
    pub(crate) async fn project_structure(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectStructure, DesignError> {
        let mut tx = self.storage.reader().begin().await?;
        let choice = Standards::choice_in(&mut tx, project).await?;
        let standards = Standards::effective_in(&mut tx, project).await?;
        let held = Held::load(&mut tx, project).await?;
        tx.commit().await?;
        Ok(ProjectStructure {
            structure: choice.structure,
            number: choice.number,
            latest: choice.latest,
            newer: choice.newer,
            does_not_fit: held.against(&standards),
            exceptions: held.exceptions,
        })
    }

    pub(crate) async fn structure_options(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<StructureOption>, DesignError> {
        let mut tx = self.storage.reader().begin().await?;
        let offered = Standards::offered_in(&mut tx, project).await?;
        let held = Held::load(&mut tx, project).await?;
        tx.commit().await?;
        Ok(offered
            .into_iter()
            .map(|offer| StructureOption {
                does_not_fit: held.against(&offer.standards),
                parts: (offer.standards.base.parts.iter())
                    .map(|part| part.name.clone())
                    .collect(),
                id: offer.standards.structure.id,
                name: offer.standards.structure.name,
                about: offer.about,
                number: offer.standards.base.version,
            })
            .collect())
    }
}
