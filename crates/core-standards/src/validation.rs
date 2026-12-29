//! What a structure and a project's additions to it must satisfy.

use super::{BaseStandards, Standards, StandardsAdditions, StructureContent};
use std::collections::BTreeSet;

const MAX_PARTS: usize = 20;
const MAX_LAYERS: usize = 20;
const MAX_RULES: usize = 60;
const MAX_TEXT: usize = 1000;
const MAX_NAME: usize = 60;

fn slug(text: &str) -> bool {
    text.len() <= 40
        && text.starts_with(|c: char| c.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
}

/// P1, P2, ... are the ids of a project's own rules.
fn project_rule(id: &str) -> bool {
    id.strip_prefix('P').is_some_and(|n| {
        n.starts_with(|c: char| c.is_ascii_digit() && c != '0')
            && n.bytes().all(|c| c.is_ascii_digit())
    })
}

pub(crate) fn name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("a structure needs a name".into());
    }
    if name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
        return Err(format!(
            "a structure's name is one line of up to {MAX_NAME} characters"
        ));
    }
    Ok(name.into())
}

pub(crate) fn about(raw: &str) -> Result<String, String> {
    let about = raw.trim();
    if about.chars().count() > MAX_TEXT {
        return Err(format!("about is longer than {MAX_TEXT} characters"));
    }
    Ok(about.into())
}

impl StructureContent {
    /// Spelling that means the same is written one way, so two versions compare by meaning.
    pub(crate) fn normalise(&mut self) {
        for part in &mut self.parts {
            part.name = part.name.trim().into();
            part.owns = part.owns.trim().into();
            part.holds.sort_unstable();
            part.holds.dedup();
            for layer in &mut part.layers {
                layer.id = layer.id.trim().into();
                layer.role = layer.role.trim().into();
                let mut kept: Vec<super::LayerRef> = Vec::new();
                for mut reference in std::mem::take(&mut layer.may_use) {
                    reference.layer = reference.layer.trim().into();
                    reference.part_kind = reference
                        .part_kind
                        .map(|kind| kind.trim().to_owned())
                        .filter(|kind| !kind.is_empty() && *kind != part.name);
                    if !kept.contains(&reference) {
                        kept.push(reference);
                    }
                }
                layer.may_use = kept;
            }
        }
        for rule in &mut self.rules {
            rule.id = rule.id.trim().into();
            rule.text = rule.text.trim().into();
        }
    }

    /// Everything wrong with it, one line each, so it is put right in one go.
    pub(crate) fn check(&self) -> Result<(), String> {
        let mut wrong = Vec::new();
        let text = |what: String, value: &str| {
            if value.is_empty() {
                Some(format!("{what} is empty: say it in a sentence"))
            } else if value.chars().count() > MAX_TEXT {
                Some(format!("{what} is longer than {MAX_TEXT} characters"))
            } else {
                None
            }
        };
        if self.parts.is_empty() {
            wrong.push("a structure needs at least one part".into());
        }
        if self.parts.len() > MAX_PARTS {
            wrong.push(format!("a structure has at most {MAX_PARTS} parts"));
        }
        if self.rules.len() > MAX_RULES {
            wrong.push(format!("a structure has at most {MAX_RULES} rules"));
        }
        let mut names = BTreeSet::new();
        for part in &self.parts {
            let name = &part.name;
            if !slug(name) {
                wrong.push(format!(
                    "part \"{name}\": start with a lowercase letter and use lowercase letters, \
                     digits, - and _"
                ));
            }
            if !names.insert(name.as_str()) {
                wrong.push(format!("part {name} appears twice: give each its own name"));
            }
            wrong.extend(text(format!("part {name}: owns"), &part.owns));
            match (part.layerless, part.layers.is_empty()) {
                (false, true) => wrong.push(format!(
                    "part {name} has no layers: add them, or set layerless to say it has none"
                )),
                (true, false) => wrong.push(format!(
                    "part {name} is layerless and still names layers: keep one of the two"
                )),
                _ => {}
            }
            if part.layers.len() > MAX_LAYERS {
                wrong.push(format!("part {name} has more than {MAX_LAYERS} layers"));
            }
            let mut ids = BTreeSet::new();
            for layer in &part.layers {
                let id = &layer.id;
                if !slug(id) {
                    wrong.push(format!(
                        "layer {name}.\"{id}\": start with a lowercase letter and use lowercase \
                         letters, digits, - and _"
                    ));
                }
                if !ids.insert(id.as_str()) {
                    wrong.push(format!("layer {name}.{id} appears twice"));
                }
                wrong.extend(text(format!("layer {name}.{id}: role"), &layer.role));
                for reference in &layer.may_use {
                    let kind = reference.part_kind.as_ref().unwrap_or(name);
                    let Some(target) = self.parts.iter().find(|p| p.name == *kind) else {
                        wrong.push(format!(
                            "layer {name}.{id} may use {reference}, but no part is named {kind}"
                        ));
                        continue;
                    };
                    if !target.layers.iter().any(|l| l.id == reference.layer) {
                        let known: Vec<_> = target.layers.iter().map(|l| l.id.as_str()).collect();
                        wrong.push(format!(
                            "layer {name}.{id} may use {reference}, but part {kind} has no such \
                             layer. It has: {}",
                            known.join(", ")
                        ));
                    }
                }
            }
        }
        let mut ids = BTreeSet::new();
        for rule in &self.rules {
            let id = &rule.id;
            let shaped = (1..=12).contains(&id.len())
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
            if !shaped || project_rule(id) {
                wrong.push(format!(
                    "rule \"{id}\": use a short id such as S1. P1, P2, ... are a project's own"
                ));
            }
            if !ids.insert(id.as_str()) {
                wrong.push(format!("rule {id} appears twice"));
            }
            wrong.extend(text(format!("rule {id}: text"), &rule.text));
            for kind in &rule.parts {
                if !names.contains(kind.as_str()) {
                    wrong.push(format!("rule {id} names \"{kind}\", which is not a part"));
                }
            }
        }
        if wrong.is_empty() {
            Ok(())
        } else {
            Err(wrong.join("\n"))
        }
    }
}

impl Standards {
    pub(super) fn validate(
        base: &BaseStandards,
        additions: &StandardsAdditions,
    ) -> Result<(), String> {
        let mut names: Vec<_> = base.parts.iter().map(|p| p.name.as_str()).collect();
        for part in &additions.parts {
            let name = part.name.as_str();
            let shaped = name.starts_with(|c: char| c.is_ascii_lowercase())
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            if !shaped {
                return Err(format!(
                    "part \"{name}\": use lowercase letters, digits and -"
                ));
            }
            if names.contains(&name) {
                return Err(format!("part \"{name}\" is already a mandatory part"));
            }
            if part.owns.trim().is_empty() {
                return Err(format!("part \"{name}\" needs what it owns"));
            }
            names.push(name);
        }
        let mut ids = Vec::new();
        for rule in &additions.rules {
            let id = rule.id.as_str();
            if !project_rule(id) {
                return Err(format!("rule \"{id}\": a project rule's id is P1, P2, ..."));
            }
            if ids.contains(&id) {
                return Err(format!("rule {id} appears twice"));
            }
            if rule.text.trim().is_empty() {
                return Err(format!("rule {id} has no text"));
            }
            if let Some(unknown) = rule.parts.iter().find(|p| !names.contains(&p.as_str())) {
                return Err(format!(
                    "rule {id} names \"{unknown}\", which is not a part"
                ));
            }
            ids.push(id);
        }
        Ok(())
    }
}
