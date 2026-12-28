//! The standards values exposed to callers.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// How a part kind's presence is decided.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    #[default]
    Required,
    Waivable,
    Optional,
}

/// A kind of design element that needs a home: the part that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(ToSchema, JsonSchema)]
pub enum Held {
    Table,
    Screen,
}

impl Held {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::Screen => "screen",
        }
    }
}

/// A layer another layer may depend on. No kind means the same part.
/// It is read from `{part_kind, layer}` or from its short form, `layer` or `kind.layer`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(try_from = "LayerRefForm")]
pub struct LayerRef {
    #[schema(required = true)]
    pub part_kind: Option<String>,
    pub layer: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum LayerRefForm {
    Short(String),
    Long {
        #[serde(default)]
        part_kind: Option<String>,
        layer: String,
    },
}

impl LayerRef {
    pub(crate) fn short(text: String) -> Result<Self, String> {
        LayerRefForm::Short(text).try_into()
    }
}

impl TryFrom<LayerRefForm> for LayerRef {
    type Error = String;

    fn try_from(form: LayerRefForm) -> Result<Self, String> {
        match form {
            LayerRefForm::Long { part_kind, layer } => Ok(Self { part_kind, layer }),
            LayerRefForm::Short(text) => match text.split('.').collect::<Vec<_>>()[..] {
                [layer] => Ok(Self {
                    part_kind: None,
                    layer: layer.into(),
                }),
                [kind, layer] => Ok(Self {
                    part_kind: Some(kind.into()),
                    layer: layer.into(),
                }),
                _ => Err(format!(
                    "may_use \"{text}\": write a layer of this part, or kind.layer"
                )),
            },
        }
    }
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct LayerSpec {
    /// Lowercase letters, digits, - and _.
    pub id: String,
    /// What the code in it does, and what does not belong there.
    pub role: String,
    /// true when every part of this kind needs a place for it, or a reason it has none.
    #[serde(default = "yes")]
    #[schema(required = true)]
    pub required: bool,
    /// The layers its code may import: a layer of the same part, or `kind.layer`.
    #[serde(default)]
    #[schema(required = true)]
    #[schemars(with = "Vec<String>")]
    pub may_use: Vec<LayerRef>,
}

fn yes() -> bool {
    true
}

/// One part kind, the layers it owns and how it may be absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct PartKind {
    /// Lowercase letters, digits, - and _.
    pub name: String,
    pub owns: String,
    /// required: every project has one. waivable: it may be left out with a reason.
    /// optional: nothing asks for it.
    #[serde(default)]
    #[schema(required = true)]
    pub presence: Presence,
    /// The design elements that live in a part of this kind.
    #[serde(default)]
    #[schema(required = true)]
    pub holds: Vec<Held>,
    /// Says on purpose that this kind has no layers.
    #[serde(default)]
    #[schema(required = true)]
    pub layerless: bool,
    #[serde(default)]
    #[schema(required = true)]
    pub layers: Vec<LayerSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct StandardRule {
    pub id: String,
    pub text: String,
    /// The part kinds it is about; empty for all of them.
    #[serde(default)]
    #[schema(required = true)]
    pub parts: Vec<String>,
}

/// What one version of a structure says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureContent {
    pub parts: Vec<PartKind>,
    pub rules: Vec<StandardRule>,
}

/// One version of one structure, as a person names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureRef {
    pub id: String,
    pub name: String,
    pub number: i64,
}

/// The structure version a project uses. `version` is unique across every structure, so one
/// integer records what a turn or a card was made under; `structure` says which it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BaseStandards {
    pub version: i64,
    pub structure: StructureRef,
    pub parts: Vec<PartKind>,
    pub rules: Vec<StandardRule>,
}

/// What Shadows does when an attempt breaks the layers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Enforce {
    #[default]
    Refuse,
    Warn,
}

impl Enforce {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Refuse => "refuse",
            Self::Warn => "warn",
        }
    }

    pub(crate) fn from_stored(text: &str) -> Self {
        if text == "warn" {
            Self::Warn
        } else {
            Self::Refuse
        }
    }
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct EffectiveStandards {
    pub base: BaseStandards,
    pub additions: Option<StandardsAdditionsVersion>,
}

impl EffectiveStandards {
    /// Base parts followed by added parts, in declared order.
    /// An optional kind is not mandatory.
    pub fn mandatory_parts(&self) -> Vec<&str> {
        self.base
            .parts
            .iter()
            .filter(|p| p.presence != Presence::Optional)
            .map(|p| p.name.as_str())
            .chain(self.added_parts().map(|p| p.name.as_str()))
            .collect()
    }

    /// The project's own parts. One the structure names too is the structure's: a project can
    /// move to a structure that has the part it once added.
    fn added_parts(&self) -> impl Iterator<Item = &AdditionalPart> {
        self.additions
            .iter()
            .flat_map(|a| &a.content.parts)
            .filter(|added| !self.base.parts.iter().any(|p| p.name == added.name))
    }

    pub fn knows_kind(&self, kind: &str) -> bool {
        self.base.parts.iter().any(|p| p.name == kind) || self.added_parts().any(|p| p.name == kind)
    }

    /// The catalog layers of one kind. An added or unknown kind has none.
    pub fn layers(&self, kind: &str) -> &[LayerSpec] {
        match self.base.parts.iter().find(|p| p.name == kind) {
            Some(part) => &part.layers,
            None => &[],
        }
    }

    /// The part kinds that hold this kind of element. None means the structure gives it no
    /// home, so it needs none.
    pub fn holders(&self, held: Held) -> Vec<&str> {
        self.base
            .parts
            .iter()
            .filter(|p| p.holds.contains(&held))
            .map(|p| p.name.as_str())
            .collect()
    }
}
