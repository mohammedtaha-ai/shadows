//! The structure a project uses beside its map: what of the map it does not have.
//!
//! Changing a project's structure changes no part. What stops fitting is said here, and the
//! person decides what to do about it.

use crate::map_rules::{MapPart, MapRules};
use crate::{Design, DesignError, PartId};
use core_projects::ProjectId;
use core_standards::{
    EffectiveStandards, ExceptionState, NewerVersion, StructureException, StructureName,
};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct ProjectStructure {
    pub structure: StructureName,
    /// The version the project uses.
    pub number: i64,
    /// The newest version of that structure.
    pub latest: i64,
    /// What moving to the newest version would change; none when the project is on it.
    #[schema(required)]
    pub newer: Option<NewerVersion>,
    /// What of the approved map, and of the project's own additions, the structure does not
    /// have. It blocks nothing and nothing was changed.
    pub does_not_fit: Vec<Misfit>,
    /// The exceptions the person granted and did not withdraw, in the order granted.
    pub exceptions: Vec<StructureException>,
}

/// A structure of the library beside one project, before the person chooses it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct StructureOption {
    pub id: String,
    pub name: String,
    pub about: String,
    /// Its newest version, the one choosing it takes.
    pub number: i64,
    /// The kinds of part it has.
    pub parts: Vec<String>,
    /// What would not fit it, as `ProjectStructure` would say it after the choice.
    pub does_not_fit: Vec<Misfit>,
}

/// One thing the project has that its structure does not, or the reverse.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum Misfit {
    /// The structure requires a kind of part the map does not hold.
    MissingKind { kind: String },
    /// A part's kind is not one of the structure's.
    UnknownKind {
        part_id: PartId,
        title: String,
        kind: String,
    },
    /// A part names a layer its kind does not have.
    UnknownLayer {
        part_id: PartId,
        title: String,
        layer: String,
    },
    /// A part has no place for a layer its kind requires.
    MissingLayer {
        part_id: PartId,
        title: String,
        layer: String,
    },
    /// A part's contract names a rule the structure does not have.
    UnknownRule {
        part_id: PartId,
        title: String,
        rule: String,
    },
    /// The project added a kind of part the structure has itself.
    RepeatedAddition { kind: String },
    /// A rule the project added is for a kind the structure does not have.
    AddedRule { rule: String, kind: String },
    /// An exception is for a layer the structure does not have, so no agent is told of it.
    UnknownException {
        exception_id: String,
        path: String,
        to_layer: String,
    },
}

impl Design {
    /// The structure the project uses, whether a newer version of it exists, and what of the
    /// approved map does not fit it.
    pub async fn project_structure(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectStructure, DesignError> {
        self.store.project_structure(project).await
    }

    /// Every structure of the library, with what of this project would not fit it.
    pub async fn structure_options(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<StructureOption>, DesignError> {
        self.store.structure_options(project).await
    }
}

impl Misfit {
    /// `mapped`: the project has an approved map. Without one nothing is missing yet.
    pub(crate) fn between(
        parts: &[MapPart<'_>],
        mapped: bool,
        waived: &[String],
        standards: &EffectiveStandards,
        exceptions: &[StructureException],
    ) -> Vec<Misfit> {
        let mut out = Vec::new();
        if mapped {
            let missing = MapRules::missing_kinds(parts, waived, standards);
            out.extend(missing.into_iter().map(|kind| Misfit::MissingKind { kind }));
        }
        let rules = MapRules::rule_ids(standards);
        for part in parts {
            Self::of_part(part, parts, &rules, standards, &mut out);
        }
        let own = |kind: &str| standards.base.parts.iter().any(|part| part.name == kind);
        for added in standards.additions.iter().map(|version| &version.content) {
            for part in added.parts.iter().filter(|part| own(&part.name)) {
                out.push(Misfit::RepeatedAddition {
                    kind: part.name.clone(),
                });
            }
            for rule in &added.rules {
                for kind in &rule.parts {
                    if !standards.kinds().any(|known| known == kind) {
                        out.push(Misfit::AddedRule {
                            rule: rule.id.clone(),
                            kind: kind.clone(),
                        });
                    }
                }
            }
        }
        for exception in exceptions {
            if exception.state == ExceptionState::Granted
                && standards.layer(&exception.to_layer).is_none()
            {
                out.push(Misfit::UnknownException {
                    exception_id: exception.id.clone(),
                    path: exception.path.clone(),
                    to_layer: exception.to_layer.clone(),
                });
            }
        }
        out
    }

    fn of_part(
        part: &MapPart<'_>,
        parts: &[MapPart<'_>],
        rules: &std::collections::BTreeSet<&str>,
        standards: &EffectiveStandards,
        out: &mut Vec<Misfit>,
    ) {
        let content = part.content;
        let (part_id, title) = (
            || PartId::from_recorded(part.key.to_owned()),
            || content.title.clone(),
        );
        let kind = content.kind.as_deref().unwrap_or_default().trim();
        if !kind.is_empty() && !standards.kinds().any(|known| known == kind) {
            // Its layers are the other structure's too: naming the part says it once.
            out.push(Misfit::UnknownKind {
                part_id: part_id(),
                title: title(),
                kind: kind.into(),
            });
        } else {
            let catalog = standards.layers(kind);
            for layer in &content.layers {
                if !catalog.iter().any(|known| known.id == layer.layer) {
                    out.push(Misfit::UnknownLayer {
                        part_id: part_id(),
                        title: title(),
                        layer: layer.layer.clone(),
                    });
                }
            }
            if !MapRules::is_grouping(part, parts) {
                for needed in catalog.iter().filter(|layer| layer.required) {
                    if !content.layers.iter().any(|layer| layer.layer == needed.id) {
                        out.push(Misfit::MissingLayer {
                            part_id: part_id(),
                            title: title(),
                            layer: needed.id.clone(),
                        });
                    }
                }
            }
        }
        for rule in &content.contract.rules {
            if !rules.contains(rule.as_str()) {
                out.push(Misfit::UnknownRule {
                    part_id: part_id(),
                    title: title(),
                    rule: rule.clone(),
                });
            }
        }
    }
}
