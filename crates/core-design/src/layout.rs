//! Accepted layout values and project-relative path ownership.
use crate::PartId;
use core_standards::{Held, LayerRef, StructureContent};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectLayout {
    pub map_revision: i64,
    pub standards_base: i64,
    pub standards_additions: Option<i64>,
    /// The elements some part kind of the structure holds; another kind needs no home.
    pub held: Vec<Held>,
    pub parts: Vec<LayoutPart>,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LayoutPart {
    pub id: PartId,
    pub parent: Option<PartId>,
    pub title: String,
    pub kind: Option<String>,
    pub folder: String,
    pub grouping: bool,
    /// The design elements this part's kind holds; absent from task briefs saved before it.
    #[serde(default)]
    #[schema(required = true)]
    pub holds: Vec<Held>,
    pub layers: Vec<LayoutLayer>,
    pub rules: Vec<RuleText>,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LayoutLayer {
    pub id: String,
    pub role: String,
    pub place: Option<String>,
    pub not_used: Option<String>,
    pub may_use: Vec<LayerRef>,
    /// The project's structure has no such layer: the map kept it from the one it moved from.
    /// Its files are judged by nobody until the map is corrected. A brief saved before this was
    /// asked does not say it.
    #[serde(default)]
    #[schema(required = true)]
    pub foreign: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RuleText {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub enum OwnedVia {
    Folder,
    Layer(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathOwner {
    pub part: PartId,
    pub via: OwnedVia,
}

/// One layer of the structure, named by its part kind: `frontend.data_access`.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
pub struct LayerName {
    /// The part's kind.
    pub part: String,
    pub layer: String,
}

impl std::fmt::Display for LayerName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.part, self.layer)
    }
}

impl ProjectLayout {
    /// The map's places as another structure would read them: its own `may_use`, and
    /// foreign what it has no layer for. None where no place is left to judge by.
    pub fn under(mut self, content: &StructureContent) -> Option<Self> {
        let mut placed = false;
        for part in &mut self.parts {
            let kind = part.kind.as_deref().unwrap_or_default().trim();
            let kind = content.parts.iter().find(|k| k.name == kind);
            for layer in &mut part.layers {
                let spec = kind.and_then(|k| k.layers.iter().find(|l| l.id == layer.id));
                layer.foreign = spec.is_none();
                layer.may_use = spec.map(|l| l.may_use.clone()).unwrap_or_default();
                placed |= spec.is_some() && layer.place.is_some() && layer.not_used.is_none();
            }
        }
        placed.then_some(self)
    }

    /// The layer whose place holds `path`: the deepest place wins, and of two as deep
    /// the one that names more of it without a `{module}`. None for a file
    /// that no layer holds, one that a deeper part owns, and one that two layers
    /// hold at the same place: nothing says which rule is its own.
    pub fn layer_of(&self, path: &str) -> Option<LayerName> {
        let path = segments(path)?;
        let mut found: Option<((usize, usize), Option<LayerName>)> = None;
        let mut hold = |depth: (usize, usize), name: Option<LayerName>| match &mut found {
            Some((held, _)) if *held > depth => {}
            Some((held, at)) if *held == depth => {
                if name.is_some() && *at != name {
                    *at = if at.is_none() { name } else { None };
                }
            }
            _ => found = Some((depth, name)),
        };
        for part in &self.parts {
            if let Some(prefix) = segments(&part.folder)
                && path.starts_with(&prefix)
            {
                hold((prefix.len(), 0), None);
            }
            let kind = part.kind.as_deref().unwrap_or_default().trim();
            for layer in &part.layers {
                if layer.not_used.is_none()
                    && let Some(place) = layer.place.as_deref().and_then(segments)
                    && holds(&place, &path)
                {
                    let (part, foreign) = (kind.to_string(), layer.foreign);
                    let layer = layer.id.clone();
                    let exact = (place.iter())
                        .filter(|segment| !segment.contains(crate::map_rules::MODULE_MARKER))
                        .count();
                    let name = (!foreign).then_some(LayerName { part, layer });
                    hold((place.len(), exact), name);
                }
            }
        }
        found?.1
    }

    /// The layers a layer may use, as `may_use` lists them. A name with no kind
    /// means the same kind, whichever part of it holds the file.
    pub fn allowed(&self, from: &LayerName) -> Vec<LayerName> {
        let mut out = Vec::new();
        for part in &self.parts {
            if part.kind.as_deref().map(str::trim) != Some(from.part.as_str()) {
                continue;
            }
            for used in (part.layers.iter().filter(|l| l.id == from.layer)).flat_map(|l| &l.may_use)
            {
                let name = LayerName {
                    part: used.part_kind.clone().unwrap_or_else(|| from.part.clone()),
                    layer: used.layer.clone(),
                };
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    pub fn may_use(&self, from: &LayerName, to: &LayerName) -> bool {
        from == to || self.allowed(from).contains(to)
    }

    pub fn owners(&self, path: &str) -> Vec<PathOwner> {
        let Some(path) = segments(path) else {
            return Vec::new();
        };
        let mut folder = None;
        for part in &self.parts {
            if let Some(prefix) = segments(&part.folder)
                && path.starts_with(&prefix)
                && folder
                    .as_ref()
                    .is_none_or(|(depth, _)| prefix.len() > *depth)
            {
                folder = Some((prefix.len(), part.id.clone()));
            }
        }
        let mut owners = folder
            .map(|(_, part)| PathOwner {
                part,
                via: OwnedVia::Folder,
            })
            .into_iter()
            .collect::<Vec<_>>();
        for part in &self.parts {
            for layer in &part.layers {
                if layer.not_used.is_some() {
                    continue;
                }
                if let Some(place) = layer.place.as_deref().and_then(segments)
                    && holds(&place, &path)
                {
                    owners.push(PathOwner {
                        part: part.id.clone(),
                        via: OwnedVia::Layer(layer.id.clone()),
                    });
                }
            }
        }
        owners
    }
}

/// Whether `path` is the place, or under it.
fn holds(place: &[String], path: &[String]) -> bool {
    place.len() <= path.len() && place.iter().zip(path).all(|(a, b)| matches_segment(a, b))
}

fn segments(path: &str) -> Option<Vec<String>> {
    if path.starts_with('/') || path.contains(['\\', ':']) || path.chars().any(char::is_control) {
        return None;
    }
    let mut parts = Vec::new();
    for part in path.split('/').filter(|s| !s.is_empty() && *s != ".") {
        if part == ".." {
            return None;
        }
        parts.push(part.to_lowercase());
    }
    (!parts.is_empty()).then_some(parts)
}

fn matches_segment(pattern: &str, value: &str) -> bool {
    let pieces = pattern
        .split(crate::map_rules::MODULE_MARKER)
        .collect::<Vec<_>>();
    if pieces.len() == 1 {
        return pattern == value;
    }
    if !value.starts_with(pieces[0]) {
        return false;
    }
    let mut positions = vec![pieces[0].len()];
    for piece in &pieces[1..] {
        let mut next = Vec::new();
        for (end, _) in value
            .char_indices()
            .chain(std::iter::once((value.len(), '\0')))
        {
            if positions.iter().any(|start| end > *start) && value[end..].starts_with(piece) {
                next.push(end + piece.len());
            }
        }
        positions = next;
    }
    positions.contains(&value.len())
}
