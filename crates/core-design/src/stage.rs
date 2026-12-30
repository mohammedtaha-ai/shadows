//! Project stage computed from persisted workspace inputs.

use super::{Analysis, VisionContent};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Idea,
    Vision,
    Map,
    Roadmap,
    Plans,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StageView {
    #[serde(default)]
    pub drift: Vec<String>,
    pub stage: Stage,
    /// Missing vision field names at vision; mandatory part names at map.
    pub missing: Vec<String>,
    /// The approved map revision behind this view.
    pub map_revision: i64,
}

impl StageRules {
    pub fn compute(vision: &VisionContent, kinds: &[String], required: &[&str]) -> StageView {
        let fields = [
            ("purpose", &vision.purpose),
            ("users", &vision.users),
            ("goals", &vision.goals),
            ("boundaries", &vision.boundaries),
            ("technical_direction", &vision.technical_direction),
        ];
        let empty: Vec<_> = fields
            .iter()
            .filter(|(_, items)| items.is_empty())
            .map(|(name, _)| name.to_string())
            .collect();
        if empty.len() == fields.len() {
            return StageView {
                drift: vec![],
                stage: Stage::Idea,
                missing: vec![],
                map_revision: 0,
            };
        }
        if !empty.is_empty() {
            return StageView {
                drift: vec![],
                stage: Stage::Vision,
                missing: empty,
                map_revision: 0,
            };
        }
        let missing: Vec<_> = required
            .iter()
            .filter(|name| !kinds.iter().any(|kind| kind.trim() == **name))
            .map(|name| name.to_string())
            .collect();
        StageView {
            drift: vec![],
            stage: if missing.is_empty() {
                Stage::Roadmap
            } else {
                Stage::Map
            },
            missing,
            map_revision: 0,
        }
    }
}

impl StageRules {
    /// What a Planner is told of the project each turn. Before the plan the whole period is one:
    /// analysis and design, for as long as the person wants it.
    pub(crate) fn line(view: &StageView, analysis: &Analysis) -> String {
        let missing = view.missing.join(", ");
        let mut line = match view.stage {
            Stage::Plans => "[Shadows] Stage: plans. The roadmap is approved: plan work for its \
                 outcomes, each plan tied to the parts it changes. The design stays open to change."
                .to_owned(),
            Stage::Roadmap => "[Shadows] Stage: analysis and design, with an approved map. Keep \
                 designing while the person wants to; when they call the design settled, propose \
                 the roadmap with roadmap_propose, then one detailed plan."
                .to_owned(),
            Stage::Idea | Stage::Vision | Stage::Map => {
                "[Shadows] Stage: analysis and design. Settle with the person the vision, \
                 technologies, tables, flows, screens and identity, in whatever order the talk \
                 takes; design_analysis shows what is open. The map, the roadmap and one detailed \
                 plan come only when they call the design settled."
                    .to_owned()
            }
        };
        if view.stage != Stage::Plans {
            line.push_str(&format!(" Written: {}.", analysis.summary()));
            if !analysis.elements.is_empty() && analysis.open > 0 {
                line.push_str(&format!(" Open: {}.", analysis.first_open(3)));
            }
        }
        match view.stage {
            Stage::Vision => line.push_str(&format!(" Missing vision fields: {missing}.")),
            Stage::Roadmap | Stage::Plans if !missing.is_empty() => line.push_str(&format!(
                " Missing mandatory parts: {missing}; propose them as map changes."
            )),
            _ => {}
        }
        if let Some(identity) = &analysis.identity.current {
            line.push_str(&format!(
                " Identity: v{} {}, read it with identity_get.",
                identity.version,
                if identity.approved_at.is_some() {
                    "approved"
                } else {
                    "draft"
                }
            ));
        }
        if !view.drift.is_empty() {
            line.push_str(&format!(" Drift: {}.", view.drift.join("; ")));
        }
        line
    }

    /// What a designer is told of the project each turn: the identity to follow, and what is
    /// written.
    pub(crate) fn designer_line(analysis: &Analysis) -> String {
        let identity = match &analysis.identity.current {
            Some(current) => current.text(),
            None if !analysis.accepted.is_empty() => {
                let skipped = analysis.accepted.len().saturating_sub(20);
                let named: Vec<_> = analysis.accepted[skipped..]
                    .iter()
                    .map(|(id, title)| format!("{id} {title}"))
                    .collect();
                format!(
                    "No identity yet. Accepted decisions: {}. If one of them fixes the style, \
                     read it with decision_list and record it with identity_put; if none does, \
                     propose directions with identity_put, one version each, and the person \
                     picks one.",
                    named.join("; ")
                )
            }
            None => "No identity yet: propose directions with identity_put, one version each, \
                     and the person picks one."
                .into(),
        };
        format!(
            "[Shadows] Project design: {}. {identity}",
            analysis.summary()
        )
    }
}

pub struct StageRules;

impl StageRules {
    /// An approved map opens Roadmap even when a later standards addition makes
    /// a kind mandatory: that gap stays in `missing` and the line names it.
    pub(super) fn with_workspace(mut view: StageView, map: i64, roadmap: i64) -> StageView {
        if matches!(view.stage, Stage::Map | Stage::Roadmap) {
            view.stage = if map == 0 {
                Stage::Map
            } else if roadmap > 0 {
                Stage::Plans
            } else {
                Stage::Roadmap
            };
        }
        view
    }
}
