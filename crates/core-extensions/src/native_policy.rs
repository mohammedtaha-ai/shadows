use super::{NativeItem, NativeScope, native_cli::NativeProfiles};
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
        profiles: &NativeProfiles,
    ) -> NativeRule {
        let (scope, applies, reason) =
            if matches!(item.scope, NativeScope::Project | NativeScope::Local) {
                (
                    NativeAccessScope::Provider,
                    NativeTiming::Provider,
                    Some("Managed by the project's Claude Code settings."),
                )
            } else if profiles.synthetic(item, role) {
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
