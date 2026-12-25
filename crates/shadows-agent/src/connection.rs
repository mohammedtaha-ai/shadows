//! Operations shared by the two managed harness connections.
use std::path::Path;

use shadows_process::ProcessHandle;

use crate::acp::{
    self, PermissionError, PermissionPolicy, PreparedPermissionAnswer, WaitingPermission,
};
use crate::choices::Offered;
use crate::events::{HarnessEvent, TurnUsage};

#[derive(Debug, Clone, thiserror::Error)]
pub enum ConnectionError {
    #[error("harness connection closed")]
    Closed,
    #[error("harness request failed: {0}")]
    Rpc(String),
    #[error("invalid harness protocol: {0}")]
    Protocol(&'static str),
    /// A resume named a session the harness does not hold; the caller may
    /// open a new one on the same connection.
    #[error("harness session {0} does not exist")]
    SessionNotFound(String),
    /// The account's usage limit refused the turn, in the provider's words.
    #[error("{0}")]
    UsageLimit(String),
}

impl From<crate::acp::AcpError> for ConnectionError {
    fn from(error: crate::acp::AcpError) -> Self {
        match error {
            crate::acp::AcpError::Closed => Self::Closed,
            crate::acp::AcpError::Rpc(message) => Self::Rpc(message),
            crate::acp::AcpError::SessionNotFound(session) => Self::SessionNotFound(session),
            crate::acp::AcpError::UsageLimit(message) => Self::UsageLimit(message),
        }
    }
}

#[derive(Debug, Clone)]
pub enum SessionStart {
    New,
    Resume(String),
    Fork(String),
}

#[derive(Debug, Clone, Default)]
pub struct SessionSetup {
    /// The CLI keeps everything it comes with: its tools, skills and plugins, and the
    /// person's own settings and MCP servers. `tools` is then left out.
    pub full: bool,
    pub mcp: Vec<McpServerSpec>,
    pub append: Option<String>,
    /// Folders outside the project the session also works in, each an absolute path.
    pub directories: Vec<std::path::PathBuf>,
    pub allowed_tools: Vec<String>,
    pub tools: Option<Vec<String>>,
    pub setting_sources: Option<Vec<String>>,
    /// Claude Code permission rules allowed up front
    /// (`_meta.claudeCode.options.settings.permissions.allow`). Empty sends none.
    pub permissions: Vec<String>,
    /// Instruction files its settings sources would bring and it goes without, as patterns
    /// (`_meta.claudeCode.options.settings.claudeMdExcludes`). Empty sends none.
    pub without_notes: Vec<&'static str>,
    /// Local plugin folders the session loads (`_meta.claudeCode.options.plugins`),
    /// each an absolute path as text. Empty sends none.
    pub plugins: Vec<String>,
    /// The only skills the session lists (`_meta.claudeCode.options.skills`).
    /// `None` sends none.
    pub skills: Option<Vec<String>>,
    /// A named project agent chosen for the managed Claude designer.
    pub claude_agent: Option<&'static str>,
    pub codex_designer: bool,
    /// Servers of `mcp` the session opens without when they do not start: a person's add-on
    /// that fails must not cost them the conversation.
    pub optional_servers: Vec<String>,
    /// Codex's native plugins for this session: every installed plugin named,
    /// the selected ones enabled. Empty keeps plugins off.
    pub codex_plugins: Vec<CodexPlugin>,
    /// Skills of an enabled Codex plugin that stay off, as `<plugin>:<skill>`.
    pub codex_disabled_skills: Vec<String>,
}

/// One installed Codex plugin a session names, by `<name>@<marketplace>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexPlugin {
    pub id: String,
    pub enabled: bool,
    pub disabled_servers: Vec<String>,
}

/// Transport settings. The header and environment values stay out of Debug.
#[derive(Clone)]
pub enum McpServerSpec {
    Http {
        name: String,
        url: String,
        headers: Vec<(String, String)>,
    },
    Stdio {
        name: String,
        command: String,
        args: Vec<String>,
        env: Vec<(String, String)>,
    },
}

impl McpServerSpec {
    pub fn name(&self) -> &str {
        match self {
            Self::Http { name, .. } | Self::Stdio { name, .. } => name,
        }
    }
}

impl std::fmt::Debug for McpServerSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Http { name, url, .. } => f
                .debug_struct("Http")
                .field("name", name)
                .field("url", url)
                .finish_non_exhaustive(),
            Self::Stdio { name, command, .. } => f
                .debug_struct("Stdio")
                .field("name", name)
                .field("command", command)
                .finish_non_exhaustive(),
        }
    }
}

#[derive(Debug)]
pub struct Opened {
    pub session_id: String,
    pub options: Offered,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TurnEnd {
    Ended,
    Cancelled,
    Refused(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Steer {
    Injected,
    PromptRequired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageBlock {
    pub media_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptBlock {
    Text(String),
    Image(ImageBlock),
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct PromptCapabilities {
    pub image: bool,
    pub image_reason: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct PromptResult {
    pub end: TurnEnd,
    pub usage: Option<TurnUsage>,
}

/// How a prompt ended, and the tokens it had reported by then, an ending in error included.
#[derive(Debug)]
pub struct Prompted {
    pub end: Result<TurnEnd, ConnectionError>,
    pub usage: Option<TurnUsage>,
}

impl From<ConnectionError> for Prompted {
    /// A prompt that reported nothing before `error`.
    fn from(error: ConnectionError) -> Self {
        Self {
            end: Err(error),
            usage: None,
        }
    }
}

#[derive(Clone)]
pub enum ManagedConnection {
    Acp(acp::Connection),
    Codex(crate::codex::Connection),
}

impl ManagedConnection {
    pub async fn open(
        handle: &mut ProcessHandle,
        codex: Option<&str>,
        policy: PermissionPolicy,
        events: impl Fn(HarnessEvent) + Clone + Send + Sync + 'static,
    ) -> Result<Self, ConnectionError> {
        if let Some(version) = codex {
            Ok(Self::Codex(
                crate::codex::Connection::open(handle, events, version).await?,
            ))
        } else {
            Ok(Self::Acp(
                acp::Connection::open(handle, policy, events).await?,
            ))
        }
    }

    pub async fn start_session(
        &self,
        cwd: &Path,
        start: SessionStart,
        setup: &SessionSetup,
        permitted_tools: &[&str],
    ) -> Result<Opened, ConnectionError> {
        match self {
            Self::Acp(connection) => Ok(connection.start_session(cwd, start, setup).await?),
            Self::Codex(connection) => {
                connection
                    .start_session(cwd, start, setup, permitted_tools)
                    .await
            }
        }
    }

    pub async fn set_option(
        &self,
        session: &str,
        id: &str,
        value: &str,
    ) -> Result<Offered, ConnectionError> {
        match self {
            Self::Acp(connection) => Ok(connection.set_option(session, id, value).await?),
            Self::Codex(connection) => connection.set_option(session, id, value),
        }
    }

    /// The account this open connection's work runs on, asked of the CLI itself. The ACP
    /// adapter has no such question: `ClaudeAdapter::account` asks its CLI.
    pub async fn account(&self) -> Option<crate::CliAccount> {
        match self {
            Self::Acp(_) => None,
            Self::Codex(connection) => connection.account().await,
        }
    }

    pub fn is_closed(&self) -> bool {
        match self {
            Self::Acp(connection) => connection.is_closed(),
            Self::Codex(connection) => connection.is_closed(),
        }
    }

    /// What the harness last logged as an error, for a failure its requests cannot answer
    /// (one still waiting at a timeout). Codex logs on stderr; the ACP adapter says none.
    pub fn last_error(&self) -> Option<String> {
        match self {
            Self::Acp(_) => None,
            Self::Codex(connection) => connection.last_error(),
        }
    }

    pub fn prompt_capabilities(&self) -> PromptCapabilities {
        match self {
            Self::Acp(connection) => connection.prompt_capabilities(),
            Self::Codex(connection) => connection.prompt_capabilities(),
        }
    }

    pub async fn prompt(
        &self,
        session: &str,
        text: &str,
        context: &[String],
    ) -> Result<PromptResult, ConnectionError> {
        let blocks = std::iter::once(text)
            .chain(context.iter().map(String::as_str))
            .map(|text| PromptBlock::Text(text.into()))
            .collect::<Vec<_>>();
        let Prompted { end, usage } = self.prompt_blocks(session, &blocks).await;
        end.map(|end| PromptResult { end, usage })
    }

    pub async fn prompt_blocks(&self, session: &str, blocks: &[PromptBlock]) -> Prompted {
        match self {
            // The adapter's error answer carries no counters.
            Self::Acp(connection) => match connection.prompt_blocks(session, blocks).await {
                Ok(PromptResult { end, usage }) => Prompted {
                    end: Ok(end),
                    usage,
                },
                Err(error) => ConnectionError::from(error).into(),
            },
            Self::Codex(connection) => connection.prompt_blocks(session, blocks).await,
        }
    }

    pub async fn steer_blocks(
        &self,
        session: &str,
        blocks: &[PromptBlock],
    ) -> Result<Steer, ConnectionError> {
        match self {
            Self::Acp(connection) => Ok(connection.steer_blocks(session, blocks).await?),
            Self::Codex(connection) => connection.steer_blocks(session, blocks).await,
        }
    }

    pub fn cancel(&self, session: &str) {
        match self {
            Self::Acp(connection) => connection.cancel(session),
            Self::Codex(connection) => connection.cancel(session),
        }
    }

    pub async fn stop_task(&self, session: &str, task: &str) -> Result<bool, ConnectionError> {
        match self {
            Self::Acp(connection) => Ok(connection.stop_task(session, task).await?),
            Self::Codex(_) => Err(ConnectionError::Rpc(
                "Codex background tasks are unavailable".into(),
            )),
        }
    }

    pub fn held_permissions(&self) -> Vec<WaitingPermission> {
        match self {
            Self::Acp(connection) => connection.held_permissions(),
            Self::Codex(connection) => connection.held_permissions(),
        }
    }

    pub async fn prepare_permission_answer(
        &self,
        request: &str,
        option: &str,
    ) -> Result<PreparedPermissionAnswer, PermissionError> {
        match self {
            Self::Acp(connection) => connection.prepare_permission_answer(request, option).await,
            Self::Codex(connection) => connection.prepare_permission_answer(request, option).await,
        }
    }

    pub async fn refuse_held(&self, reason: &str) {
        match self {
            Self::Acp(connection) => connection.refuse_held(reason).await,
            Self::Codex(connection) => connection.refuse_held(reason).await,
        }
    }
}
