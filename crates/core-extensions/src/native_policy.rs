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
    pub(super) fn classify(
        &self,
        item: &NativeItem,
        role: NativeRole,
        _cli: NativeCli,
        profiles: &NativeProfiles,
    ) -> NativeRule {
        // The fixture's Planner skill takes the same copy-only route as its
        // UI/UX row, for either CLI.
        let fixture = profiles.synthetic(item, role)
            || (role == NativeRole::Planner && profiles.synthetic(item, NativeRole::UiUx));
        let (scope, applies, reason) =
            if matches!(item.scope, NativeScope::Project | NativeScope::Local) {
                (
                    NativeAccessScope::Provider,
                    NativeTiming::Provider,
                    Some("Managed by the project's Claude Code settings."),
                )
            } else if fixture
                || (profiles.isolated()
                    && item.kind == super::NativeKind::Plugin
                    && item.inventory == super::Inventory::Complete)
            {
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
