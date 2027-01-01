//! Reported turn usage values.
use std::ops::AddAssign;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::HarnessEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
pub struct Spent {
    #[schema(required)]
    pub tokens: Option<Tokens>,
    #[schema(required)]
    pub tool_calls: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

impl AddAssign for Tokens {
    fn add_assign(&mut self, other: Self) {
        self.input = self.input.saturating_add(other.input);
        self.output = self.output.saturating_add(other.output);
        self.cache_read = self.cache_read.saturating_add(other.cache_read);
        self.cache_write = self.cache_write.saturating_add(other.cache_write);
    }
}

/// What the harness reported about a turn, trusting only its last usage report
/// because the first `size` is a guess. Unreported values are not estimated.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TurnObservation {
    pub token_usage: Option<TurnUsage>,
    /// The harness session the turn ran in (`native_session_id`).
    pub native_session_id: Option<String>,
    pub observed_model: Option<String>,
    pub context_used: Option<u64>,
    pub context_window: Option<u64>,
}

impl TurnObservation {
    /// From the turn's last `Usage`, or nothing when it reported none. A
    /// `size` of 0 is no usable window.
    pub fn from_usage(last: Option<&HarnessEvent>) -> Self {
        match last {
            Some(HarnessEvent::Usage {
                used, size, model, ..
            }) => Self {
                token_usage: None,
                native_session_id: None,
                observed_model: model.clone(),
                context_used: Some(*used),
                context_window: (*size > 0).then_some(*size),
            },
            _ => Self::default(),
        }
    }
}

/// Cumulative cost reported by a session, distinct from context usage.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UsageCost {
    pub amount: f64,
    pub currency: String,
}

/// Raw end-turn counters. They do not come from context notifications.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    #[serde(default)]
    pub cached_read_tokens: u64,
    #[serde(default)]
    pub cached_write_tokens: u64,
    pub total_tokens: u64,
    #[serde(default)]
    pub cost: Option<UsageCost>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_observation_without_a_size_reports_no_window() {
        let u = HarnessEvent::Usage {
            used: 10,
            size: 0,
            model: None,
            rate_limit: None,
            cost: None,
        };
        let o = TurnObservation::from_usage(Some(&u));
        assert_eq!((o.context_used, o.context_window), (Some(10), None));
        assert_eq!(TurnObservation::from_usage(None).context_used, None);
    }
}
