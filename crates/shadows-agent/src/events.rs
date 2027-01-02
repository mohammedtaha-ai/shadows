mod limits;
mod subagent;
mod tool;
mod usage;

pub use limits::{AccountLimits, LimitCut, LimitWindow};
pub use subagent::{AgentFacts, SubagentCard, ToolMeta};
pub use tool::{
    CallKind, CallStatus, DiffHunk, DiffLine, DiffOp, TodoItem, TodoListCard, TodoStatus,
    ToolCallCard, ToolDiff, ToolFacts, ToolLive, ToolLocation,
};
pub use usage::{Spent, Tokens, TurnObservation, TurnUsage, UsageCost};

use serde_json::Value;

/// Transient reports from one ACP connection.
#[derive(Debug, Clone)]
pub enum HarnessEvent {
    Task(TaskUpdate),
    /// The harness went on by itself with no prompt, or that work ended. Sent by Harness,
    /// which reads it from the adapter's task of that work.
    FollowUp(FollowUp),
    /// What Claude Code counted for one answer, its own work's included. A prompt's answer
    /// carries the same numbers, so only a follow-up reads these.
    Spent(TurnUsage),
    Chunk {
        message_id: Option<String>,
        text: String,
    },
    /// Words the harness sent as a thought. On Claude's own models they are the agent's to the
    /// person; another company's model may send its whole reasoning this way.
    Note {
        message_id: Option<String>,
        text: String,
    },
    ToolCall {
        id: String,
        title: Option<String>,
        status: Option<String>,
        /// Claude's name for the tool (`_meta.claudeCode.toolName`): `Read`,
        /// `Agent`, `SubagentHandback` …
        tool: Option<String>,
        /// The Agent call this call is a step of (`parentToolUseId`).
        parent: Option<String>,
        /// What an Agent call told of its subagent; `None` for any
        /// other tool.
        agent: Option<Box<AgentFacts>>,
        facts: ToolFacts,
    },
    /// A compaction completed. `trigger` is `manual` or `automatic` when the
    /// adapter said.
    Compacted {
        trigger: Option<String>,
    },
    /// A subagent's card changed while its turn runs. Sent by the
    /// Planner's watcher, not the connection, as `TurnEnd` is.
    Subagent(SubagentCard),
    Tool(ToolLive),
    Todos(Vec<TodoItem>),
    PermissionAsked {
        request: String,
        title: String,
        options: Vec<PermissionOption>,
        asked_at: u128,
    },
    PermissionAnswered {
        request: String,
        option: String,
        kind: String,
        name: String,
    },
    PermissionRefused {
        title: String,
        request: Option<String>,
        reason: Option<String>,
    },
    Usage {
        used: u64,
        size: u64,
        model: Option<String>,
        rate_limit: Option<Value>,
        cost: Option<UsageCost>,
    },
    Options(crate::choices::Offered),
    /// The harness's complete `/` list, sent after the session opens
    /// and whenever it changes, between turns too.
    Commands(Vec<SlashCommand>),
    /// The harness named its session: a `session_info_update` carrying a
    /// `title`. Sent between turns too, when nobody reads the
    /// thread's events: the adapter generates it after the turn has answered.
    SessionTitle {
        title: String,
    },
    /// The prompt has answered and the turn's entries are durable. Sent by the
    /// Planner's watcher, not the connection: ACP ends a turn with the prompt's
    /// response, which no notification carries.
    TurnEnd {
        subtype: &'static str,
        stop_reason: Option<String>,
    },
}

/// Work the harness does with no prompt, such as when a background command ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowUp {
    /// `why` is the adapter's own line on what started it.
    Began { why: String },
    /// `state` is `completed`, `failed` or `stopped`.
    Ended { state: String },
}

/// A background task lifecycle update from the adapter.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "sessionUpdate")]
pub enum TaskUpdate {
    #[serde(rename = "async_task_spawned", rename_all = "camelCase")]
    Spawned {
        async_task_id: String,
        name: String,
        task_type: String,
        description: String,
        show_in_transcript: bool,
        can_stop: bool,
        output_file_path: Option<String>,
        tool_call_id: Option<String>,
    },
    #[serde(rename = "async_task_progress", rename_all = "camelCase")]
    Progress {
        async_task_id: String,
        output_file_path: Option<String>,
        tool_call_id: Option<String>,
    },
    #[serde(rename = "async_task_state_update", rename_all = "camelCase")]
    State {
        async_task_id: String,
        state: String,
        summary: Option<String>,
        output_file_path: Option<String>,
        tool_call_id: Option<String>,
    },
}

/// A reported adapter option in the spelling used by entries and waiting lists.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PermissionOption {
    pub option_id: String,
    pub name: String,
    pub kind: String,
}

impl From<agent_client_protocol::v1::schema::PermissionOption> for PermissionOption {
    fn from(option: agent_client_protocol::v1::schema::PermissionOption) -> Self {
        Self {
            option_id: option.option_id.to_string(),
            name: option.name,
            kind: serde_json::to_value(option.kind)
                .expect("permission kind serializes")
                .as_str()
                .expect("permission kind is a string")
                .to_owned(),
        }
    }
}

/// One entry of the harness's `/` list: a skill, a plugin
/// command or a built-in command, with no field saying which.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SlashCommand {
    pub name: String,
    pub description: String,
    /// What the command takes after its name, e.g. `[topic]`.
    pub hint: Option<String>,
}
