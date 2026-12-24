//! What changed between two versions of a structure, in lines a person reads.

use crate::{LayerSpec, PartKind, Presence, StructureContent};

impl StructureContent {
    pub(crate) fn changes_since(&self, old: &StructureContent) -> Vec<String> {
        let mut lines = Vec::new();
        for part in &self.parts {
            match old.parts.iter().find(|p| p.name == part.name) {
                None => lines.push(format!(
                    "New part {}: {} Layers: {}.",
                    part.name,
                    part.owns,
                    list(part.layers.iter().map(|l| l.id.clone()))
                )),
                Some(before) => part_changes(before, part, &mut lines),
            }
        }
        for part in &old.parts {
            if !self.parts.iter().any(|p| p.name == part.name) {
                lines.push(format!("Part {} is gone.", part.name));
            }
        }
        for rule in &self.rules {
            match old.rules.iter().find(|r| r.id == rule.id) {
                None => lines.push(format!("New rule {}: {}", rule.id, rule.text)),
                Some(before) if before.text != rule.text => {
                    lines.push(format!("Rule {} now says: {}", rule.id, rule.text));
                }
                Some(before) if before.parts != rule.parts => lines.push(format!(
                    "Rule {} is now about {}.",
                    rule.id,
                    if rule.parts.is_empty() {
                        "every part".into()
                    } else {
                        rule.parts.join(", ")
                    }
                )),
                Some(_) => {}
            }
        }
        for rule in &old.rules {
            if !self.rules.iter().any(|r| r.id == rule.id) {
                lines.push(format!("Rule {} is gone: {}", rule.id, rule.text));
            }
        }
        lines
    }
}

fn part_changes(old: &PartKind, new: &PartKind, lines: &mut Vec<String>) {
    let part = &new.name;
    if old.owns != new.owns {
        lines.push(format!("Part {part} now owns: {}", new.owns));
    }
    if old.presence != new.presence {
        let presence = match new.presence {
            Presence::Required => "required",
            Presence::Waivable => "one that may be left out with a reason",
            Presence::Optional => "optional",
        };
        lines.push(format!("Part {part} is now {presence}."));
    }
    if old.holds != new.holds {
        let holds = list(new.holds.iter().map(|h| format!("{}s", h.as_str())));
        lines.push(format!("Part {part} now holds {holds}."));
    }
    for layer in &new.layers {
        match old.layers.iter().find(|l| l.id == layer.id) {
            None => lines.push(format!(
                "New layer {part}.{}: {}. May use {}.",
                layer.id,
                layer.role.trim_end_matches('.'),
                list(layer.may_use.iter().map(ToString::to_string))
            )),
            Some(before) => layer_changes(part, before, layer, lines),
        }
    }
    for layer in &old.layers {
        if !new.layers.iter().any(|l| l.id == layer.id) {
            lines.push(format!("Layer {part}.{} is gone.", layer.id));
        }
    }
}

fn layer_changes(part: &str, old: &LayerSpec, new: &LayerSpec, lines: &mut Vec<String>) {
    let name = format!("{part}.{}", new.id);
    if old.role != new.role {
        lines.push(format!("Layer {name} is now: {}", new.role));
    }
    if old.required != new.required {
        lines.push(format!(
            "Layer {name} is now {}.",
            if new.required { "required" } else { "optional" }
        ));
    }
    let more: Vec<_> = new
        .may_use
        .iter()
        .filter(|r| !old.may_use.contains(r))
        .map(ToString::to_string)
        .collect();
    if !more.is_empty() {
        lines.push(format!("Layer {name} may now use {}.", more.join(", ")));
    }
    let less: Vec<_> = old
        .may_use
        .iter()
        .filter(|r| !new.may_use.contains(r))
        .map(ToString::to_string)
        .collect();
    if !less.is_empty() {
        lines.push(format!(
            "Layer {name} may no longer use {}.",
            less.join(", ")
        ));
    }
}

fn list(items: impl Iterator<Item = String>) -> String {
    let items: Vec<_> = items.collect();
    if items.is_empty() {
        "nothing".into()
    } else {
        items.join(", ")
    }
}
