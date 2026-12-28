//! Assemble a proposed map against current parts without writing.
use super::map_versions::MapRow;
use super::map_versions::MapVersionsRows;
use crate::{Finding, MapAction, MapPropose, map_rules};
use crate::{PartContent, ProjectId, StorageError, VisionContent};
use core_standards::{EffectiveStandards, Presence, Standards};

impl MapProposalShapeRows {
    pub(super) fn complete(vision: &VisionContent) -> Result<(), crate::DesignError> {
        let stage = crate::stage::StageRules::compute(vision, &[], &[]);
        if matches!(stage.stage, crate::Stage::Idea | crate::Stage::Vision) {
            let missing = if stage.stage == crate::Stage::Idea {
                "purpose, users, goals, boundaries, technical_direction".into()
            } else {
                stage.missing.join(", ")
            };
            return Err(crate::DesignError::StageBlocked(format!(
                "vision incomplete: {missing}"
            )));
        }
        Ok(())
    }
}

impl MapProposalShapeRows {
    pub(super) fn validate_args(
        args: &MapPropose,
        standards: &EffectiveStandards,
    ) -> Result<Vec<Finding>, crate::DesignError> {
        let bad = |s: &str| crate::DesignError::InvalidCommand(s.into());
        if args.parts.is_empty() || (args.action != MapAction::First && args.parts.len() != 1) {
            return Err(bad("first needs parts; add/change needs exactly one part"));
        }
        if (args.action == MapAction::Change) != args.part_id.is_some() {
            return Err(bad("only a change names part_id"));
        }
        if args
            .part_id
            .as_ref()
            .is_some_and(|id| uuid::Uuid::parse_str(id.as_str()).is_err())
        {
            return Err(bad("part_id must be a UUID"));
        }
        let mut findings = Vec::new();
        let mut waivers = std::collections::BTreeSet::new();
        let allowed: Vec<_> = standards
            .base
            .parts
            .iter()
            .filter(|kind| kind.presence == Presence::Waivable)
            .map(|kind| kind.name.clone())
            .collect();
        let message = "a first-map waiver needs a unique waivable kind and a reason";
        for (i, waiver) in args.waivers.iter().enumerate() {
            if args.action != MapAction::First {
                findings.push(Finding::new(
                    "invalid_waiver",
                    format!("waivers[{i}]"),
                    message,
                ));
                continue;
            }
            if !waivers.insert(&waiver.part) || !allowed.contains(&waiver.part) {
                let mut finding =
                    Finding::new("invalid_waiver", format!("waivers[{i}].part"), message);
                finding.allowed.clone_from(&allowed);
                findings.push(finding);
            }
            if waiver.reason.trim().is_empty() {
                findings.push(Finding::new(
                    "invalid_waiver",
                    format!("waivers[{i}].reason"),
                    message,
                ));
            }
        }
        for part in &args.parts {
            match args.action {
                MapAction::First
                    if part.parent.is_some()
                        || part.key.is_empty()
                        || !part
                            .key
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
                {
                    return Err(bad("first-map parts need slug keys and parent_key only"));
                }
                MapAction::Add if part.parent_key.is_some() => {
                    return Err(bad("an add names an existing parent, not parent_key"));
                }
                MapAction::Change if part.parent_key.is_some() => {
                    return Err(bad("a change names parent, not parent_key"));
                }
                _ => {}
            }
        }
        Ok(findings)
    }
}

impl MapProposalShapeRows {
    pub(super) fn result(args: &MapPropose, old: &[MapRow]) -> Result<Vec<MapRow>, StorageError> {
        let mut rows = old
            .iter()
            .map(|r| MapRow {
                id: r.id.clone(),
                parent_id: r.parent_id.clone(),
                revision: r.revision,
                ordinal: r.ordinal,
                content_json: r.content_json.clone(),
                served_revisions: r.served_revisions.clone(),
            })
            .collect::<Vec<_>>();
        if args.action == MapAction::First {
            rows.clear();
        }
        for (n, p) in args.parts.iter().enumerate() {
            match args.action {
                MapAction::Change => {
                    let id = args.part_id.as_ref().expect("validated change");
                    Self::require_parent(&rows, id.as_str(), p.parent.as_ref())?;
                    let row = rows
                        .iter_mut()
                        .find(|r| r.id == id.as_str())
                        .ok_or(StorageError::NotFound("part"))?;
                    row.content_json = serde_json::to_string(&p.content)?;
                    row.parent_id = p.parent.as_ref().map(ToString::to_string);
                }
                MapAction::First | MapAction::Add => rows.push(MapRow {
                    id: if args.action == MapAction::First {
                        p.key.clone()
                    } else {
                        "new-part".into()
                    },
                    parent_id: if args.action == MapAction::First {
                        p.parent_key.clone()
                    } else {
                        p.parent.as_ref().map(ToString::to_string)
                    },
                    ordinal: n as i64,
                    revision: 1,
                    content_json: serde_json::to_string(&p.content)?,
                    served_revisions: "{}".into(),
                }),
            }
        }
        Ok(rows)
    }
}

impl MapProposalShapeRows {
    /// A moved part's parent must be a part of this project that is neither
    /// the part itself nor inside it.
    fn require_parent(
        rows: &[MapRow],
        id: &str,
        parent: Option<&crate::PartId>,
    ) -> Result<(), StorageError> {
        let mut next = parent.map(|p| p.as_str());
        let mut steps = 0;
        while let Some(current) = next {
            if current == id {
                return Err(StorageError::Constraint(
                    "a part cannot move under itself or its own descendant".into(),
                ));
            }
            let row = rows
                .iter()
                .find(|r| r.id == current)
                .ok_or(StorageError::Constraint(
                    "the parent is not a part of this project".into(),
                ))?;
            next = row.parent_id.as_deref();
            steps += 1;
            if steps > rows.len() {
                return Err(StorageError::Constraint("part containment cycle".into()));
            }
        }
        Ok(())
    }

    pub(super) fn old_parent(args: &MapPropose, rows: &[MapRow]) -> Option<crate::PartId> {
        let id = args.part_id.as_ref()?;
        rows.iter()
            .find(|r| r.id == id.as_str())
            .and_then(|r| r.parent_id.clone())
            .map(crate::PartId::from_stored)
    }

    pub(super) fn written(args: &MapPropose) -> Vec<&str> {
        match args.action {
            MapAction::First => args.parts.iter().map(|p| p.key.as_str()).collect(),
            MapAction::Add => vec!["new-part"],
            MapAction::Change => vec![args.part_id.as_ref().expect("validated change").as_str()],
        }
    }
}

impl MapProposalShapeRows {
    pub(super) fn check(
        args: &MapPropose,
        rows: &[MapRow],
        old: &[MapRow],
        vision: &VisionContent,
        standards: &EffectiveStandards,
    ) -> Result<(), crate::DesignError> {
        let c = MapVersionsRows::contents(rows)?;
        let old_contents = MapVersionsRows::contents(old)?;
        map_rules::MapRules::check_change(
            &MapVersionsRows::views(old, &old_contents),
            &MapVersionsRows::views(rows, &c),
            &MapProposalShapeRows::written(args),
            vision,
            standards,
        )
        .map_err(|mut refusal| {
            let written = Self::written(args);
            for finding in &mut refusal.findings {
                let Some((index, field)) = finding
                    .path
                    .strip_prefix("parts[")
                    .and_then(|path| path.split_once("]."))
                else {
                    continue;
                };
                let index: usize = index.parse().expect("a map finding names a row index");
                let id = rows[index].id.as_str();
                let prefix = match args.action {
                    MapAction::First => format!("parts[{index}]"),
                    _ if written.contains(&id) => "parts[0]".into(),
                    _ => format!("map.{id}"),
                };
                let field = if field == "parent" && args.action == MapAction::First {
                    "parent_key"
                } else {
                    field
                };
                finding.path = format!("{prefix}.{field}");
            }
            crate::DesignError::MapRefused(refusal)
        })
    }
}

impl MapProposalShapeRows {
    /// Checks the approval requirements on the same candidate that passed shape validation.
    pub(super) async fn approvable_in(
        conn: &mut sqlx::SqliteConnection,
        project: &ProjectId,
        args: &MapPropose,
        vision: &VisionContent,
        standards: &EffectiveStandards,
        old: &[MapRow],
        candidate: &[MapRow],
    ) -> Result<Vec<crate::Finding>, StorageError> {
        let first = args.action == MapAction::First;
        let waived = if first {
            args.waivers
                .iter()
                .map(|waiver| waiver.part.clone())
                .collect()
        } else {
            MapVersionsRows::waived(conn, project).await?
        };
        let contents = MapVersionsRows::contents(candidate)?;
        let parts = MapVersionsRows::views(candidate, &contents);
        let mut missing = map_rules::MapRules::missing_kinds(&parts, &waived, standards);
        if !first {
            let old_contents = MapVersionsRows::contents(old)?;
            let old_parts = MapVersionsRows::views(old, &old_contents);
            let old_missing = map_rules::MapRules::missing_kinds(&old_parts, &waived, standards);
            missing.retain(|kind| !old_missing.contains(kind));
        }
        let mut findings = Vec::new();
        if !missing.is_empty() {
            let mut finding = crate::Finding::new(
                "missing_kind",
                "parts",
                format!("missing part: {}", missing.join(", ")),
            );
            finding.allowed = standards
                .base
                .parts
                .iter()
                .filter(|kind| kind.presence == Presence::Waivable)
                .map(|kind| kind.name.clone())
                .collect();
            findings.push(finding);
        }
        if first {
            let unserved = map_rules::MapRules::unserved_goals(&parts, vision);
            if !unserved.is_empty() {
                findings.push(crate::Finding::new(
                    "unserved_goal",
                    "parts",
                    format!("unserved goals: {}", unserved.join(", ")),
                ));
            }
            if !old.is_empty() {
                findings.push(crate::Finding::new(
                    "legacy_parts",
                    "parts",
                    "existing legacy parts need explicit adoption before a first map",
                ));
            }
        }
        Ok(findings)
    }
}

impl MapProposalShapeRows {
    pub(super) async fn pinned(
        conn: &mut sqlx::SqliteConnection,
        p: &ProjectId,
        turn: &crate::OperationId,
    ) -> Result<EffectiveStandards, StorageError> {
        let (base, id) = core_harness::Harness::pinned_standards_in(conn, turn.as_str()).await?;
        Ok(EffectiveStandards {
            base: Standards::version_in(conn, base).await?,
            additions: match id {
                None => None,
                Some(id) => Some(Standards::load_version_in(conn, p, &id).await?),
            },
        })
    }
}

impl MapProposalShapeRows {
    pub(super) fn old_content(
        args: &MapPropose,
        rows: &[MapRow],
    ) -> Result<Option<PartContent>, StorageError> {
        args.part_id
            .as_ref()
            .map(|id| {
                rows.iter()
                    .find(|r| r.id == id.as_str())
                    .ok_or(StorageError::NotFound("part"))
                    .and_then(|r| serde_json::from_str(&r.content_json).map_err(Into::into))
            })
            .transpose()
    }
}

pub(crate) struct MapProposalShapeRows;
