//! Usage report shapes, and the measurements one turn records.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct UsageReport {
    pub by_provider: Vec<ProviderUsage>,
    pub by_model: Vec<ModelUsage>,
    pub project_turns: ProjectTurns,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ProviderUsage {
    pub provider_slug: String,
    pub provider_name: String,
    pub label: Option<String>,
    pub requests: u64,
    /// The requests that gave no numbers; the tokens leave them out.
    pub unreported: u64,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub cost: Option<f64>,
    pub currency: Option<String>,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ModelUsage {
    pub model: String,
    pub provider_slug: String,
    pub requests: u64,
    /// The requests that gave no numbers; the tokens leave them out.
    pub unreported: u64,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub cost: Option<f64>,
    pub currency: Option<String>,
}

/// What the sessions of the projects used, each list with its largest first. AYLUL's agents are
/// in none of it, and no turn here has a price.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ProjectTurns {
    /// When these turns began to be counted. What ran before is not here.
    pub since: String,
    pub total: TurnTotals,
    pub by_project: Vec<ProjectUsage>,
    pub by_agent: Vec<AgentUsage>,
    pub by_session: Vec<SessionUsage>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct TurnTotals {
    pub turns: u64,
    /// The turns that gave no numbers; the tokens leave them out.
    pub unreported: u64,
    /// The turns known to have run on a subscription. The account of the others is unknown.
    pub on_subscription: u64,
    pub tokens_in: u64,
    pub tokens_out: u64,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ProjectUsage {
    pub project_id: String,
    /// Its name at the latest of these turns: a project removed since has no other.
    pub name: String,
    #[serde(flatten)]
    pub totals: TurnTotals,
}

/// `harness` is the agent program's kind, `claude-code` or `codex`.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct AgentUsage {
    pub harness: String,
    pub model: String,
    #[serde(flatten)]
    pub totals: TurnTotals,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct SessionUsage {
    pub session: ProjectSession,
    #[serde(flatten)]
    pub totals: TurnTotals,
}

/// What a project's session is for.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ProjectSession {
    Planner,
    Designer,
    Executor,
}

impl ProjectSession {
    const ALL: [Self; 3] = [Self::Planner, Self::Designer, Self::Executor];

    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Planner => "planner",
            Self::Designer => "designer",
            Self::Executor => "executor",
        }
    }

    pub(super) fn from_stored(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == text)
    }
}

/// The counters a program reported for one turn. `input` leaves out what came from the cache.
#[derive(Debug, Clone, Copy)]
pub struct TokenCounts {
    pub input: u64,
    pub output: u64,
    pub cached_read: u64,
    pub cached_write: u64,
    pub total: u64,
}

/// One finished AYLUL invocation, with the provider metadata it ran under.
pub struct UsageRecord {
    pub operation_id: String,
    pub thread_id: String,
    pub agent_slug: String,
    pub provider_slug: String,
    pub provider_name: String,
    pub label: Option<String>,
    pub preset: Option<String>,
    pub model: String,
    /// `None` when it reported none.
    pub tokens: Option<TokenCounts>,
    /// The reported amount and its currency, before the pricing rule.
    pub cost: Option<(f64, String)>,
}

/// One ended turn of a project's session.
pub struct ProjectTurnRecord {
    pub operation_id: String,
    pub thread_id: String,
    pub project_id: String,
    pub project_name: String,
    pub session: ProjectSession,
    pub harness: String,
    pub model: String,
    /// Whether it is known to have run on a subscription.
    pub on_subscription: bool,
    /// `None` when it reported none.
    pub tokens: Option<TokenCounts>,
}

/// One turn's counters as they are stored.
pub(super) struct StoredCounts {
    pub(super) input: Option<i64>,
    pub(super) output: Option<i64>,
    pub(super) cached_read: Option<i64>,
    pub(super) cached_write: Option<i64>,
}

/// One stored AYLUL measurement, as a report reads it.
pub(super) struct UsageRow {
    pub(super) recorded_at: String,
    pub(super) operation_id: String,
    pub(super) provider_slug: String,
    pub(super) provider_name: String,
    pub(super) label: Option<String>,
    pub(super) preset: Option<String>,
    pub(super) model: String,
    pub(super) counts: StoredCounts,
    pub(super) cost: Option<f64>,
    pub(super) currency: Option<String>,
}

/// One stored project turn, as a report reads it.
pub(super) struct ProjectTurnRow {
    pub(super) recorded_at: String,
    pub(super) operation_id: String,
    pub(super) project_id: String,
    pub(super) project_name: String,
    pub(super) session: String,
    pub(super) harness: String,
    pub(super) model: String,
    pub(super) on_subscription: bool,
    pub(super) counts: StoredCounts,
}
