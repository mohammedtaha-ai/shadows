//! Pure map ownership, dependency and coverage rules.
use super::{KindNeed, LayerNeed, MapNeeds, PartContent, VisionContent};
use core_standards::{EffectiveStandards, Presence};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Finding {
    pub code: &'static str,
    pub path: String,
    pub message: String,
    pub allowed: Vec<String>,
}

impl Finding {
    pub(crate) fn new(
        code: &'static str,
        path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            path: path.into(),
            message: message.into(),
            allowed: Vec::new(),
        }
    }

    fn allowing(mut self, values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.allowed.extend(values.into_iter().map(Into::into));
        self
    }

    fn invalid_path(path: String, subject: String, message: String) -> Self {
        Self::new(
            "invalid_path",
            path,
            format!(
                "{subject}: {message}. Use a relative path without parent traversal \
                 or reserved names."
            ),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapRefusal {
    pub findings: Vec<Finding>,
}

impl MapRefusal {
    pub(crate) fn check(findings: Vec<Finding>) -> Result<(), Self> {
        if findings.is_empty() {
            Ok(())
        } else {
            Err(Self { findings })
        }
    }
}

impl std::fmt::Display for MapRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, finding) in self.findings.iter().enumerate() {
            if i > 0 {
                f.write_str("\n")?;
            }
            write!(f, "{}: {}", finding.code, finding.message)?;
        }
        Ok(())
    }
}

impl std::error::Error for MapRefusal {}

pub struct MapPart<'a> {
    pub key: &'a str,
    pub parent: Option<&'a str>,
    pub content: &'a PartContent,
}

impl MapRules {
    pub fn normalise_folder(raw: &str) -> Result<String, String> {
        let path = raw.replace('\\', "/");
        let path = path
            .strip_prefix("./")
            .unwrap_or(&path)
            .trim_end_matches('/');
        if path.is_empty()
            || path.starts_with('/')
            || path.contains(':')
            || path.split('/').any(|s| {
                s.is_empty()
                    || s == "."
                    || s == ".."
                    || s.ends_with(['.', ' '])
                    || device_name(s)
                    || s.chars().any(|c| c.is_control() || "<>\"|?*".contains(c))
            })
        {
            return Err(format!("invalid relative path: {raw}"));
        }
        Ok(path.into())
    }
}

fn device_name(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or(segment)
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix)
                .is_some_and(|n| n.len() == 1 && ("1"..="9").contains(&n))
        })
}

/// The marker a place holds when the stack gives every module its own folder.
pub(crate) const MODULE_MARKER: &str = "{module}";

impl MapRules {
    /// A layer's place follows the stack; markers are descriptive text.
    fn normalise_place(raw: &str) -> Result<String, String> {
        let path = MapRules::normalise_folder(raw)?;
        Ok(path)
    }
}

impl MapRules {
    pub fn normalise(content: &mut PartContent) -> Result<(), MapRefusal> {
        content.title = content.title.trim().into();
        let mut findings = Vec::new();
        if content.title.is_empty() {
            findings.push(Finding::new(
                "invalid_part",
                "content.title",
                "a part needs a title. Add a title.",
            ));
        }
        if !content.folder.is_empty() {
            match Self::normalise_folder(&content.folder) {
                Ok(folder) => content.folder = folder,
                Err(message) => findings.push(Finding::invalid_path(
                    "content.folder".into(),
                    format!("part {:?}", content.title),
                    message,
                )),
            }
        }
        for (i, layer) in content.layers.iter_mut().enumerate() {
            if layer.place.is_empty() {
                continue;
            }
            match Self::normalise_place(&layer.place) {
                Ok(place) => layer.place = place,
                Err(message) => findings.push(Finding::invalid_path(
                    format!("content.layers[{i}].place"),
                    format!("part {:?} layer {}", content.title, layer.layer),
                    message,
                )),
            }
        }
        MapRefusal::check(findings)
    }
}

fn inside(inner: &str, outer: &str) -> bool {
    inner.starts_with(&format!("{outer}/"))
}

/// Whether `ancestor` sits above `child`. The step bound stops a walk that
/// would otherwise go round a containment cycle forever.
fn descendant<'a>(
    index: &BTreeMap<&str, &MapPart<'a>>,
    mut child: &'a str,
    ancestor: &str,
) -> bool {
    for _ in 0..index.len() {
        let Some(parent) = index.get(child).and_then(|p| p.parent) else {
            return false;
        };
        if parent == ancestor {
            return true;
        }
        child = parent;
    }
    false
}

/// Each key to its part. The first part with a key wins, so a duplicate keeps
/// the lookup the in-order checks saw before the duplicate is refused.
fn index<'p, 'a>(parts: &'p [MapPart<'a>]) -> BTreeMap<&'a str, &'p MapPart<'a>> {
    let mut index = BTreeMap::new();
    for part in parts {
        index.entry(part.key).or_insert(part);
    }
    index
}

/// The keys that sit on a containment cycle, found by one walk up the parents
/// that visits every key once, so a check stays linear in the map's size.
fn cyclic<'a>(index: &BTreeMap<&'a str, &MapPart<'a>>) -> BTreeSet<&'a str> {
    let mut done = BTreeSet::new();
    let mut cyclic = BTreeSet::new();
    for &start in index.keys() {
        let mut path: Vec<&str> = Vec::new();
        let mut visiting = BTreeSet::new();
        let mut current = Some(start);
        while let Some(key) = current {
            if done.contains(key) {
                break;
            }
            if !visiting.insert(key) {
                let from = path.iter().position(|k| *k == key).unwrap_or(0);
                cyclic.extend(path[from..].iter().copied());
                break;
            }
            path.push(key);
            current = index[key].parent.filter(|p| index.contains_key(p));
        }
        done.extend(path);
    }
    cyclic
}

impl MapRules {
    pub(crate) fn rule_ids(standards: &EffectiveStandards) -> BTreeSet<&str> {
        standards
            .base
            .rules
            .iter()
            .chain(standards.additions.iter().flat_map(|a| &a.content.rules))
            .map(|rule| rule.id.as_str())
            .collect()
    }

    pub fn check_shape(
        parts: &[MapPart<'_>],
        written: &[&str],
        vision: &VisionContent,
        standards: &EffectiveStandards,
    ) -> Result<(), MapRefusal> {
        let mut findings = Vec::new();
        let mut keys = BTreeSet::new();
        let mut identities = BTreeMap::new();
        let rules = Self::rule_ids(standards);
        let index = index(parts);
        let cyclic = cyclic(&index);
        for (i, part) in parts.iter().enumerate() {
            if written.contains(&part.key) && part.content.title.trim().is_empty() {
                findings.push(Finding::new(
                    "invalid_part",
                    format!("parts[{i}].content.title"),
                    "a part needs a title. Add a title.",
                ));
            }
            if !keys.insert(part.key) {
                findings.push(Finding::new(
                    "duplicate_part",
                    format!("parts[{i}].key"),
                    format!(
                        "part {:?} repeats key {:?}. Give every part a unique key.",
                        part.content.title, part.key
                    ),
                ));
            }
            let identity = (part.parent, part.content.title.trim().to_lowercase());
            match identities.entry(identity) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(i);
                }
                std::collections::btree_map::Entry::Occupied(entry) => {
                    let earlier = *entry.get();
                    let affected =
                        if written.contains(&parts[earlier].key) && !written.contains(&part.key) {
                            earlier
                        } else {
                            i
                        };
                    findings.push(Finding::new(
                        "duplicate_sibling",
                        format!("parts[{affected}].content.title"),
                        format!(
                            "part {:?} repeats a sibling title. \
                             Rename it or choose another parent.",
                            part.content.title
                        ),
                    ));
                }
            }
            if let Some(parent) = part.parent
                && (!index.contains_key(parent) || cyclic.contains(part.key))
            {
                findings.push(Finding::new(
                    "missing_parent",
                    format!("parts[{i}].parent"),
                    format!(
                        "part {:?} has missing parent {parent:?} or a containment cycle. \
                    Choose an existing parent outside its descendants.",
                        part.content.title
                    ),
                ));
            }
            if written.contains(&part.key) {
                for (j, id) in part.content.serves.iter().enumerate() {
                    if vision.item(id).is_none() {
                        findings.push(Finding::new(
                            "unknown_vision_item",
                            format!("parts[{i}].content.serves[{j}]"),
                            format!(
                                "part {:?} serves unknown vision item {id}. \
                            Read the vision and use an existing item id.",
                                part.content.title
                            ),
                        ));
                    }
                }
                for (j, rule) in part.content.contract.rules.iter().enumerate() {
                    if !rules.contains(rule.as_str()) {
                        findings.push(
                            Finding::new(
                                "unknown_rule",
                                format!("parts[{i}].content.contract.rules[{j}]"),
                                format!(
                                    "part {:?} names unknown rule {rule}. \
                            Read the standards and use an existing rule id.",
                                    part.content.title
                                ),
                            )
                            .allowing(rules.iter().copied()),
                        );
                    }
                }
            }
        }
        MapRules::check_places_in(parts, &index, written, standards, &mut findings);
        MapRefusal::check(findings)
    }
}

impl MapRules {
    /// The one policy for a part's folder and its layer places: the folder
    /// rules of the map, and the layers the standards' catalog asks for.
    /// `check_shape` reaches it through its own index; tests call it alone.
    #[cfg(feature = "test-support")]
    pub fn check_places(
        parts: &[MapPart<'_>],
        standards: &EffectiveStandards,
    ) -> Result<(), MapRefusal> {
        let mut findings = Vec::new();
        MapRules::check_places_in(parts, &index(parts), &[], standards, &mut findings);
        MapRefusal::check(findings)
    }

    fn check_places_in<'a>(
        parts: &[MapPart<'a>],
        index: &BTreeMap<&'a str, &MapPart<'a>>,
        written: &[&str],
        standards: &EffectiveStandards,
        findings: &mut Vec<Finding>,
    ) {
        let mut folders = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let path = format!("parts[{i}].content.folder");
            if part.content.folder.is_empty() {
                findings.push(Finding::new(
                    "one_folder",
                    path,
                    format!(
                        "part {:?} has no folder. Give the part one folder.",
                        part.content.title
                    ),
                ));
                continue;
            }
            let folder = match MapRules::normalise_folder(&part.content.folder) {
                Ok(folder) => folder.to_lowercase(),
                Err(message) => {
                    findings.push(Finding::invalid_path(
                        path,
                        format!("part {:?}", part.content.title),
                        message,
                    ));
                    continue;
                }
            };
            // Part ownership needs a concrete folder; layer places can describe patterns.
            if folder.contains(MODULE_MARKER) {
                findings.push(Finding::new(
                    "invalid_path",
                    path,
                    format!(
                        "part {:?} has the folder {:?}, which holds {MODULE_MARKER}. \
                         Give the part one literal folder and write the marker in a layer place.",
                        part.content.title, part.content.folder
                    ),
                ));
                continue;
            }
            folders.push((i, folder.clone()));
            let Some(parent) = part.parent.and_then(|k| index.get(k)) else {
                continue;
            };
            let Ok(outer) = Self::normalise_folder(&parent.content.folder) else {
                continue;
            };
            let outer = outer.to_lowercase();
            if outer.contains(MODULE_MARKER) {
                continue;
            }
            let (child, outer) = (folder.trim_end_matches('/'), outer.trim_end_matches('/'));
            if child != outer && !inside(child, outer) {
                findings.push(Finding::new(
                    "folder_outside_parent",
                    path,
                    format!(
                        "part {:?} has folder {:?}, outside its parent {:?} folder {:?}. \
                         Put the folder inside the parent's, or choose another parent.",
                        part.content.title,
                        part.content.folder,
                        parent.content.title,
                        parent.content.folder
                    ),
                ));
            }
        }
        MapRules::check_folder_claims(parts, index, written, &folders, findings);
        MapRules::check_layers(parts, standards, findings);
    }
}

impl MapRules {
    /// Two parts cannot claim the same folder or nest outside their containment.
    fn check_folder_claims(
        parts: &[MapPart<'_>],
        index: &BTreeMap<&str, &MapPart<'_>>,
        written: &[&str],
        folders: &[(usize, String)],
        findings: &mut Vec<Finding>,
    ) {
        for (i, (owner, folder)) in folders.iter().enumerate() {
            for (other, path) in &folders[i + 1..] {
                let owner_key = parts[*owner].key;
                let other_key = parts[*other].key;
                if folder == path
                    || (inside(path, folder) && !descendant(index, other_key, owner_key))
                    || (inside(folder, path) && !descendant(index, owner_key, other_key))
                {
                    let name = |i: usize| parts[i].content.title.as_str();
                    let message = if folder == path {
                        format!(
                            "parts {:?} and {:?} both claim {folder}.",
                            name(*owner),
                            name(*other)
                        )
                    } else {
                        format!(
                            "parts {:?} ({folder}) and {:?} ({path}) overlap.",
                            name(*owner),
                            name(*other)
                        )
                    };
                    let field = if written.contains(&owner_key) && !written.contains(&other_key) {
                        owner
                    } else {
                        other
                    };
                    findings.push(Finding::new(
                        "folder_claimed_twice",
                        format!("parts[{field}].content.folder"),
                        if folder == path {
                            format!(
                                "{message} Give the folder one owner, \
                                 or change one part's folder claim to a distinct path."
                            )
                        } else {
                            format!(
                                "{message} Give the folder to one part, \
                                 or make one part the other's child."
                            )
                        },
                    ));
                }
            }
        }
    }
}

impl MapRules {
    /// A part that holds a child of its own kind groups them, and needs no
    /// layers of its own.
    pub(crate) fn is_grouping(part: &MapPart<'_>, parts: &[MapPart<'_>]) -> bool {
        let Some(kind) = part.content.kind.as_deref() else {
            return false;
        };
        parts.iter().any(|child| {
            child.parent == Some(part.key)
                && child.content.kind.as_deref().map(str::trim) == Some(kind.trim())
        })
    }
}

/// A map part that does not fit the project's structure, and what is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct MapMisfit {
    /// Null for a part the structure asks for and the map does not have.
    #[schema(required = true)]
    pub part_id: Option<String>,
    pub title: String,
    pub problems: Vec<String>,
}

/// The part a finding of `check_shape` or `check_layers` is about.
fn part_of<'a, 'p>(parts: &'p [MapPart<'a>], finding: &Finding) -> Option<&'p MapPart<'a>> {
    let (index, _) = finding.path.strip_prefix("parts[")?.split_once(']')?;
    parts.get(index.parse::<usize>().ok()?)
}

impl MapRules {
    /// `check_shape` for a change to an approved map. After a move to another structure the map
    /// is corrected one part at a time, so a part this change does not write may keep the layers
    /// that already did not fit.
    pub(crate) fn check_change(
        old: &[MapPart<'_>],
        parts: &[MapPart<'_>],
        written: &[&str],
        vision: &VisionContent,
        standards: &EffectiveStandards,
    ) -> Result<(), MapRefusal> {
        let Err(mut refusal) = Self::check_shape(parts, written, vision, standards) else {
            return Ok(());
        };
        let known = Self::layer_findings(old, standards);
        refusal.findings.retain(|finding| {
            !part_of(parts, finding).is_some_and(|part| {
                !written.contains(&part.key)
                    && known.iter().any(|(key, old)| {
                        *key == part.key
                            && (old.code, &old.message) == (finding.code, &finding.message)
                    })
            })
        });
        MapRefusal::check(refusal.findings)
    }

    /// What is wrong with each part's layers, by the part's key.
    fn layer_findings<'a>(
        parts: &[MapPart<'a>],
        standards: &EffectiveStandards,
    ) -> Vec<(&'a str, Finding)> {
        let mut findings = Vec::new();
        Self::check_layers(parts, standards, &mut findings);
        findings
            .into_iter()
            .filter_map(|finding| Some((part_of(parts, &finding)?.key, finding)))
            .collect()
    }

    /// Where an approved map no longer fits the structure: after the project moved to another,
    /// each of these is put right by a change to the map.
    pub fn misfits(
        parts: &[MapPart<'_>],
        waived: &[String],
        standards: &EffectiveStandards,
    ) -> Vec<MapMisfit> {
        let layers = Self::layer_findings(parts, standards);
        let rules = Self::rule_ids(standards);
        let structure = &standards.base.structure.name;
        let problems = |part: &MapPart<'_>| -> Vec<String> {
            let kind = part.content.kind.as_deref().unwrap_or_default().trim();
            if !kind.is_empty() && !standards.knows_kind(kind) {
                return vec![format!("{structure} has no part of kind {kind}")];
            }
            let layers = layers
                .iter()
                .filter(|(key, _)| *key == part.key)
                .map(|(_, finding)| finding.message.clone());
            let unknown = part
                .content
                .contract
                .rules
                .iter()
                .filter(|rule| !rules.contains(rule.as_str()))
                .map(|rule| format!("{structure} has no rule {rule}"));
            layers.chain(unknown).collect()
        };
        let missing = Self::missing_kinds(parts, waived, standards);
        parts
            .iter()
            .map(|part| MapMisfit {
                part_id: Some(part.key.to_owned()),
                title: part.content.title.clone(),
                problems: problems(part),
            })
            .filter(|misfit| !misfit.problems.is_empty())
            .chain(missing.into_iter().map(|kind| MapMisfit {
                part_id: None,
                problems: vec![format!("{structure} asks for a part of kind {kind}")],
                title: kind,
            }))
            .collect()
    }

    /// The layers of every part, against the standards' catalog.
    fn check_layers(
        parts: &[MapPart<'_>],
        standards: &EffectiveStandards,
        findings: &mut Vec<Finding>,
    ) {
        for (i, part) in parts.iter().enumerate() {
            let kind = part.content.kind.as_deref().unwrap_or_default().trim();
            if !kind.is_empty() && !standards.knows_kind(kind) && !part.content.layers.is_empty() {
                findings.push(
                    Finding::new(
                        "unknown_kind",
                        format!("parts[{i}].content.kind"),
                        format!(
                            "part {:?} is of kind {kind}, which the structure {} does not have. \
                             Use one of its kinds.",
                            part.content.title, standards.base.structure.name
                        ),
                    )
                    .allowing(standards.base.parts.iter().map(|kind| kind.name.as_str())),
                );
                continue;
            }
            let catalog = standards.layers(kind);
            let layer_ids = || catalog.iter().map(|item| item.id.as_str());
            for (index, layer) in part.content.layers.iter().enumerate() {
                if !catalog.iter().any(|c| c.id == layer.layer) {
                    findings.push(
                        Finding::new(
                            "unknown_layer",
                            format!("parts[{i}].content.layers[{index}].layer"),
                            format!(
                                "part {:?} names unknown layer {:?}. Use a layer of its kind \
                             from the standards.",
                                part.content.title, layer.layer
                            ),
                        )
                        .allowing(layer_ids()),
                    );
                }
                if part.content.layers[..index]
                    .iter()
                    .any(|other| other.layer == layer.layer)
                {
                    findings.push(
                        Finding::new(
                            "unknown_layer",
                            format!("parts[{i}].content.layers[{index}].layer"),
                            format!(
                                "part {:?} names layer {:?} twice. Give each layer one entry.",
                                part.content.title, layer.layer
                            ),
                        )
                        .allowing(layer_ids()),
                    );
                }
            }
            for (index, layer) in part.content.layers.iter().enumerate() {
                let Some(reason) = &layer.not_used else {
                    continue;
                };
                if reason.trim().is_empty() {
                    findings.push(Finding::new(
                        "layer_not_used_without_reason",
                        format!("parts[{i}].content.layers[{index}].not_used"),
                        format!(
                            "part {:?} layer {} is not used without a reason. \
                             Write why the layer is not used.",
                            part.content.title, layer.layer
                        ),
                    ));
                }
                if !layer.place.is_empty() {
                    findings.push(Finding::new(
                        "layer_not_used_without_reason",
                        format!("parts[{i}].content.layers[{index}].place"),
                        format!(
                            "part {:?} layer {} is not used and still has the place {:?}. \
                             Give a reason and no place, or a place and no reason.",
                            part.content.title, layer.layer, layer.place
                        ),
                    ));
                }
            }
            if !MapRules::is_grouping(part, parts) {
                for required in catalog.iter().filter(|c| c.required) {
                    let provided = part
                        .content
                        .layers
                        .iter()
                        .find(|l| l.layer == required.id)
                        .is_some_and(|l| {
                            !l.place.is_empty()
                                || l.not_used
                                    .as_deref()
                                    .is_some_and(|reason| !reason.trim().is_empty())
                        });
                    if !provided {
                        findings.push(
                            Finding::new(
                                "missing_layer",
                                format!("parts[{i}].content.layers"),
                                format!(
                                    "part {:?} has no {} layer. Give it a place in this \
                                 stack, or mark it not used with a reason.",
                                    part.content.title, required.id
                                ),
                            )
                            .allowing(layer_ids()),
                        );
                    }
                }
            }
            let mut places = Vec::new();
            for (index, layer) in part.content.layers.iter().enumerate() {
                if layer.place.is_empty() {
                    if layer.not_used.is_none() {
                        findings.push(
                            Finding::new(
                                "missing_layer",
                                format!("parts[{i}].content.layers[{index}].place"),
                                format!(
                                    "part {:?} layer {} has no place. Give it a place, \
                                 or remove the optional layer.",
                                    part.content.title, layer.layer
                                ),
                            )
                            .allowing(layer_ids()),
                        );
                    }
                    continue;
                }
                let place = match MapRules::normalise_place(&layer.place) {
                    Ok(place) => place,
                    Err(message) => {
                        findings.push(Finding::invalid_path(
                            format!("parts[{i}].content.layers[{index}].place"),
                            format!("part {:?} layer {}", part.content.title, layer.layer),
                            message,
                        ));
                        continue;
                    }
                };
                places.push((index, layer.layer.as_str(), place.to_lowercase()));
            }
            for (index, (_, id, place)) in places.iter().enumerate() {
                for (other_index, other_id, other_place) in &places[index + 1..] {
                    if place == other_place {
                        findings.push(Finding::new(
                            "layer_place_shared",
                            format!("parts[{i}].content.layers[{other_index}].place"),
                            format!(
                                "part {:?} layers {id} and {other_id} name the same \
                                 place. Give each layer its own place.",
                                part.content.title
                            ),
                        ));
                    }
                }
            }
        }
    }
}

impl MapRules {
    pub fn missing_kinds(
        parts: &[MapPart<'_>],
        waived: &[String],
        standards: &EffectiveStandards,
    ) -> Vec<String> {
        standards
            .mandatory_parts()
            .iter()
            .filter(|kind| {
                !waived.iter().any(|w| w == **kind)
                    && !parts.iter().any(|p| {
                        p.content
                            .kind
                            .as_deref()
                            .is_some_and(|k| k.trim() == **kind)
                    })
            })
            .map(|k| k.to_string())
            .collect()
    }

    /// What a map proposal must carry: each mandatory kind, its layers and the rule ids,
    /// read from the standards `check_shape`, `check_layers` and `missing_kinds` check.
    pub(crate) fn needs(parts: &[PartContent], standards: &EffectiveStandards) -> MapNeeds {
        let kinds = standards
            .mandatory_parts()
            .into_iter()
            .map(|kind| {
                let waivable = standards
                    .base
                    .parts
                    .iter()
                    .any(|part| part.name == kind && part.presence == Presence::Waivable);
                let present = parts
                    .iter()
                    .any(|part| part.kind.as_deref().is_some_and(|k| k.trim() == kind));
                let layers = standards
                    .layers(kind)
                    .iter()
                    .map(|layer| LayerNeed {
                        id: layer.id.clone(),
                        role: layer.role.clone(),
                        required: layer.required,
                    })
                    .collect();
                KindNeed {
                    kind: kind.into(),
                    required: !waivable,
                    waivable,
                    present,
                    layers,
                }
            })
            .collect();
        let rules = Self::rule_ids(standards)
            .into_iter()
            .map(str::to_owned)
            .collect();
        MapNeeds { kinds, rules }
    }
}

impl MapRules {
    pub fn unserved_items(parts: &[MapPart<'_>], vision: &VisionContent) -> Vec<String> {
        let served: BTreeSet<_> = parts
            .iter()
            .flat_map(|part| &part.content.serves)
            .map(String::as_str)
            .collect();
        crate::VisionField::ALL
            .into_iter()
            .flat_map(|field| vision.items(field))
            .filter(|item| !served.contains(item.id.as_str()))
            .map(|item| item.id.clone())
            .collect()
    }

    pub fn unserved_goals(parts: &[MapPart<'_>], vision: &VisionContent) -> Vec<String> {
        vision
            .goals
            .iter()
            .filter(|g| !parts.iter().any(|p| p.content.serves.contains(&g.id)))
            .map(|g| g.id.clone())
            .collect()
    }
}

impl MapRules {
    pub fn drift(
        parts: &[(MapPart<'_>, &BTreeMap<String, i64>)],
        vision: &VisionContent,
    ) -> Vec<String> {
        let mut result = Vec::new();
        for (p, revisions) in parts {
            for id in &p.content.serves {
                match vision.item(id) {
                    None => result.push(format!(
                        "{} serves {id}, which was removed",
                        p.content.title
                    )),
                    Some(item) if revisions.get(id) != Some(&item.revision) => {
                        result.push(format!(
                            "{}: {id} changed since the part was reviewed",
                            p.content.title
                        ))
                    }
                    _ => {}
                }
            }
        }
        let views = parts
            .iter()
            .map(|(p, _)| MapPart {
                key: p.key,
                parent: p.parent,
                content: p.content,
            })
            .collect::<Vec<_>>();
        result.extend(
            MapRules::unserved_goals(&views, vision)
                .into_iter()
                .map(|g| format!("{g} is served by no part")),
        );
        result
    }
}

pub struct MapRules;
