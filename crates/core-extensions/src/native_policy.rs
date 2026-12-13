use super::{NativeCli, NativeItem, NativeScope, native_cli::NativeProfiles};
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

impl NativePolicy {
    /// Only an individual skill is ever an agent row: an opening receives a copy
    /// of its verified `SKILL.md` alone (`native_opening`), so no sibling, hook
    /// or server of its package comes with it. A whole package and a server are
    /// package-wide switches and stay blocked. No real-adapter launch has yet
    /// proved ambient plugin hooks, unselected siblings and disabled skills
    /// absent for a role, so outside the isolated fixture every row is blocked.
    /// The Claude designer loads the user's own settings, so ambient user
    /// plugins remain provider-wide there whatever this row says.
    pub(super) fn classify(
        &self,
        item: &NativeItem,
        role: NativeRole,
        cli: NativeCli,
        profiles: &NativeProfiles,
    ) -> NativeRule {
        // The fixture's Claude Planner skill takes the same copy-only route as
        // its UI/UX row.
        let fixture = profiles.synthetic(item, role)
            || (cli == NativeCli::ClaudeCode
                && role == NativeRole::Planner
                && profiles.synthetic(item, NativeRole::UiUx));
        let (scope, applies, reason) =
            if matches!(item.scope, NativeScope::Project | NativeScope::Local) {
                (
                    NativeAccessScope::Provider,
                    NativeTiming::Provider,
                    Some("Managed by the project's Claude Code settings."),
                )
            } else if fixture {
                (NativeAccessScope::Agent, NativeTiming::NextOpen, None)
            } else {
                (
                    NativeAccessScope::Blocked,
                    NativeTiming::Provider,
                    Some("Isolated access for this role has not been verified."),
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
