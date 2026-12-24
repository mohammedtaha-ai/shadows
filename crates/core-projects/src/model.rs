//! One job: the project types callers meet.

use std::collections::BTreeMap;

use core_db::newtype_id;

newtype_id! {
    /// A project's identity is a UUID, never its directory path:
    /// Selecting a local directory must not make that path the
    /// project's identity, and the slug is the stable human key.
    ProjectId
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct Project {
    pub id: ProjectId,
    pub slug: String,
    pub name: String,
    /// The directory this project's turns run in, as
    /// [`ProjectDirectory`] resolved it. `None` when no directory is recorded;
    /// a turn on such a project fails at Prepare rather than running in the
    /// daemon's own working directory.
    pub directory: Option<String>,
    pub created_at: String,
    /// Per harness kind, the modes this project's turns may use.
    /// Each list is a set: its order carries no meaning. Every known harness
    /// is present; an empty list means no turn can start on it.
    pub allowed_modes: BTreeMap<String, Vec<String>>,
    /// True only for the project `Projects::ensure_assistant` created: the
    /// home of AYLUL's conversations, which clients list apart from projects.
    pub assistant: bool,
    /// Whether the Planner on Claude Code receives the project directory's CLAUDE.md.
    pub planner_reads_claude_md: bool,
    /// What the project's Planner, designer and executors open with.
    pub agent_tools: ToolAccess,
}

/// How much of its CLI an agent keeps when Shadows opens it.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ToolAccess {
    /// Everything the CLI comes with: its tools, skills and plugins, the person's settings
    /// and their MCP servers.
    Full,
    /// Only the tools Shadows names, for a person who wants the agent held to them.
    Focused,
}

impl ToolAccess {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Focused => "focused",
        }
    }

    pub(crate) fn from_stored(text: &str) -> Self {
        match text {
            "focused" => Self::Focused,
            _ => Self::Full,
        }
    }
}

impl ProjectId {
    /// Reconstitutes an identity already recorded by a service store.
    pub fn from_recorded(value: String) -> Self {
        Self::from_stored(value)
    }
}
