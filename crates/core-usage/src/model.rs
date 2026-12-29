//! Usage report shapes, and the measurements one invocation records.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct UsageReport {
    pub totals: UsageTotals,
    /// Every local day the period touches, in order, empty ones too.
    pub days: Vec<UsageDay>,
    /// Most tokens first, ties by slug.
    pub agents: Vec<UsageAgent>,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct UsageDay {
    /// `YYYY-MM-DD` in the asked time zone.
    pub date: String,
    pub totals: UsageTotals,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct UsageAgent {
    pub agent_slug: String,
    pub totals: UsageTotals,
    /// Most tokens first, ties by provider slug, then model.
    pub models: Vec<UsageAgentModel>,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct UsageAgentModel {
    pub model: String,
    pub provider_slug: String,
    /// The provider's name and label on its latest turn in the period.
    pub provider_name: String,
    pub label: Option<String>,
    pub totals: UsageTotals,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct UsageTotals {
    pub turns: u64,
    /// Turns whose counters are all zero or missing.
    pub turns_without_tokens: u64,
    /// Input neither read from nor written to the cache.
    pub tokens_in: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub tokens_out: u64,
    /// Null when no turn here has a price.
    pub cost: Option<UsageCost>,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct UsageCost {
    pub amount: f64,
    pub currency: String,
    /// At least one amount in it is Shadows' estimate from list prices.
    pub estimated: bool,
    /// Turns that used tokens and are not in `amount`, as their price is not known.
    pub unpriced_turns: u64,
}

/// One finished invocation's counters, with the provider metadata it ran under.
pub struct UsageRecord {
    pub operation_id: String,
    pub thread_id: String,
    pub agent_slug: String,
    pub provider_slug: String,
    pub provider_name: String,
    pub label: Option<String>,
    pub preset: Option<String>,
    pub model: String,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cached_read_tokens: Option<u64>,
    pub cached_write_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
    /// The reported amount and its currency, before the cost rule.
    pub cost: Option<(f64, String)>,
}

/// One stored measurement, as a report reads it.
pub(super) struct UsageRow {
    pub(super) recorded_at: String,
    pub(super) operation_id: String,
    pub(super) agent_slug: String,
    pub(super) provider_slug: String,
    pub(super) provider_name: String,
    pub(super) label: Option<String>,
    pub(super) preset: Option<String>,
    pub(super) model: String,
    pub(super) input_tokens: Option<i64>,
    pub(super) output_tokens: Option<i64>,
    pub(super) cached_read_tokens: Option<i64>,
    pub(super) cached_write_tokens: Option<i64>,
    pub(super) cost: Option<f64>,
    pub(super) currency: Option<String>,
}
