//! Parsing the structures this program ships, each at its newest version.

use super::{
    BaseStandards, LayerRef, LayerSpec, PartKind, Presence, StandardRule, Standards,
    StructureContent,
};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use yaml_rust2::{Yaml, YamlLoader};

/// One bundled structure. The versions before it live only in the table.
pub(super) struct Shipped {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) about: String,
    pub(super) note: String,
    pub(super) content: BaseStandards,
}

impl Shipped {
    /// What the table keeps of this version.
    pub(super) fn contents(&self) -> StructureContent {
        StructureContent {
            parts: self.content.parts.clone(),
            rules: self.content.rules.clone(),
        }
    }
}

impl Standards {
    /// The structure of a project that chose none.
    pub const DEFAULT: &'static str = "full";

    /// The default structure as this program ships it.
    pub fn base() -> &'static BaseStandards {
        &Self::shipped_as(Self::DEFAULT)
            .expect("the default structure is shipped")
            .content
    }

    pub(super) fn shipped_as(id: &str) -> Option<&'static Shipped> {
        Self::shipped().iter().find(|structure| structure.id == id)
    }

    pub(super) fn shipped() -> &'static [Shipped] {
        static SHIPPED: OnceLock<Vec<Shipped>> = OnceLock::new();
        SHIPPED.get_or_init(|| {
            let texts = rule_texts(include_str!("structures/rules.yaml")).expect("rules.yaml");
            [
                ("full", include_str!("structures/full.yaml")),
                ("small", include_str!("structures/small.yaml")),
                ("laravel", include_str!("structures/laravel.yaml")),
                ("react", include_str!("structures/react.yaml")),
            ]
            .map(|(file, source)| {
                parse(source, &texts).unwrap_or_else(|error| panic!("{file}.yaml: {error}"))
            })
            .into()
        })
    }
}

/// The text of each rule by its id: one text, whichever structures hold the rule.
fn rule_texts(source: &str) -> Result<BTreeMap<String, String>, String> {
    let mut texts = BTreeMap::new();
    for rule in list(&document(source)?)? {
        let id = text(&rule["id"])?;
        if texts.insert(id.clone(), text(&rule["text"])?).is_some() {
            return Err(format!("rule {id} is written twice"));
        }
    }
    Ok(texts)
}

fn parse(source: &str, texts: &BTreeMap<String, String>) -> Result<Shipped, String> {
    let doc = document(source)?;
    Ok(Shipped {
        id: text(&doc["id"])?,
        name: text(&doc["name"])?,
        about: text(&doc["about"])?,
        note: text(&doc["note"])?,
        content: BaseStandards {
            version: doc["version"].as_i64().ok_or("version")?,
            parts: list(&doc["parts"])?
                .iter()
                .map(|p| {
                    Ok(PartKind {
                        name: text(&p["name"])?,
                        owns: text(&p["owns"])?,
                        presence: presence(&p["presence"])?,
                        layers: layers(&p["layers"])?,
                    })
                })
                .collect::<Result<_, String>>()?,
            rules: list(&doc["rules"])?
                .iter()
                .map(|r| {
                    let id = text(&r["id"])?;
                    let text = texts.get(&id).ok_or_else(|| format!("unknown rule {id}"))?;
                    Ok(StandardRule {
                        text: text.clone(),
                        parts: strings(&r["parts"])?,
                        id,
                    })
                })
                .collect::<Result<_, String>>()?,
        },
    })
}

fn document(source: &str) -> Result<Yaml, String> {
    let docs = YamlLoader::load_from_str(source).map_err(|e| e.to_string())?;
    docs.into_iter().next().ok_or_else(|| "empty file".into())
}

fn presence(y: &Yaml) -> Result<Presence, String> {
    match text(y)?.as_str() {
        "required" => Ok(Presence::Required),
        "waivable" => Ok(Presence::Waivable),
        "optional" => Ok(Presence::Optional),
        other => Err(format!(
            "presence: expected required, waivable or optional, found {other}"
        )),
    }
}

fn layers(y: &Yaml) -> Result<Vec<LayerSpec>, String> {
    list(y)?
        .iter()
        .map(|l| {
            Ok(LayerSpec {
                id: text(&l["id"])?,
                role: text(&l["role"])?,
                required: l["required"].as_bool().ok_or("required")?,
                may_use: list(&l["may_use"])?
                    .iter()
                    .map(|m| layer_ref(&text(m)?))
                    .collect::<Result<_, String>>()?,
            })
        })
        .collect()
}

/// A name without a dot is a layer of the same part; `kind.layer` names
/// another kind.
fn layer_ref(source: &str) -> Result<LayerRef, String> {
    match source.matches('.').count() {
        0 => Ok(LayerRef {
            part_kind: None,
            layer: source.to_owned(),
        }),
        1 => {
            let (kind, layer) = source.split_once('.').expect("one dot");
            Ok(LayerRef {
                part_kind: Some(kind.to_owned()),
                layer: layer.to_owned(),
            })
        }
        _ => Err(format!(
            "may_use \"{source}\": use a layer of this part or \"kind.layer\""
        )),
    }
}

fn list(y: &Yaml) -> Result<&Vec<Yaml>, String> {
    y.as_vec()
        .ok_or_else(|| format!("expected a list, found {y:?}"))
}

fn text(y: &Yaml) -> Result<String, String> {
    y.as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("expected text, found {y:?}"))
}

fn strings(y: &Yaml) -> Result<Vec<String>, String> {
    list(y)?.iter().map(text).collect()
}
