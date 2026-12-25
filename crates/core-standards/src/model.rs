//! The standards values exposed to callers.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// How a part kind's presence is decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    Required,
    Waivable,
    Optional,
}

/// A layer another layer may depend on. No kind means the same part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct LayerRef {
    pub part_kind: Option<String>,
    pub layer: String,
}

impl std::fmt::Display for LayerRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.part_kind {
            Some(kind) => write!(f, "{kind}.{}", self.layer),
            None => f.write_str(&self.layer),
        }
    }
}

/// One role inside a part kind, from the catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct LayerSpec {
    pub id: String,
    pub role: String,
    pub required: bool,
    pub may_use: Vec<LayerRef>,
}

/// One part kind, the layers it owns and how it may be absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PartKind {
    pub name: String,
    pub owns: String,
    pub presence: Presence,
    pub layers: Vec<LayerSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StandardRule {
    pub id: String,
    pub text: String,
    pub parts: Vec<String>,
}

/// One version of a structure: its part kinds, their layers and the rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BaseStandards {
    pub version: i64,
    pub parts: Vec<PartKind>,
    pub rules: Vec<StandardRule>,
}

/// What a version of a structure holds, without its number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureContent {
    pub parts: Vec<PartKind>,
    pub rules: Vec<StandardRule>,
}

/// One version of one structure. A number alone does not say which: every structure counts
/// its own versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureVersion {
    pub id: String,
    pub number: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureName {
    pub id: String,
    pub name: String,
}

/// A structure in the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct StructureEntry {
    pub id: String,
    pub name: String,
    pub about: String,
    /// The number of its newest version.
    pub latest: i64,
    /// How many part kinds its newest version has.
    pub parts: usize,
    /// How many layers those kinds have together.
    pub layers: usize,
    /// The projects that use it, each with the version it uses.
    pub used_by: Vec<StructureUser>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct StructureUser {
    pub project_id: core_projects::ProjectId,
    pub name: String,
    pub number: i64,
}

/// A structure opened at one version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Structure {
    pub id: String,
    pub name: String,
    pub about: String,
    /// Every version kept, newest first.
    pub versions: Vec<StructureVersionNote>,
    /// The version `content` holds.
    pub number: i64,
    pub content: StructureContent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct StructureVersionNote {
    pub number: i64,
    pub note: String,
    pub created_at: String,
}

/// The structure a project uses, and whether a newer version of it exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureChoice {
    pub structure: StructureName,
    pub number: i64,
    pub latest: i64,
    pub newer: Option<NewerVersion>,
}

/// A structure at its newest version, as a project would be held to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedStructure {
    pub about: String,
    pub standards: EffectiveStandards,
}

/// The newest version of a structure, and what it changes for a project on an older one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct NewerVersion {
    pub number: i64,
    pub changes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
pub struct AdditionalPart {
    pub name: String,
    pub owns: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
pub struct StandardsAdditions {
    pub rules: Vec<StandardRule>,
    pub parts: Vec<AdditionalPart>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StandardsAdditionsVersion {
    #[serde(skip)]
    pub id: String,
    pub number: i64,
    pub content: StandardsAdditions,
    pub created_at: String,
}

/// What a project is held to: its structure, with its own additions on top.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct EffectiveStandards {
    pub structure: StructureName,
    pub base: BaseStandards,
    pub additions: Option<StandardsAdditionsVersion>,
    /// The exceptions that hold, for the agents. The person reads all of them, the ended ones
    /// too, with the project's structure.
    #[serde(skip)]
    pub exceptions: Vec<crate::StructureException>,
}

/// What a turn's session was told to work by: enough to read it again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StandardsPin {
    /// None on a turn from before Shadows kept it.
    pub version: Option<StructureVersion>,
    /// The id of the additions version.
    pub additions: Option<String>,
    /// The ids of the exceptions.
    pub exceptions: Vec<String>,
}

impl EffectiveStandards {
    pub fn pin(&self) -> StandardsPin {
        StandardsPin {
            version: Some(self.version()),
            additions: self.additions.as_ref().map(|version| version.id.clone()),
            exceptions: (self.exceptions.iter())
                .map(|exception| exception.id.clone())
                .collect(),
        }
    }

    /// The layer `name` stands for, written `part.layer`; none when the structure lacks it.
    pub fn layer(&self, name: &str) -> Option<LayerRef> {
        let (kind, id) = name.split_once('.')?;
        let layer = self.layers(kind).iter().find(|layer| layer.id == id)?;
        Some(LayerRef {
            part_kind: Some(kind.into()),
            layer: layer.id.clone(),
        })
    }

    /// The structure and the version these standards hold.
    pub fn version(&self) -> StructureVersion {
        StructureVersion {
            id: self.structure.id.clone(),
            number: self.base.version,
        }
    }

    /// Base parts followed by added parts, in declared order.
    /// An optional kind is not mandatory.
    pub fn mandatory_parts(&self) -> Vec<&str> {
        let mut names: Vec<_> = self
            .base
            .parts
            .iter()
            .filter(|p| p.presence != Presence::Optional)
            .map(|p| p.name.as_str())
            .collect();
        for part in self.additions.iter().flat_map(|a| &a.content.parts) {
            // A project that changed its structure can have added a part the new one has too.
            if !names.contains(&part.name.as_str()) {
                names.push(&part.name);
            }
        }
        names
    }

    /// The mandatory kinds a map must hold once the person waived `waived`. A waiver from
    /// another structure does not excuse a kind this one requires.
    pub fn required_parts(&self, waived: &[String]) -> Vec<&str> {
        let excused = |kind: &str| {
            waived.iter().any(|name| name == kind)
                && (self.base.parts.iter())
                    .any(|part| part.name == kind && part.presence == Presence::Waivable)
        };
        let mut kinds = self.mandatory_parts();
        kinds.retain(|kind| !excused(kind));
        kinds
    }

    /// The catalog layers of one kind. An added or unknown kind has none.
    pub fn layers(&self, kind: &str) -> &[LayerSpec] {
        match self.base.parts.iter().find(|p| p.name == kind) {
            Some(part) => &part.layers,
            None => &[],
        }
    }

    /// The kinds a part can have: the structure's, then the ones the project added.
    pub fn kinds(&self) -> impl Iterator<Item = &str> {
        let added = self.additions.iter().flat_map(|a| &a.content.parts);
        (self.base.parts.iter().map(|part| part.name.as_str()))
            .chain(added.map(|part| part.name.as_str()))
    }
}
