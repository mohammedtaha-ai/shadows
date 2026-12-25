//! The project's structure and its map, read in one snapshot.
use super::DesignStore;
use super::map_versions::MapVersionsRows;
use crate::structure::{Misfit, ProjectStructure};
use crate::{DesignError, ProjectId};
use core_standards::Standards;

impl DesignStore {
    pub(crate) async fn project_structure(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectStructure, DesignError> {
        let mut tx = self.storage.reader().begin().await?;
        let choice = Standards::choice_in(&mut tx, project).await?;
        let standards = Standards::effective_in(&mut tx, project).await?;
        let rows = MapVersionsRows::rows(&mut tx, project).await?;
        let contents = MapVersionsRows::contents(&rows)?;
        let waived = MapVersionsRows::waived(&mut tx, project).await?;
        let map: Option<i64> =
            sqlx::query_scalar("SELECT map_revision FROM design_workspace WHERE project_id=?")
                .bind(project.as_str())
                .fetch_optional(&mut *tx)
                .await?;
        let exceptions = Standards::exceptions_in(&mut tx, project).await?;
        tx.commit().await?;
        let parts = MapVersionsRows::views(&rows, &contents);
        let mapped = map.unwrap_or(0) > 0;
        Ok(ProjectStructure {
            structure: choice.structure,
            number: choice.number,
            latest: choice.latest,
            newer: choice.newer,
            does_not_fit: Misfit::between(&parts, mapped, &waived, &standards, &exceptions),
            exceptions,
        })
    }
}
