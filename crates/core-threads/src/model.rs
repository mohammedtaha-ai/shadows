//! One job: the planning thread types callers meet.

use std::path::PathBuf;

use core_db::Actor;
use core_db::newtype_id;
use core_projects::ProjectId;

newtype_id! {
    /// A planning thread has its own identity.
    ThreadId
}

newtype_id! {
    /// Distinct from the entry's `ordinal`, which orders entries
    /// within one thread and is not an identity.
    ThreadEntryId
}

/// The initial title source determines which later title writers may replace it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CreatedTitle {
    /// The name the client gave; the first message and the harness replace it.
    /// A stored `plan` title remains protected from these automatic writers.
    Client,
}

impl CreatedTitle {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Client => "client",
        }
    }
}

/// What a thread is for. Only planning threads are conversations a person lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadKind {
    Planning,
    Executor,
}

core_db::newtype_id! {
    /// A persisted invitation to design the Screen revisions selected by the Planner.
    DesignOfferId
}

impl DesignOfferId {
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema)]
pub struct DesignTaskRef {
    pub workflow_id: String,
    pub version: i64,
    pub task: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema)]
pub struct ScreenScope {
    pub screen: DesignScreenRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<DesignTaskRef>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum DesignOrigin {
    Standalone,
    Linked,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema)]
pub struct DesignScreenRef {
    pub id: String,
    pub revision: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct OfferedScreen {
    pub id: String,
    pub revision: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<DesignTaskRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workflow_revision: Option<i64>,
}
impl OfferedScreen {
    pub fn scope(&self) -> ScreenScope {
        ScreenScope {
            screen: DesignScreenRef {
                id: self.id.clone(),
                revision: self.revision,
            },
            task: self.task.clone(),
        }
    }
}
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct DesignSessionOffer {
    pub offer_id: DesignOfferId,
    pub parent_thread_id: ThreadId,
    pub screens: Vec<OfferedScreen>,
}

impl ThreadKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planning => "planning",
            Self::Executor => "executor",
        }
    }

    /// The inverse of [`Self::as_str`]; the column holds no other value.
    pub(crate) fn from_stored(text: &str) -> Self {
        if text == Self::Executor.as_str() {
            Self::Executor
        } else {
            Self::Planning
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct PlanningThread {
    pub agent_role: Option<String>,
    pub design_origin: Option<DesignOrigin>,
    pub targets: Vec<ScreenScope>,
    pub scope_revision: Option<i64>,
    /// Not on the wire: a client lists planning threads only.
    #[serde(skip)]
    #[schema(ignore)]
    pub kind: ThreadKind,
    #[schema(value_type = Option<String>, required)]
    pub profile: Option<String>,
    pub id: ThreadId,
    pub project_id: ProjectId,
    pub title: String,
    pub status: String,
    pub created_at: String,
    /// Set when this conversation was removed; its history remains readable.
    #[schema(value_type = Option<String>, required)]
    pub removed_at: Option<String>,
    /// The CLI this conversation runs on (`agent::policy`): chosen at
    /// creation, changeable until the thread's first operation, then fixed.
    pub harness: String,
    /// The thread this one was forked from, if it is a fork.
    #[schema(value_type = Option<String>, required)]
    pub forked_from_thread: Option<ThreadId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design_parent_thread_id: Option<ThreadId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design_offer_id: Option<DesignOfferId>,
}

/// What a read of every project at once needs to know of a live thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadBrief {
    pub id: ThreadId,
    pub project_id: ProjectId,
    pub title: String,
    pub kind: ThreadKind,
    /// The AYLUL agent it belongs to; `None` for every other conversation.
    pub profile: Option<String>,
    /// A designer's conversation.
    pub designer: bool,
}

/// What a thread's next turn inherits from durable state, read by the
/// Planner's Prepare step rather than supplied by the caller: a
/// client that could name a turn's directory could run it anywhere.
#[derive(Debug, Clone)]
pub struct TurnContext {
    pub design_origin: Option<DesignOrigin>,
    pub profile: Option<String>,
    /// The folder the thread's session runs in: its own when it has one, else the project's;
    /// `None` when the project records none. Everything that needs that folder reads it here.
    pub folder: Option<PathBuf>,
    /// The folder is the thread's own, so what changes in the project's is not this thread's.
    pub apart: bool,
    /// The harness session this thread's turns continue, once one of them
    /// has reached its turn-end. `None` means the next turn starts a session.
    pub harness_session_id: Option<String>,
    /// The harness the thread runs on.
    pub harness: String,
    /// The owning project, whose allowed modes a turn is checked against.
    pub project_id: ProjectId,
    /// For a fork that has not yet recorded a session of its own: the source's
    /// session its first opening forks.
    pub fork_session_id: Option<String>,
    /// What the thread is for: an executor thread opens only for its attempt
    /// and runs in the executor's mode only.
    pub kind: ThreadKind,
    pub design_offer_id: Option<DesignOfferId>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct ThreadEntry {
    pub attachments: Vec<super::AttachmentRef>,
    pub id: ThreadEntryId,
    pub thread_id: ThreadId,
    pub ordinal: i64,
    pub kind: ThreadEntryKind,
    /// The same `kind` and `id` identity that attributes durable events.
    pub author: Actor,
    pub body: String,
    pub refs: Vec<EntryRef>,
    /// Structured payload: `Subagent` carries a subagent card; `ToolCall` carries
    /// a `ToolCallCard`; `TodoList` carries a `TodoListCard`. An `AgentMessage` has one only
    /// when a sudden stop of Shadows cut it: `{ cut_at }`, when its last words were kept.
    #[schema(
        value_type = Option<std::collections::HashMap<String, serde_json::Value>>,
        required
    )]
    pub card: Option<serde_json::Value>,
    pub created_at: String,
    /// The turn this entry belongs to; `None` when no turn is recorded.
    /// A fork's copied entries keep the
    /// source's operation: provenance, not something the fork can act on.
    #[schema(value_type = Option<String>, required)]
    pub operation_id: Option<String>,
}

impl ThreadEntry {
    /// The card of an agent's message that a sudden stop cut; its last words were kept at `at`.
    pub fn cut_card(at: &str) -> serde_json::Value {
        serde_json::json!({ "cut_at": at })
    }

    /// Whoever passes its words on to an agent adds this to a message that was cut.
    pub fn cut_note(&self) -> Option<&'static str> {
        let cut = self.kind == ThreadEntryKind::AgentMessage
            && (self.card.as_ref()).is_some_and(|card| card["cut_at"].is_string());
        cut.then_some("\n[Cut off here: Shadows stopped while this was being written.]")
    }
}

/// Named entry fields prevent swapping values that share the same Rust type.
#[derive(Debug, Clone)]
pub struct NewThreadEntry<'a> {
    pub kind: ThreadEntryKind,
    pub author: Actor,
    pub body: &'a str,
    pub refs: &'a [EntryRef],
    /// Structured payload for a subagent or a recorded proposal; absent for plain entries.
    pub card: Option<&'a serde_json::Value>,
    /// The turn that wrote it; `None` only for an entry no turn wrote.
    pub operation_id: Option<&'a str>,
}

/// Which part of a thread's history to read: at most one of an exclusive
/// `before` or `after` ordinal or an inclusive `around` target, and up to
/// `limit` entries (1 to 200, default 200). No cursor reads the newest.
#[derive(Debug, Default, Clone, Copy)]
pub struct EntryWindow {
    pub before: Option<i64>,
    pub after: Option<i64>,
    pub around: Option<i64>,
    pub limit: Option<u16>,
}

/// One window of history in ascending ordinal. The flags and the head come
/// from the same read snapshot as the items.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct EntryPage {
    pub items: Vec<ThreadEntry>,
    pub has_older: bool,
    pub has_newer: bool,
    pub head_ordinal: Option<i64>,
}

/// What an entry is. The client branches on it.
/// Each variant uses its name for storage and serialization.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
pub enum ThreadEntryKind {
    UserMessage,
    AgentMessage,
    /// A tool the harness ran; body is its title and card is a `ToolCallCard`.
    ToolCall,
    /// The agent task list; card is a `TodoListCard`.
    TodoList,
    /// A subagent's card; its body is the card's title and `card` the
    /// card itself.
    Subagent,
    /// A permission the harness asked for and Shadows refused.
    PermissionRefused,
    /// A permission waiting for a person's offered-option answer.
    PermissionAsked,
    /// The person's answer to a permission request.
    PermissionAnswered,
    /// A plan shown in the conversation at the person's request.
    PlanView,
    /// A plan version approved.
    PlanApproved,
    /// A vision proposal's immutable card.
    VisionProposal,
    MapProposal,
    /// A roadmap proposal's immutable card.
    RoadmapProposal,
    /// A project decision revision as the Planner proposed it.
    DecisionProposal,
    /// A question to the person: an agent's with `ask_person`, or one Shadows asks about what an
    /// agent does. Card is `{ question_id, question, options, chosen }`, `chosen` null until the
    /// person picks an option. Shadows' own also carries what it asks about: `change`, files of
    /// theirs an agent changed that could do harm, or `permission`, files an agent wants to
    /// write in their own folder and `why` no copy of the project will do.
    PersonQuestion,
    /// Project files that changed in a Planner's turn; card is `{ paths, reason, noted }` with
    /// `tier` and `reasons`, how much could go wrong and why. `noted` when the Planner said why
    /// with `project_change_note`; else recorded by Shadows at the turn's end with `reason`
    /// null, `by` (`agent`, or `unknown` when nothing says who wrote them), `asked` once a later
    /// turn has asked the Planner, and `more`, the files beyond `paths`. With `own` they changed
    /// in the conversation's own work, and are not in the person's files before they take it in.
    ProjectChange,
    DesignSessionOffer,
    DesignSessionMessage,
    MockupSaved,
    DesignHandoff,
    DesignTargetSuggestion,
}

impl ThreadEntryKind {
    /// The stored text, which is also the wire name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UserMessage => "UserMessage",
            Self::AgentMessage => "AgentMessage",
            Self::ToolCall => "ToolCall",
            Self::TodoList => "TodoList",
            Self::Subagent => "Subagent",
            Self::PermissionRefused => "PermissionRefused",
            Self::PermissionAsked => "PermissionAsked",
            Self::PermissionAnswered => "PermissionAnswered",
            Self::PlanView => "PlanView",
            Self::PlanApproved => "PlanApproved",
            Self::VisionProposal => "VisionProposal",
            Self::MapProposal => "MapProposal",
            Self::RoadmapProposal => "RoadmapProposal",
            Self::DecisionProposal => "DecisionProposal",
            Self::PersonQuestion => "PersonQuestion",
            Self::ProjectChange => "ProjectChange",
            Self::DesignSessionOffer => "DesignSessionOffer",
            Self::DesignSessionMessage => "DesignSessionMessage",
            Self::MockupSaved => "MockupSaved",
            Self::DesignHandoff => "DesignHandoff",
            Self::DesignTargetSuggestion => "DesignTargetSuggestion",
        }
    }

    /// The inverse of [`Self::as_str`]; `None` for text no variant names.
    pub fn parse(s: &str) -> Option<Self> {
        [
            Self::UserMessage,
            Self::AgentMessage,
            Self::ToolCall,
            Self::TodoList,
            Self::Subagent,
            Self::PermissionRefused,
            Self::PermissionAsked,
            Self::PermissionAnswered,
            Self::PlanView,
            Self::PlanApproved,
            Self::VisionProposal,
            Self::MapProposal,
            Self::RoadmapProposal,
            Self::DecisionProposal,
            Self::PersonQuestion,
            Self::ProjectChange,
            Self::DesignSessionOffer,
            Self::DesignSessionMessage,
            Self::MockupSaved,
            Self::DesignHandoff,
            Self::DesignTargetSuggestion,
        ]
        .into_iter()
        .find(|kind| kind.as_str() == s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub enum EntryRef {
    /// References carry the identity interpreted by their owning entity.
    Operation(OperationRef),
    Decision(String),
    Research(String),
    Workflow(WorkflowRef),
    /// A message about one task of a plan.
    Task(TaskRef),
}

// Provenance is opaque here: only the referenced entity's owner interprets it.

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(transparent)]
#[schema(as = OperationId, value_type = String, format = Uuid)]
pub struct OperationRef(String);

impl From<&str> for OperationRef {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(transparent)]
#[schema(as = WorkflowId, value_type = String, format = Uuid)]
pub struct WorkflowRef(String);

impl From<&str> for WorkflowRef {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(transparent)]
#[schema(as = TaskId, value_type = String, format = Uuid)]
pub struct TaskRef(String);

impl From<&str> for TaskRef {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl ThreadId {
    /// Reconstructs this owner's identifier from a retained database reference.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

impl ThreadEntryId {
    /// Reconstructs this owner's identifier from a retained database reference.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

/// The messages found for some words, the conversation last written in first and its newest
/// message first.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Said {
    pub hits: Vec<SaidHit>,
    /// The search ended before the oldest conversation: give this as `from` to go on. Null when
    /// every one was searched.
    #[schema(required)]
    pub next: Option<String>,
}

/// One message that holds the words.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct SaidHit {
    pub project_id: ProjectId,
    pub thread_id: ThreadId,
    /// The conversation's title.
    pub title: String,
    /// The AYLUL agent whose conversation it is; null for a project's own.
    #[schema(required)]
    pub agent: Option<String>,
    pub ordinal: i64,
    pub by: SaidBy,
    /// When it was written.
    pub at: String,
    /// The part of it around the words, as it was written.
    pub excerpt: String,
    /// Where the words stand in `excerpt`, in order.
    pub marks: Vec<SaidMark>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SaidBy {
    Person,
    Agent,
}

/// A stretch of a text, counted in UTF-16 units as a page counts its strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct SaidMark {
    pub start: u32,
    pub length: u32,
}
