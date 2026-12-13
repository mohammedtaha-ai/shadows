use super::{NativeItem, NativeScope};
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NativeRole {
    Planner,
    UiUx,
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
    pub(super) fn classify(&self, item: &NativeItem, role: NativeRole) -> NativeRule {
        let inherited = matches!(item.scope, NativeScope::Project | NativeScope::Local);
        let (scope, reason) = if inherited {
            (
                NativeAccessScope::Provider,
                "Managed by the project's Claude Code settings.",
            )
        } else {
            (
                NativeAccessScope::Blocked,
                "Isolated access for this role has not been verified.",
            )
        };
        NativeRule {
            item: item.clone(),
            role,
            scope,
            enabled: false,
            effective: NativeEffect::Unknown,
            applies: NativeTiming::Provider,
            reason: Some(reason.into()),
        }
    }
}
