//! Render effective project standards for the Planner and designer.

use core_standards::{EffectiveStandards, ExceptionEnd, Presence};

impl super::Harness {
    pub(super) fn render(s: &EffectiveStandards) -> String {
        let additions = s.additions.as_ref();
        let mut out = format!(
            "## Shadows standards (structure {} v{}; project additions {})\n\n\
             Parts. Code in a layer uses its own layer and those after \"May use\", no other:\n",
            s.structure.name,
            s.base.version,
            additions.map_or("none".to_string(), |a| format!("v{}", a.number)),
        );
        for p in &s.base.parts {
            let presence = match p.presence {
                Presence::Required => "required",
                Presence::Waivable => "waivable with a reason",
                Presence::Optional => "optional",
            };
            out.push_str(&format!("- {} ({presence}): {}\n", p.name, p.owns));
            for layer in &p.layers {
                let required = if layer.required {
                    "required"
                } else {
                    "optional"
                };
                let dependencies: Vec<_> = layer.may_use.iter().map(ToString::to_string).collect();
                let dependencies = if dependencies.is_empty() {
                    "nothing".to_string()
                } else {
                    dependencies.join(", ")
                };
                out.push_str(&format!(
                    "  - {} ({required}): {}. May use: {dependencies}.\n",
                    layer.id, layer.role,
                ));
            }
        }
        for p in additions.iter().flat_map(|a| &a.content.parts) {
            out.push_str(&format!("- {} (project): {}\n", p.name, p.owns));
        }
        out.push_str("\nRules:\n");
        let rules = s
            .base
            .rules
            .iter()
            .chain(additions.iter().flat_map(|a| &a.content.rules));
        for r in rules {
            let parts = if r.parts.is_empty() {
                "all".into()
            } else {
                r.parts.join(", ")
            };
            out.push_str(&format!("- {} [{parts}]: {}\n", r.id, r.text));
        }
        if !s.exceptions.is_empty() {
            out.push_str(
                "\nExceptions the person granted. Only what is under the path may use the layer; \
                 only the person grants one:\n",
            );
        }
        for e in &s.exceptions {
            let until = match &e.ends {
                None => String::new(),
                Some(ExceptionEnd::On(day)) => format!(", through {day}"),
                Some(ExceptionEnd::When(words)) => format!(", until: {words}"),
            };
            out.push_str(&format!(
                "- `{}` may use {}{until}. Reason: {}\n",
                e.path, e.to_layer, e.reason
            ));
        }
        out
    }
}
