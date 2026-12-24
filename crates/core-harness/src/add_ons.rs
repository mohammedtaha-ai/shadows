//! One job: the add-ons a project switched on, joined to a session as it opens.
use core_extensions::{AddOnRole, Extensions, McpServerConfig};
use core_projects::ProjectId;
use project_environment::Environment;
use shadows_agent::connection::SessionSetup;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) struct AddOns {
    pub(crate) extensions: Arc<Extensions>,
    /// Where an add-on's key comes from, by the name its entry gives.
    pub(crate) environment: Environment,
    /// Where an add-on keeps what it needs beside the database.
    pub(crate) data: PathBuf,
    /// The browser the person has open in the desktop.
    pub(crate) browser: super::desktop_browser::DesktopBrowser,
}

impl AddOns {
    /// Adds each server, the leave to use it and what the agent is told of it. An add-on that
    /// cannot run here is named with how to install it, so the agent tells the person instead
    /// of looking for it. A failure to read them opens the session without.
    pub(crate) async fn join(
        &self,
        setup: &mut SessionSetup,
        project: &ProjectId,
        role: AddOnRole,
        folder: &Path,
    ) {
        let values = self.environment.values(project).await.unwrap_or_default();
        let value = |name: &str| values.get(name).map(str::to_owned);
        let browser = self.browser.endpoint().await;
        let opened = match self
            .extensions
            .opened_add_ons(
                project,
                role,
                folder,
                &self.data,
                browser.as_deref(),
                value,
            )
            .await
        {
            Ok(opened) => opened,
            Err(error) => {
                tracing::warn!(project_id = %project, %error, "harness.add_ons_unread");
                return;
            }
        };
        let mut told = String::new();
        for add_on in opened {
            let Some(server) = add_on.server else {
                let missing: Vec<_> = add_on
                    .missing
                    .iter()
                    .map(|need| format!("`{}` ({})", need.program, need.install))
                    .collect();
                told.push_str(&format!(
                    "\n- {}: switched on, but it cannot run yet. This computer lacks {}. Tell the \
                     person when you need it.",
                    add_on.name,
                    missing.join(" and ")
                ));
                continue;
            };
            let (McpServerConfig::Http { name, .. } | McpServerConfig::Stdio { name, .. }) =
                &server;
            // The person has their own server of that name in this session already.
            if setup.mcp.iter().any(|held| held.name() == name) {
                continue;
            }
            if !add_on.asks {
                setup.allowed_tools.push(format!("mcp__{name}__*"));
            }
            told.push_str(&format!(
                "\n- {} (tools `mcp__{name}__…`): {}",
                add_on.name, add_on.about
            ));
            setup.optional_servers.push(name.clone());
            setup.mcp.push(super::profile_home::Homes::mcp_spec(server));
        }
        if !told.is_empty() {
            let append = setup.append.get_or_insert_default();
            append.push_str("\n\n## Add-ons the person switched on for you\n");
            append.push_str(&told);
        }
    }

    pub(crate) async fn stamp(&self, project: &ProjectId) -> String {
        let browser = self.browser.endpoint().await;
        self.extensions
            .add_on_stamp(project, browser.as_deref())
            .await
            .unwrap_or_default()
    }
}
