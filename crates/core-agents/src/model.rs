//! Public agent identity metadata.
/// What runs an agent's conversations.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AgentEngine {
    /// Claude Code in the agent's own home: files, commands and code.
    ClaudeCode,
    /// Shadows' own engine: it talks to the model itself, reads the person's projects, and
    /// has no files and no commands.
    Shadows,
}

impl AgentEngine {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude_code",
            Self::Shadows => "shadows",
        }
    }

    pub(crate) fn parse(value: &str) -> Self {
        match value {
            "shadows" => Self::Shadows,
            _ => Self::ClaudeCode,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct Agent {
    pub slug: String,
    pub name: String,
    pub provider: String,
    pub default_model: String,
    #[schema(pattern = "^[a-z][a-z0-9-]{0,31}$")]
    pub character_color: String,
    pub description: String,
    /// Empty when the agent follows the bundled template or its home file was not imported.
    pub instructions: String,
    #[schema(pattern = "^[a-z][a-z0-9-]{0,31}$")]
    pub outfit: String,
    pub engine: AgentEngine,
    pub deleted: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct AgentInput {
    pub name: String,
    pub provider: String,
    pub default_model: String,
    #[schema(pattern = "^[a-z][a-z0-9-]{0,31}$")]
    pub character_color: Option<String>,
    pub description: Option<String>,
    pub instructions: Option<String>,
    #[schema(pattern = "^[a-z][a-z0-9-]{0,31}$")]
    pub outfit: Option<String>,
    /// Left out, a new agent runs on Claude Code and an existing one keeps its engine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<AgentEngine>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct AgentWorkspace {
    pub project_id: core_projects::ProjectId,
    pub agents: Vec<Agent>,
}
