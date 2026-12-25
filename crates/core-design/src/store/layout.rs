//! One-snapshot reads of accepted map parts and effective standards.
use super::map_versions::MapVersionsRows;
use crate::map_rules::MapRules;
use crate::{
    Design, DesignError, LayoutException, LayoutLayer, LayoutPart, PartId, ProjectLayout, RuleText,
};
use core_projects::ProjectId;
use sqlx::SqliteConnection;

impl Design {
    pub async fn layout(&self, project: &ProjectId) -> Result<ProjectLayout, DesignError> {
        let mut tx = self.store.storage.reader().begin().await?;
        let layout = Self::layout_in(&mut tx, project).await?;
        tx.commit().await?;
        Ok(layout)
    }

    pub async fn layout_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<ProjectLayout, DesignError> {
        core_projects::Projects::require_live_in(conn, project).await?;
        let map_revision =
            sqlx::query_scalar("SELECT map_revision FROM design_workspace WHERE project_id=?")
                .bind(project.as_str())
                .fetch_optional(&mut *conn)
                .await?
                .unwrap_or(0);
        let rows = MapVersionsRows::rows(conn, project).await?;
        let contents = MapVersionsRows::contents(&rows)?;
        let views = MapVersionsRows::views(&rows, &contents);
        let effective = core_standards::Standards::effective_in(conn, project).await?;
        let mut parts = Vec::new();
        for (row, view) in rows.iter().zip(&views) {
            let content = view.content;
            let kind = content.kind.as_deref().unwrap_or_default().trim();
            let catalog = effective.layers(kind);
            let mut layers = Vec::new();
            for layer in &content.layers {
                // A map approved under another structure keeps its layers and their places, so
                // its files still have an owner; what a missing layer may use is not known.
                let spec = catalog.iter().find(|s| s.id == layer.layer);
                layers.push(LayoutLayer {
                    id: layer.layer.clone(),
                    role: spec.map_or_else(
                        || {
                            format!(
                                "not a layer of a {kind} part in the project's structure, {}",
                                effective.structure.name
                            )
                        },
                        |spec| spec.role.clone(),
                    ),
                    place: (!layer.place.is_empty()).then(|| layer.place.clone()),
                    not_used: layer.not_used.clone(),
                    may_use: spec.map_or_else(Vec::new, |spec| spec.may_use.clone()),
                });
            }
            let rules = effective
                .base
                .rules
                .iter()
                .chain(effective.additions.iter().flat_map(|a| &a.content.rules))
                .filter(|r| r.parts.is_empty() || r.parts.iter().any(|p| p == kind))
                .map(|r| RuleText {
                    id: r.id.clone(),
                    text: r.text.clone(),
                })
                .collect();
            parts.push(LayoutPart {
                id: PartId::from_recorded(row.id.clone()),
                parent: row.parent_id.clone().map(PartId::from_recorded),
                title: content.title.clone(),
                kind: content.kind.clone(),
                folder: content.folder.clone(),
                grouping: MapRules::is_grouping(view, &views),
                layers,
                rules,
            });
        }
        let exceptions = (effective.exceptions.iter())
            .map(|exception| LayoutException {
                path: exception.path.clone(),
                to_layer: exception.to_layer.clone(),
                reason: exception.reason.clone(),
                ends: exception.ends.clone(),
            })
            .collect();
        Ok(ProjectLayout {
            exceptions,
            map_revision,
            kinds: effective.kinds().map(str::to_owned).collect(),
            structure: effective.structure.id,
            standards_base: effective.base.version,
            standards_additions: effective.additions.map(|a| a.number),
            parts,
        })
    }
}
