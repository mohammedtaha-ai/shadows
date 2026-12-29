//! Anthropic's list prices, and the estimate for a turn whose cost was not reported.
//!
//! Read on 2026-12-30 from
//! <https://platform.claude.com/docs/en/about-claude/pricing>. The cache write price is the
//! 5-minute one, which is the cache our own engine writes.
use super::model::UsageRow;

/// USD for a million tokens.
struct Price {
    input: f64,
    cache_write: f64,
    cache_read: f64,
    output: f64,
}

const fn price(input: f64, cache_write: f64, cache_read: f64, output: f64) -> Price {
    Price {
        input,
        cache_write,
        cache_read,
        output,
    }
}

/// Over this much input `claude-haiku-5-5` is priced by the size of each request, which a
/// turn's row does not hold.
const HAIKU_5_5_MAX_INPUT: u64 = 100_000;

/// The price of exactly this model, or `None`. A similar name is never taken for it.
fn listed(model: &str, all_input: u64) -> Option<Price> {
    Some(match model {
        "claude-fable-5-2" => price(8.0, 10.0, 0.20, 40.0),
        "claude-fable-5-1" => price(10.0, 12.50, 0.25, 50.0),
        "claude-fable-5" => price(10.0, 12.50, 1.0, 50.0),
        "claude-opus-5-6" | "claude-opus-5-5" => price(4.0, 5.0, 0.20, 20.0),
        "claude-opus-5" | "claude-opus-4-8" | "claude-opus-4-7" | "claude-opus-4-6" => {
            price(5.0, 6.25, 0.50, 25.0)
        }
        "claude-sonnet-5-6" | "claude-sonnet-5-5" => price(2.0, 2.50, 0.10, 10.0),
        "claude-sonnet-5" => price(2.0, 2.50, 0.20, 10.0),
        "claude-sonnet-4-6" => price(3.0, 3.75, 0.30, 15.0),
        "claude-haiku-4-5" => price(1.0, 1.25, 0.10, 5.0),
        "claude-haiku-5-5" if all_input <= HAIKU_5_5_MAX_INPUT => price(0.10, 0.125, 0.01, 0.50),
        _ => return None,
    })
}

/// What one turn's counters say, none of them counted twice.
#[derive(Clone, Copy)]
pub(super) struct Counters {
    pub(super) input: u64,
    pub(super) cache_read: u64,
    pub(super) cache_write: u64,
    pub(super) output: u64,
}

impl Counters {
    pub(super) fn is_empty(self) -> bool {
        self.input == 0 && self.cache_read == 0 && self.cache_write == 0 && self.output == 0
    }
}

/// The list price of a turn on Anthropic's own service, in USD.
pub(super) fn estimate(row: &UsageRow, turn: Counters) -> Option<f64> {
    if row.preset.as_deref() != Some("anthropic") {
        return None;
    }
    // `[1m]` is Claude Code's mark for a window of a million, not part of the name.
    let model = row.model.strip_suffix("[1m]").unwrap_or(&row.model);
    let all_input = turn
        .input
        .saturating_add(turn.cache_read)
        .saturating_add(turn.cache_write);
    let price = listed(model, all_input)?;
    let cost = |tokens: u64, per_million: f64| tokens as f64 * per_million / 1_000_000.0;
    Some(
        cost(turn.input, price.input)
            + cost(turn.cache_read, price.cache_read)
            + cost(turn.cache_write, price.cache_write)
            + cost(turn.output, price.output),
    )
}
