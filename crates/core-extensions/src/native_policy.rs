use super::{NativeCli, NativeItem, NativeScope};
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeRole {
    Planner,
    UiUx,
}

impl NativeRole {
    pub(super) fn tag(self) -> &'static str {
        match self {
            Self::Planner => "planner",
            Self::UiUx => "ui_ux",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeAction {
    Install,
    Remove,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeAccessScope {
    Agent,
    Provider,
    BuiltIn,
    Blocked,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeEffect {
    Included,
    Excluded,
    Unknown,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeTiming {
    NextOpen,
    NewSession,
    Provider,
}

#[derive(Clone, serde::Serialize, utoipa::ToSchema)]
pub struct NativeRule {
    pub item: NativeItem,
    pub role: NativeRole,
    pub scope: NativeAccessScope,
    pub enabled: bool,
    pub effective: NativeEffect,
    pub applies: NativeTiming,
    pub reason: Option<String>,
}

pub(super) struct NativePolicy;

// Each entry refers to docs/evidence and the launch it covers.
const PROBE: &str = "2026-12-15-native-access-probe.md";
const PROVED: [(NativeCli, NativeRole, &str); 4] = [
    (NativeCli::ClaudeCode, NativeRole::Planner, PROBE),
    (NativeCli::ClaudeCode, NativeRole::UiUx, PROBE),
    (NativeCli::Codex, NativeRole::Planner, PROBE),
    (NativeCli::Codex, NativeRole::UiUx, PROBE),
];

impl NativePolicy {
    pub(super) fn classify(
        &self,
        item: &NativeItem,
        role: NativeRole,
        cli: NativeCli,
    ) -> NativeRule {
        let proved = PROVED
            .iter()
            .any(|&(provider, agent, _)| provider == cli && agent == role);
        let (scope, applies, reason) =
            if matches!(item.scope, NativeScope::Project | NativeScope::Local) {
                (
                    NativeAccessScope::Provider,
                    NativeTiming::Provider,
                    Some("Managed by the project's Claude Code settings."),
                )
            } else if proved
                && item.installed
                && matches!(item.scope, NativeScope::User | NativeScope::Profile)
                && item.inventory == super::Inventory::Complete
                && !(item.kind == super::NativeKind::Plugin && item.skillless)
                && matches!(
                    item.kind,
                    super::NativeKind::Plugin | super::NativeKind::Skill
                )
                && (item.kind != super::NativeKind::Plugin
                    || !matches!(
                        item.name.to_ascii_lowercase().as_str(),
                        "shadows" | "shadows-skills"
                    ))
            {
                (NativeAccessScope::Agent, NativeTiming::NextOpen, None)
            } else {
                let reason = match item.kind {
                    super::NativeKind::Mcp => "Plugin servers stay off. Only skills are granted.",
                    _ if !item.installed => "Install this plugin before granting access.",
                    super::NativeKind::Plugin if item.skillless => {
                        "This plugin has no skills to grant."
                    }
                    _ => "This package has no verified skill delivery for this scope.",
                };
                (
                    NativeAccessScope::Blocked,
                    NativeTiming::Provider,
                    Some(reason),
                )
            };
        NativeRule {
            item: item.clone(),
            role,
            scope,
            enabled: false,
            effective: NativeEffect::Unknown,
            applies,
            reason: reason.map(str::to_owned),
        }
    }
}
