use super::{
    Extensions, ExtensionsError, NativeAction, NativeCli, NativeItem, NativeKind, NativeScope,
    NativeStatus, codex_catalog::CodexCatalog, native_cli::NativeRequest,
};
use core_db::CommandContext;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ChangeState {
    Running,
    Succeeded,
    Failed,
    Unknown,
    ObservedPresent,
    ObservedAbsent,
}

#[derive(Deserialize, Serialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NativeChange {
    pub command_id: String,
    pub action: NativeAction,
    pub item_key: String,
    pub expected_profile: String,
    pub expected_revision: String,
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct NativeReceipt {
    pub command_id: String,
    pub cli: NativeCli,
    pub action: NativeAction,
    pub item_key: String,
    pub state: ChangeState,
    pub reason: Option<String>,
}

impl NativeCli {
    pub(super) fn tag(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
        }
    }
}
impl NativeAction {
    pub(super) fn tag(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Remove => "remove",
        }
    }
}
impl ChangeState {
    pub(super) fn tag(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
            Self::ObservedPresent => "observed_present",
            Self::ObservedAbsent => "observed_absent",
        }
    }
}

impl Extensions {
    pub async fn recover_native(&self) -> Result<(), ExtensionsError> {
        self.store.recover_native().await
    }

    pub async fn native_receipt(
        &self,
        cli: NativeCli,
        id: &str,
    ) -> Result<NativeReceipt, ExtensionsError> {
        Self::native_id(id)?;
        Ok(self.store.receipt(cli, id).await?.0)
    }

    pub(super) fn native_id(id: &str) -> Result<(), ExtensionsError> {
        if id.is_empty()
            || id.len() > 160
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.:".contains(&c))
            || matches!(id, "." | "..")
        {
            return Err(ExtensionsError::InvalidNative(
                "Invalid command identity.".into(),
            ));
        }
        Ok(())
    }

    pub(super) fn actions(
        &self,
        cli: NativeCli,
        item: &NativeItem,
        rows: &[NativeItem],
    ) -> Vec<NativeAction> {
        let permitted = match cli {
            // Claude's user-wide auto-enablement can reach the managed designer.
            NativeCli::ClaudeCode => {
                item.scope == NativeScope::User && self.native.profiles.isolated()
            }
            // Managed Codex openings disable plugins at the process level.
            NativeCli::Codex => {
                item.scope == NativeScope::Profile
                    && item.version.is_some()
                    && self.native.profiles.codex_change_allowed()
            }
        };
        if item.kind != NativeKind::Plugin
            || !permitted
            || ![&item.name, &item.marketplace].iter().all(|s| {
                s.len() <= 160
                    && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            })
            || rows
                .iter()
                .filter(|v| {
                    v.kind == NativeKind::Plugin
                        && v.name.eq_ignore_ascii_case(&item.name)
                        && v.marketplace.eq_ignore_ascii_case(&item.marketplace)
                })
                .count()
                != 1
        {
            return vec![];
        }
        vec![if item.installed {
            NativeAction::Remove
        } else {
            NativeAction::Install
        }]
    }

    async fn observe(&self, cli: NativeCli, key: &str, version: Option<&str>) -> Option<bool> {
        let (snapshot, status) = self.native.read(cli, NativeRequest::Installed, true).await;
        if status != NativeStatus::Ready {
            return None;
        }
        let snapshot = snapshot?;
        match snapshot.items.iter().find(|v| v.key == key && v.installed) {
            Some(item) if version.is_some() && item.version.as_deref() != version => None,
            Some(_) => Some(true),
            None => Some(false),
        }
    }

    pub async fn change_native(
        &self,
        cli: NativeCli,
        req: NativeChange,
    ) -> Result<NativeReceipt, ExtensionsError> {
        let id = req.command_id.clone();
        Self::native_id(&id)?;
        let ctx = CommandContext::user(
            id.clone(),
            "extension.native_change",
            json!({"cli":cli,"request":req}),
        );
        if self.store.native_replay(&ctx).await?.is_some() {
            return self.native_receipt(cli, &id).await;
        }
        let _guard = self.native.writes[cli as usize].lock().await;
        if self.store.native_replay(&ctx).await?.is_some() {
            return self.native_receipt(cli, &id).await;
        }
        if self.native.profiles.id(cli) != req.expected_profile {
            return Err(ExtensionsError::NativeConflict);
        }
        let (market, status) = self
            .native
            .read(cli, NativeRequest::Marketplace, true)
            .await;
        let page = market
            .filter(|_| status == NativeStatus::Ready)
            .ok_or(ExtensionsError::NativeConflict)?;
        let item = page
            .items
            .iter()
            .find(|i| i.key == req.item_key)
            .ok_or(ExtensionsError::NativeConflict)?;
        if item.revision != req.expected_revision {
            return Err(ExtensionsError::NativeConflict);
        }
        if !self.actions(cli, item, &page.items).contains(&req.action) {
            return Err(ExtensionsError::InvalidNative(
                "Use the provider for this change.".into(),
            ));
        }
        let action = req.action;
        if cli == NativeCli::Codex {
            self.native
                .profiles
                .verify_codex_change(action)
                .await
                .map_err(|status| {
                    let reason = match status {
                        NativeStatus::SetupRequired => {
                            "Complete setup in the Codex CLI and refresh."
                        }
                        _ => "The configured Codex CLI does not expose this package change.",
                    };
                    ExtensionsError::InvalidNative(reason.into())
                })?;
        }
        let selector = format!("{}@{}", item.name, item.marketplace);
        if self.store.claim_native(cli, req, ctx).await? {
            let result = self.native.profiles.change(cli, action, &selector).await;
            self.native.invalidate(cli).await;
            let version = if cli == NativeCli::Codex && action == NativeAction::Install {
                item.version.as_deref()
            } else {
                None
            };
            let confirmed = self.observe(cli, &item.key, version).await;
            let ok = result.is_ok_and(|bytes| match cli {
                NativeCli::Codex => {
                    CodexCatalog::confirms_change(&bytes, item, action == NativeAction::Install)
                }
                NativeCli::ClaudeCode => serde_json::from_slice::<serde_json::Value>(&bytes)
                    .is_ok_and(|doc| doc["success"] == true),
            });
            let state = if ok && confirmed == Some(action == NativeAction::Install) {
                ChangeState::Succeeded
            } else {
                ChangeState::Unknown
            };
            self.store.finish_native(id.clone(), state, None).await?;
        }
        self.native_receipt(cli, &id).await
    }

    pub async fn reconcile_native(
        &self,
        cli: NativeCli,
        original_id: &str,
        command_id: String,
    ) -> Result<NativeReceipt, ExtensionsError> {
        Self::native_id(&command_id)?;
        let ctx = CommandContext::user(
            command_id,
            "extension.native_reconcile",
            json!({"cli":cli,"original":original_id}),
        );
        if self.store.native_replay(&ctx).await?.is_some() {
            return self.native_receipt(cli, original_id).await;
        }
        let (receipt, profile) = self.store.receipt(cli, original_id).await?;
        if receipt.state != ChangeState::Unknown || profile != self.native.profiles.id(cli) {
            return Err(ExtensionsError::NativeConflict);
        }
        let _guard = self.native.writes[cli as usize].lock().await;
        if self.store.native_replay(&ctx).await?.is_none() {
            let state = match self.observe(cli, &receipt.item_key, None).await {
                Some(true) => ChangeState::ObservedPresent,
                Some(false) => ChangeState::ObservedAbsent,
                None => ChangeState::Unknown,
            };
            self.store
                .finish_native(original_id.into(), state, Some(ctx))
                .await?;
        }
        self.native_receipt(cli, original_id).await
    }
}
