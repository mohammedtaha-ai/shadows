//! Public extension library metadata contains no local paths.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct McpTool {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct AgentTools {
    pub tools: Vec<McpTool>,
    pub list_error: Option<String>,
    pub rules: Vec<ToolRuleEntry>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ToolRule {
    Allow,
    Ask,
    Deny,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct ToolRuleEntry {
    pub tool: String,
    pub rule: ToolRule,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionKind {
    Plugin,
    Skill,
    Mcp,
}
impl ExtensionKind {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Plugin => "plugin",
            Self::Skill => "skill",
            Self::Mcp => "mcp",
        }
    }
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub bundled: bool,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct AgentItem {
    #[serde(flatten)]
    pub item: Item,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub transport: Option<McpTransport>,
}
#[derive(Debug, Default, serde::Serialize, utoipa::ToSchema)]
pub struct ExtensionLibrary {
    pub plugins: Vec<Item>,
    pub skills: Vec<Item>,
    pub mcp: Vec<McpItem>,
    /// What trying an item here gave, by its id. One that is not named was not tried here.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub tried: std::collections::BTreeMap<String, crate::Tried>,
}
#[derive(Debug, Default, serde::Serialize, utoipa::ToSchema)]
pub struct AgentExtensions {
    pub plugins: Vec<AgentItem>,
    pub skills: Vec<AgentItem>,
    pub mcp: Vec<AgentMcpItem>,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct DesignerExtensions {
    pub skills: Vec<AgentItem>,
    pub mcp: Vec<AgentMcpItem>,
    pub unsupported: Vec<UnsupportedDesignerExtension>,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct UnsupportedDesignerExtension {
    pub id: String,
    pub name: String,
    pub reason: &'static str,
}

#[derive(Clone, serde::Deserialize, utoipa::ToSchema)]
pub struct McpValueInput {
    pub name: String,
    pub value: Option<String>,
}

#[derive(Clone, serde::Deserialize, utoipa::ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum McpTransportInput {
    Http {
        url: String,
        headers: Vec<McpValueInput>,
    },
    Stdio {
        command: String,
        args: Vec<String>,
        env: Vec<McpValueInput>,
    },
}

#[derive(Clone, serde::Deserialize, utoipa::ToSchema)]
pub struct McpInput {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub transport: McpTransportInput,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct McpValue {
    pub name: String,
    pub set: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum McpTransport {
    Http {
        url: String,
        headers: Vec<McpValue>,
    },
    Stdio {
        command: String,
        args: Vec<String>,
        env: Vec<McpValue>,
    },
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct McpItem {
    pub id: String,
    pub name: String,
    pub description: String,
    pub transport: McpTransport,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct AgentMcpItem {
    #[serde(flatten)]
    pub item: McpItem,
    pub enabled: bool,
}

/// Who a switch belongs to: one AYLUL agent, or one project's Planner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Holder {
    Agent(String),
    Project(core_projects::ProjectId),
    CodexDesigner(core_projects::ProjectId),
}
