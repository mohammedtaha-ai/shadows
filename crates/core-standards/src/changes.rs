//! What a newer version of a structure changes, in sentences the person decides by.

use super::{BaseStandards, LayerRef, LayerSpec, PartKind, Presence, StandardRule};

impl BaseStandards {
    /// Each difference between this version and `newer`, in the order the newer one reads.
    pub(super) fn changes_to(&self, newer: &BaseStandards) -> Vec<String> {
        let mut out = Vec::new();
        for part in &newer.parts {
            match self.parts.iter().find(|old| old.name == part.name) {
                None => out.push(format!("Adds the part `{}`: {}", part.name, part.owns)),
                Some(old) => part_changes(old, part, &mut out),
            }
        }
        for old in &self.parts {
            if !newer.parts.iter().any(|part| part.name == old.name) {
                out.push(format!("Removes the part `{}`.", old.name));
            }
        }
        for rule in &newer.rules {
            match self.rules.iter().find(|old| old.id == rule.id) {
                None => out.push(format!("Adds the rule {}: {}", rule.id, rule.text)),
                Some(old) => rule_changes(old, rule, &mut out),
            }
        }
        for old in &self.rules {
            if !newer.rules.iter().any(|rule| rule.id == old.id) {
                out.push(format!("Removes the rule {}.", old.id));
            }
        }
        out
    }
}

fn part_changes(old: &PartKind, new: &PartKind, out: &mut Vec<String>) {
    let name = &new.name;
    if old.owns != new.owns {
        out.push(format!("The part `{name}` now owns: {}", new.owns));
    }
    if old.presence != new.presence {
        let presence = match new.presence {
            Presence::Required => "required",
            Presence::Waivable => "asked for, and can be left out with a reason",
            Presence::Optional => "optional",
        };
        out.push(format!("The part `{name}` is now {presence}."));
    }
    for layer in &new.layers {
        match old.layers.iter().find(|other| other.id == layer.id) {
            None => out.push(format!(
                "Adds the layer `{name}.{}`: {}",
                layer.id, layer.role
            )),
            Some(before) => layer_changes(name, before, layer, out),
        }
    }
    for layer in &old.layers {
        if !new.layers.iter().any(|other| other.id == layer.id) {
            out.push(format!("Removes the layer `{name}.{}`.", layer.id));
        }
    }
}

fn layer_changes(part: &str, old: &LayerSpec, new: &LayerSpec, out: &mut Vec<String>) {
    let name = format!("{part}.{}", new.id);
    if old.role != new.role {
        out.push(format!("The layer `{name}` is now: {}", new.role));
    }
    if old.required != new.required {
        let required = if new.required { "required" } else { "optional" };
        out.push(format!("The layer `{name}` is now {required}."));
    }
    if old.may_use != new.may_use {
        let uses: Vec<_> = new.may_use.iter().map(LayerRef::to_string).collect();
        let uses = if uses.is_empty() {
            "nothing".into()
        } else {
            uses.join(", ")
        };
        out.push(format!("The layer `{name}` may now use: {uses}."));
    }
}

fn rule_changes(old: &StandardRule, new: &StandardRule, out: &mut Vec<String>) {
    if old.text != new.text {
        out.push(format!("The rule {} now reads: {}", new.id, new.text));
    }
    if old.parts != new.parts {
        let parts = if new.parts.is_empty() {
            "every part".into()
        } else {
            new.parts.join(", ")
        };
        out.push(format!("The rule {} now holds for: {parts}.", new.id));
    }
}
