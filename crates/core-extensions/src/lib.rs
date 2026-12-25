//! The shared extension library, and each agent's and each project's switches over it.
mod add_ons;
mod bundled;
pub use add_ons::{
    AddOn, AddOnChoice, AddOnMissing, AddOnRole, AddOnSecret, AddOnSetting, OpenedAddOn,
    ProjectAddOns,
};
mod claude_catalog;
mod codex_catalog;
mod native_access;
mod native_catalog;
mod native_changes;
pub use native_access::{AccessChange, AccessEdit, AccessSaved, NativeAccess, SavedGrant};
mod native_cli;
pub use native_changes::{ChangeState, NativeChange, NativeReceipt};
mod native_detail;
mod native_opening;
mod native_policy;
pub use native_catalog::{
    NativeAvailability, NativeCli, NativeFilter, NativeItem, NativeKind, NativeMarketplace,
    NativeOrder, NativePage, NativeScope, NativeSource, NativeStatus, NativeTab,
};
pub use native_cli::NativeProfiles;
pub use native_detail::{Inventory, NativeDetail};
pub use native_opening::{CodexPluginSwitch, LeftOut, NativeOpening};
pub use native_policy::{
    NativeAccessScope, NativeAction, NativeEffect, NativeRole, NativeRule, NativeTiming,
};
mod error;
mod files;
mod mcp;
mod model;
mod store;
mod tool_list;
mod tool_rules;
mod trial;
mod trial_run;

pub use error::ExtensionsError;
pub use mcp::McpServerConfig;
pub use model::{
    AgentExtensions, AgentItem, AgentMcpItem, AgentTools, DesignerExtensions, ExtensionKind,
    ExtensionLibrary, Item, McpInput, McpItem, McpTool, McpTransport, McpTransportInput, McpValue,
    McpValueInput, ToolRule, ToolRuleEntry, UnsupportedDesignerExtension,
};
pub use trial::{Trial, TrialFile};
pub use trial_run::{ItemTrial, NotRun, Tried, TriedState};

use core_db::{CommandContext, Storage};
use core_projects::ProjectId;
use model::Holder;
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use store::ExtensionsStore;

fn hash(value: &impl serde::Serialize) -> String {
    CommandContext::fingerprint(
        "extension.native.v1",
        &serde_json::to_value(value).expect("serializable native identity"),
    )
}

pub struct Extensions {
    native: native_catalog::Catalog,
    store: ExtensionsStore,
    secrets: Arc<core_secrets::Secrets>,
    /// Serializes library mutations against the harness's snapshot projection.
    lock: Arc<tokio::sync::Mutex<()>>,
    home_root: Option<PathBuf>,
    /// Names the agent's home, the folder its sessions start MCP servers in.
    agents: Arc<core_agents::Agents>,
    trials: trial_run::Trials,
}

/// A holder's library and resolved servers, pinned until home projection finishes.
pub struct AgentExtensionSnapshot {
    pub library: AgentExtensions,
    pub mcp: Vec<McpServerConfig>,
    _guard: tokio::sync::OwnedMutexGuard<()>,
}

impl Extensions {
    pub fn new(
        storage: Arc<Storage>,
        secrets: Arc<core_secrets::Secrets>,
        agents: Arc<core_agents::Agents>,
        home_root: Option<PathBuf>,
    ) -> Arc<Self> {
        Self::with_native(
            storage,
            secrets,
            agents,
            home_root,
            NativeProfiles::default(),
        )
    }

    pub fn with_native(
        storage: Arc<Storage>,
        secrets: Arc<core_secrets::Secrets>,
        agents: Arc<core_agents::Agents>,
        home_root: Option<PathBuf>,
        profiles: NativeProfiles,
    ) -> Arc<Self> {
        Arc::new(Self {
            native: native_catalog::Catalog::new(profiles),
            store: ExtensionsStore::new(storage),
            secrets,
            lock: Arc::default(),
            home_root,
            agents,
            trials: trial_run::Trials::default(),
        })
    }

    pub async fn extensions(&self) -> Result<ExtensionLibrary, ExtensionsError> {
        let mut library = self.store.library().await?;
        library.tried = self.library_tried(&library).await?;
        Ok(library)
    }

    pub async fn agent_extensions(&self, slug: &str) -> Result<AgentExtensions, ExtensionsError> {
        self.store
            .holder_library(&Holder::Agent(slug.to_owned()))
            .await
    }

    /// A project's Planner switches over the library; plugins are never offered.
    /// Without AYLUL a live project has an empty view.
    pub async fn project_extensions(
        &self,
        project: &ProjectId,
    ) -> Result<AgentExtensions, ExtensionsError> {
        let holder = Holder::Project(project.clone());
        if self.home_root.is_none() {
            self.store.require_holder(&holder).await?;
            return Ok(AgentExtensions::default());
        }
        self.store.holder_library(&holder).await
    }

    pub async fn designer_extensions(
        &self,
        project: &ProjectId,
    ) -> Result<DesignerExtensions, ExtensionsError> {
        let library = self
            .store
            .holder_library(&Holder::CodexDesigner(project.clone()))
            .await?;
        let unsupported = library
            .plugins
            .into_iter()
            .map(|plugin| model::UnsupportedDesignerExtension {
                id: plugin.item.id,
                name: plugin.item.name,
                reason: "Plugins are disabled for the managed Codex designer.",
            })
            .collect();
        Ok(DesignerExtensions {
            skills: library.skills,
            mcp: library.mcp,
            unsupported,
        })
    }

    pub async fn set_designer_extension(
        &self,
        command_id: String,
        project: &ProjectId,
        kind: ExtensionKind,
        id: &str,
        enabled: bool,
    ) -> Result<AgentItem, ExtensionsError> {
        if kind == ExtensionKind::Plugin {
            return Err(ExtensionsError::Invalid(
                "plugins are disabled for the managed Codex designer".into(),
            ));
        }
        let _guard = self.extension_guard().await;
        let c = CommandContext::user(
            command_id,
            "extension.codex_designer_toggle",
            serde_json::json!({"project":project,"kind":kind,"id":id,"enabled":enabled}),
        );
        self.store
            .toggle(
                c,
                &Holder::CodexDesigner(project.clone()),
                kind,
                id,
                enabled,
            )
            .await
    }

    pub async fn add_extension(
        &self,
        command_id: String,
        kind: ExtensionKind,
        path: &Path,
    ) -> Result<Item, ExtensionsError> {
        let _guard = self.extension_guard().await;
        if kind == ExtensionKind::Mcp {
            return Err(ExtensionsError::Invalid(
                "MCP items are configuration".into(),
            ));
        }
        if !path.is_absolute() {
            return Err(ExtensionsError::Invalid(
                "extension source must be absolute".into(),
            ));
        }
        let mut source = PathBuf::new();
        for part in path.components() {
            match part {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    source.pop();
                }
                other => source.push(other.as_os_str()),
            }
        }
        let locator = format!("{:x}", Sha256::digest(source.to_string_lossy().as_bytes()));
        let c = CommandContext::user(
            command_id,
            "extension.add",
            serde_json::json!({"kind":kind,"locator":locator}),
        );
        let root = self
            .home_root
            .as_ref()
            .ok_or(ExtensionsError::NotConfigured)?
            .join("library");
        self.store.add(c, kind, source, root, false).await
    }

    pub async fn delete_extension(
        &self,
        command_id: String,
        kind: ExtensionKind,
        id: &str,
    ) -> Result<(), ExtensionsError> {
        let _guard = self.extension_guard().await;
        let c = CommandContext::user(
            command_id,
            "extension.delete",
            serde_json::json!({"kind":kind,"id":id}),
        );
        self.store.remove(c, kind, id, self.secrets.clone()).await?;
        if kind != ExtensionKind::Mcp
            && let Some(root) = &self.home_root
        {
            Self::retire(&root.join("library"), id);
        }
        Ok(())
    }

    pub async fn set_agent_extension(
        &self,
        command_id: String,
        slug: &str,
        kind: ExtensionKind,
        id: &str,
        enabled: bool,
    ) -> Result<AgentItem, ExtensionsError> {
        let _guard = self.extension_guard().await;
        let c = CommandContext::user(
            command_id,
            "extension.toggle",
            serde_json::json!({
            "slug":slug,"kind":kind,"id":id,"enabled":enabled}),
        );
        self.store
            .toggle(c, &Holder::Agent(slug.to_owned()), kind, id, enabled)
            .await
    }

    /// Switches one skill or MCP server for a project's Planner.
    pub async fn set_project_extension(
        &self,
        command_id: String,
        project: &ProjectId,
        kind: ExtensionKind,
        id: &str,
        enabled: bool,
    ) -> Result<AgentItem, ExtensionsError> {
        if kind == ExtensionKind::Plugin {
            return Err(ExtensionsError::Invalid(
                "plugins are not offered to the Planner".into(),
            ));
        }
        if self.home_root.is_none() {
            return Err(ExtensionsError::NotFound);
        }
        let _guard = self.extension_guard().await;
        let c = CommandContext::user(
            command_id,
            "extension.project_toggle",
            serde_json::json!({
            "project":project,"kind":kind,"id":id,"enabled":enabled}),
        );
        self.store
            .toggle(c, &Holder::Project(project.clone()), kind, id, enabled)
            .await
    }

    /// Held while the harness projects the library into a home.
    pub async fn extension_guard(&self) -> tokio::sync::OwnedMutexGuard<()> {
        self.lock.clone().lock_owned().await
    }

    /// Removes every switch of an agent inside the caller's write.
    pub async fn remove_agent_in(
        conn: &mut SqliteConnection,
        slug: &str,
    ) -> Result<(), ExtensionsError> {
        ExtensionsStore::remove_agent_in(conn, slug).await
    }
}
