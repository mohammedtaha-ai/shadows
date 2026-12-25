//! What a project's environment holds, and what its running commands show.
use core_secrets::EnvEntry;
use serde::{Deserialize, Serialize};

/// The environment as the person or an agent writes it, and as `.shadows/environment.json`
/// holds it. It never carries a secret's value, only the names a project needs.
#[derive(
    Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema, utoipa::ToSchema,
)]
#[serde(default)]
pub struct EnvironmentContent {
    /// Plain values, given to the commands and to the agents' shells.
    pub variables: Vec<Variable>,
    /// Secrets the project needs by name, set or not: what a person is asked to fill in.
    pub secret_names: Vec<String>,
    pub setup: SetupScripts,
    pub commands: Vec<RunCommand>,
    /// Where the running app answers, when it is not a command's own address.
    pub dev_url: Option<String>,
}

#[derive(
    Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema, utoipa::ToSchema,
)]
pub struct Variable {
    pub name: String,
    pub value: String,
}

/// The script that prepares a fresh checkout, one per operating system.
#[derive(
    Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema, utoipa::ToSchema,
)]
#[serde(default)]
pub struct SetupScripts {
    pub linux: Option<String>,
    pub macos: Option<String>,
    pub windows: Option<String>,
}

impl SetupScripts {
    pub(crate) fn here(&self) -> Option<&str> {
        let script = match std::env::consts::OS {
            "windows" => &self.windows,
            "macos" => &self.macos,
            _ => &self.linux,
        };
        script.as_deref().filter(|text| !text.trim().is_empty())
    }
}

#[derive(
    Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema, utoipa::ToSchema,
)]
pub struct RunCommand {
    /// Lowercase letters, digits, `-` and `_`: what a person and an agent call it by.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: CommandKind,
    pub run: CommandLine,
    /// Inside the project; the project's own folder when absent.
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub url: Option<String>,
    /// Starts with Shadows. Honoured only once the environment is saved in Shadows, never from
    /// a file a repository brought.
    #[serde(default)]
    pub auto_start: bool,
}

#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    schemars::JsonSchema,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum CommandKind {
    Dev,
    Test,
    Build,
    #[default]
    Other,
}

#[derive(
    Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema, utoipa::ToSchema,
)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandLine {
    Program {
        program: String,
        #[serde(default)]
        args: Vec<String>,
    },
    /// A line for the system's shell: `sh` on Linux and macOS, `cmd` on Windows.
    Shell { line: String },
}

/// Where the content a reader sees comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentSource {
    /// Saved in Shadows.
    Saved,
    /// Read from the repository's `.shadows/environment.json`; nothing is saved yet, and the
    /// agents do not get its variables until it is.
    File,
    /// Neither exists.
    Empty,
}

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct EnvironmentView {
    pub source: EnvironmentSource,
    /// 0 until the first save; the next save names it.
    pub revision: i64,
    pub content: EnvironmentContent,
    /// Names and dates only.
    pub secrets: Vec<EnvEntry>,
    /// Named by the content and not set.
    pub missing_secrets: Vec<String>,
    /// Set, and no longer readable: the person saves them again. Until they do, no agent's text
    /// of this project is stored.
    pub unreadable_secrets: Vec<String>,
    /// Whether this machine can keep secrets.
    pub secrets_available: bool,
    /// Set names the commands get and the agents' own sessions do not, because they would
    /// redirect the agent itself.
    pub kept_from_agents: Vec<String>,
    /// `linux`, `macos` or `windows`: which setup script runs here.
    pub platform: String,
    /// Why `.shadows/environment.json` could not be read.
    pub file_error: Option<String>,
    /// An agent wrote the setup script of this machine and the person has not run it: no task
    /// runs it until they run it here, or change it. Absent when nothing waits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setup_waits: Option<SetupWaits>,
    pub runs: Vec<RunView>,
}

/// A setup script an agent wrote and the person has not run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct SetupWaits {
    /// Names the script as it stands; running it for the person asks for this, so that only
    /// what they read is run.
    pub digest: String,
    /// The conversation whose agent wrote it; absent for an agent connected from outside.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
}

/// What the project's files suggest. Nothing is saved.
#[derive(Debug, Clone, Default, Serialize, utoipa::ToSchema)]
pub struct EnvironmentSuggestion {
    pub content: EnvironmentContent,
    /// The files it was read from, relative to the project.
    pub from: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    Running,
    /// Ended by itself; `exit_code` says how.
    Exited,
    /// Stopped by a person, an agent or the daemon.
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
pub struct RunView {
    pub command_id: String,
    pub name: String,
    pub state: RunState,
    pub pid: Option<u32>,
    pub exit_code: Option<i32>,
    /// The address the command answers on: the one it printed, else the one it was given.
    pub url: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
}

/// The last lines a command printed.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct RunOutput {
    pub run: RunView,
    /// The number of `lines`' first line, counted from 0 at the start of this run.
    pub first: u64,
    pub lines: Vec<String>,
}

/// What a watcher of one project's environment hears.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EnvironmentEvent {
    /// The content or a secret changed: read it again.
    Changed {
        revision: i64,
    },
    Run {
        run: RunView,
    },
    Lines {
        command_id: String,
        first: u64,
        lines: Vec<String>,
    },
    /// This watcher fell behind and lost lines: read the output again.
    Lagged,
}

/// One open terminal of a project.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct TerminalView {
    pub id: String,
    /// What a person tells it apart by: Terminal 1, Terminal 2.
    pub number: u32,
    pub opened_at: String,
}
