//! A structure as a YAML file: what ships, what a person exports and what they import.

use crate::{Held, LayerSpec, PartKind, Presence, StandardRule, StructureContent};
use serde::{Deserialize, Serialize};

/// A structure is a few pages of text. More than this is another kind of file.
const LIMIT: usize = 256 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<i64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    about: String,
    parts: Vec<Part>,
    #[serde(default)]
    rules: Vec<Rule>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    name: String,
    owns: String,
    #[serde(default)]
    presence: Presence,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    holds: Vec<Held>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    layerless: bool,
    #[serde(default)]
    layers: Vec<Layer>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layer {
    id: String,
    role: String,
    required: bool,
    #[serde(default)]
    may_use: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    id: String,
    text: String,
    #[serde(default)]
    parts: Vec<String>,
}

pub(crate) struct Imported {
    pub name: String,
    pub about: String,
    pub content: StructureContent,
}

pub(crate) fn import(yaml: &str) -> Result<Imported, String> {
    let file = parse(yaml)?;
    if file.name.trim().is_empty() {
        return Err("the file has no name: add a line `name: ...` at its top".into());
    }
    Ok(Imported {
        name: file.name.clone(),
        about: file.about.clone(),
        content: content(file)?,
    })
}

pub(crate) fn shipped(yaml: &str) -> Result<(i64, StructureContent), String> {
    let file = parse(yaml)?;
    Ok((file.version.ok_or("version")?, content(file)?))
}

pub(crate) fn export(
    name: &str,
    about: &str,
    content: &StructureContent,
) -> Result<String, String> {
    let file = File {
        version: None,
        name: name.into(),
        about: about.into(),
        parts: content
            .parts
            .iter()
            .map(|part| Part {
                name: part.name.clone(),
                owns: part.owns.clone(),
                presence: part.presence,
                holds: part.holds.clone(),
                layerless: part.layerless,
                layers: part
                    .layers
                    .iter()
                    .map(|layer| Layer {
                        id: layer.id.clone(),
                        role: layer.role.clone(),
                        required: layer.required,
                        may_use: layer.may_use.iter().map(ToString::to_string).collect(),
                    })
                    .collect(),
            })
            .collect(),
        rules: content
            .rules
            .iter()
            .map(|rule| Rule {
                id: rule.id.clone(),
                text: rule.text.clone(),
                parts: rule.parts.clone(),
            })
            .collect(),
    };
    serde_saphyr::to_string(&file).map_err(|e| e.to_string())
}

fn parse(yaml: &str) -> Result<File, String> {
    if yaml.len() > LIMIT {
        return Err("the file is too large to be a structure".into());
    }
    serde_saphyr::from_str(yaml).map_err(|e| format!("the file is not a structure: {e}"))
}

fn content(file: File) -> Result<StructureContent, String> {
    let parts = file
        .parts
        .into_iter()
        .map(|part| {
            let layers = part
                .layers
                .into_iter()
                .map(|layer| {
                    Ok(LayerSpec {
                        id: layer.id,
                        role: layer.role,
                        required: layer.required,
                        may_use: layer
                            .may_use
                            .into_iter()
                            .map(crate::LayerRef::short)
                            .collect::<Result<_, _>>()?,
                    })
                })
                .collect::<Result<_, String>>()?;
            Ok(PartKind {
                name: part.name,
                owns: part.owns,
                presence: part.presence,
                holds: part.holds,
                layerless: part.layerless,
                layers,
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(StructureContent {
        parts,
        rules: file
            .rules
            .into_iter()
            .map(|rule| StandardRule {
                id: rule.id,
                text: rule.text,
                parts: rule.parts,
            })
            .collect(),
    })
}
