use core_db::newtype_id;
use core_plans::{Focus, PlanId};
use core_runtime::RuntimeInstanceId;
use core_threads::{ThreadEntryId, ThreadId};

pub use core_operations::OperationId;

newtype_id! {
    /// A message written while a turn ran, waiting to be sent.
    QueuedMessageId
}

/// A waiting message with the settings it will be sent under.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct QueuedMessage {
    pub id: QueuedMessageId,
    pub thread_id: ThreadId,
    /// Send order within the thread; never reused while the row lives.
    pub position: i64,
    pub prompt: String,
    #[serde(default)]
    pub attachments: Vec<core_threads::AttachmentId>,
    pub model: String,
    pub mode: String,
    pub effort: Option<String>,
    pub focus: Option<Focus>,
    pub plan: Option<PlanId>,
    /// Why the last attempt to send it failed, if one did.
    pub last_error: Option<String>,
    pub created_at: String,
    /// What this message carries when the person did not write it here: an executor's notice,
    /// or where their own words were passed on from. `null` for any other of theirs.
    #[serde(default)]
    pub notice: Option<Notice>,
}

/// A message sent to the Planner in another's name: an executor's attempt's,
/// or Shadows' own. The turn it starts is recorded in that name, with its card.
/// One of the `person` is theirs, and its card says which reply it was begun from.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct Notice {
    /// The executor's thread, its identity; `null` when Shadows sends it.
    #[schema(required)]
    pub executor: Option<ThreadId>,
    /// The facts the conversation draws, as the sender shaped them.
    #[schema(value_type = Object)]
    pub card: serde_json::Value,
    /// It starts no turn: the thread's next one tells it, whoever starts that.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waits: bool,
    /// The person's own words, passed on from an AYLUL conversation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub person: bool,
}

impl QueuedMessage {
    /// It is told with the thread's next turn and starts none.
    pub(crate) fn waits(&self) -> bool {
        self.notice.as_ref().is_some_and(|notice| notice.waits)
    }
}

impl Notice {
    /// The author of the entries and the principal of the commands it makes.
    pub(crate) fn actor(&self) -> core_db::Actor {
        if self.person {
            return core_db::Actor::user("local");
        }
        match &self.executor {
            Some(executor) => core_db::Actor {
                kind: "Executor".into(),
                id: executor.as_str().to_string(),
            },
            None => core_db::Actor {
                kind: "Shadows".into(),
                id: "shadows".into(),
            },
        }
    }
}

/// What queueing answers.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
#[expect(
    clippy::large_enum_variant,
    reason = "one answer per request; boxing buys nothing"
)]
pub enum Queued {
    /// The thread was busy: the message waits.
    Waiting { message: QueuedMessage },
    /// The thread was idle: a turn started.
    Started { operation_id: OperationId },
}

/// What Send now answers.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SentNow {
    /// The running turn took it as steering.
    Steered { entry_id: ThreadEntryId },
    /// The thread had gone idle: a turn started.
    Started { operation_id: OperationId },
}

/// Prepare failure ("we could not get ready") and Spawn failure
/// ("process creation failed") are kept distinct in the durable record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureStage {
    /// Resolving the harness, building the environment, readying the
    /// workspace. The process never existed.
    Prepare,
    /// Process creation failed in the OS.
    #[cfg_attr(
        not(feature = "test-support"),
        expect(
            dead_code,
            reason = "no production path records a `Spawn` failure today; only tests do"
        )
    )]
    Spawn,
    /// The process ran and failed.
    Run,
}

impl FailureStage {
    pub fn as_str(self) -> &'static str {
        match self {
            FailureStage::Prepare => "Prepare",
            FailureStage::Spawn => "Spawn",
            FailureStage::Run => "Run",
        }
    }
}

/// The durable operation record; its thread reference is stored as plain text.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct Operation {
    pub id: OperationId,
    pub kind: String,
    pub status_kind: String,
    pub thread_id: Option<String>,
    pub runtime_instance_id: RuntimeInstanceId,
    pub outcome_json: Option<String>,
    pub failure_stage: Option<String>,
    pub failure_reason: Option<String>,
    pub interrupt_reason: Option<String>,
    /// Why it stopped before its end; `None` while it has not, and when the person stopped it.
    #[schema(required)]
    pub stop_cause: Option<core_operations::StopCause>,
    pub cancel_requested_at: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    /// The usage limit that cut a `Failed` turn; `None` for any other failure.
    #[schema(required)]
    pub limit: Option<shadows_agent::events::LimitCut>,
    /// Journal sequence of the operation's latest lifecycle event.
    pub seq: i64,
    /// What the turn asked of the harness and what it reported.
    /// `None` when no invocation is recorded.
    #[schema(required)]
    pub invocation: Option<InvocationView>,
}

pub use core_harness::InvocationView;

pub(crate) type ActivityState = std::sync::Arc<std::sync::Mutex<Activity>>;

/// What a running turn's watcher shares of it, for whoever asks while it runs.
#[derive(Debug, Default)]
pub(crate) struct Activity {
    pub tools: Vec<shadows_agent::events::ToolLive>,
    pub todos: Option<Vec<shadows_agent::events::TodoItem>>,
    pub words: String,
    pub said: u64,
}

/// A running turn's latest activity for a thread subscriber.
#[derive(Debug, Clone)]
pub struct LiveActivity {
    pub op: OperationId,
    pub tools: Vec<shadows_agent::events::ToolLive>,
    pub todos: Option<Vec<shadows_agent::events::TodoItem>>,
    /// What the agent said since the turn's last message became an entry: emptied before that
    /// entry is written, so these words are never in the journal too.
    pub words: String,
    /// How much the agent said in the whole turn, in bytes, `words` being its end.
    pub said: u64,
}

newtype_id! {
    /// A question the Planner asked the person with `person_ask`.
    QuestionId
}

/// One option of a question: the text of the button the person clicks.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct QuestionOption {
    pub label: String,
}

/// What `person_ask` answers the Planner.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct Asked {
    pub question_id: QuestionId,
}
