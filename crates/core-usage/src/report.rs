//! Grouping historical measurements by local day and by assistant, without mutable joins.
use super::model::{
    UsageAgent, UsageAgentModel, UsageCost, UsageDay, UsageReport, UsageRow, UsageTotals,
};
use super::prices::{self, Counters};
use super::{Usage, UsageError};
use core_db::StorageError;
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use std::collections::BTreeMap;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/// What one turn cost, as far as anyone can say.
#[derive(Clone, Copy)]
enum TurnCost {
    Reported(f64),
    Estimated(f64),
    /// It used no tokens, so there is nothing to price.
    Nothing,
    Unpriced,
}

impl TurnCost {
    fn of(row: &UsageRow, turn: Counters) -> Self {
        let reported = row.cost.and_then(|amount| {
            Usage::trusted_cost(row.preset.as_deref(), row.currency.as_deref(), amount)
        });
        match reported {
            Some(amount) => Self::Reported(amount),
            None if turn.is_empty() => Self::Nothing,
            None => prices::estimate(row, turn).map_or(Self::Unpriced, Self::Estimated),
        }
    }
}

#[derive(Default)]
struct Totals {
    turns: u64,
    without_tokens: u64,
    input: u64,
    cache_read: u64,
    cache_write: u64,
    output: u64,
    amount: Option<f64>,
    estimated: bool,
    unpriced: u64,
}

impl Totals {
    fn add(&mut self, turn: Counters, cost: TurnCost) -> Result<(), StorageError> {
        let add = |total: &mut u64, more: u64| {
            *total = total.checked_add(more).ok_or_else(|| {
                StorageError::Unavailable("usage total exceeds report capacity".into())
            })?;
            Ok::<_, StorageError>(())
        };
        add(&mut self.turns, 1)?;
        add(&mut self.without_tokens, u64::from(turn.is_empty()))?;
        add(&mut self.input, turn.input)?;
        add(&mut self.cache_read, turn.cache_read)?;
        add(&mut self.cache_write, turn.cache_write)?;
        add(&mut self.output, turn.output)?;
        let (amount, estimated) = match cost {
            TurnCost::Reported(amount) => (amount, false),
            TurnCost::Estimated(amount) => (amount, true),
            TurnCost::Nothing => return Ok(()),
            TurnCost::Unpriced => return add(&mut self.unpriced, 1),
        };
        let sum = self.amount.unwrap_or(0.0) + amount;
        if !sum.is_finite() {
            return add(&mut self.unpriced, 1);
        }
        self.amount = Some(sum);
        self.estimated |= estimated;
        Ok(())
    }

    fn finish(self) -> UsageTotals {
        UsageTotals {
            turns: self.turns,
            turns_without_tokens: self.without_tokens,
            tokens_in: self.input,
            cache_read: self.cache_read,
            cache_write: self.cache_write,
            tokens_out: self.output,
            cost: self.amount.map(|amount| UsageCost {
                amount,
                currency: "USD".into(),
                estimated: self.estimated,
                unpriced_turns: self.unpriced,
            }),
        }
    }
}

fn all_tokens(totals: &UsageTotals) -> u128 {
    [
        totals.tokens_in,
        totals.cache_read,
        totals.cache_write,
        totals.tokens_out,
    ]
    .into_iter()
    .map(u128::from)
    .sum()
}

/// A provider's name and label on its latest row, by recorded time then operation id.
struct Provider {
    name: String,
    label: Option<String>,
    latest: (OffsetDateTime, String),
}

#[derive(Default)]
struct Agent {
    totals: Totals,
    /// By provider slug, then model.
    models: BTreeMap<(String, String), Totals>,
}

/// One report's running groups, fed one row at a time in recorded order, so a long period
/// is never held in memory.
pub(super) struct Accumulator {
    from: OffsetDateTime,
    to: OffsetDateTime,
    zone: TimeZone,
    totals: Totals,
    /// Every local day the period touches, from the start.
    days: BTreeMap<Date, Totals>,
    agents: BTreeMap<String, Agent>,
    providers: BTreeMap<String, Provider>,
}

/// The day `when` falls on in `zone`, or `None` outside the calendar.
fn local_day(when: OffsetDateTime, zone: &TimeZone) -> Option<Date> {
    let at = Timestamp::from_nanosecond(when.unix_timestamp_nanos()).ok()?;
    Some(zone.to_datetime(at).date())
}

impl Accumulator {
    /// A report over `[from, to)`, which the caller has checked is not empty.
    pub(super) fn new(
        from: OffsetDateTime,
        to: OffsetDateTime,
        zone: TimeZone,
    ) -> Result<Self, UsageError> {
        // The period ends before `to`, so a `to` at midnight does not touch its day.
        let last = local_day(to - time::Duration::NANOSECOND, &zone);
        let (Some(first), Some(last)) = (local_day(from, &zone), last) else {
            return Err(UsageError::InvalidPeriod);
        };
        let days = std::iter::successors(Some(first), |day| day.tomorrow().ok())
            .take_while(|day| *day <= last)
            .map(|day| (day, Totals::default()))
            .collect();
        Ok(Self {
            from,
            to,
            zone,
            totals: Totals::default(),
            days,
            agents: BTreeMap::new(),
            providers: BTreeMap::new(),
        })
    }

    /// Adds one row when it lies exactly inside `[from, to)`.
    pub(super) fn push(&mut self, row: UsageRow) -> Result<(), StorageError> {
        let invalid_time = || StorageError::Unavailable("invalid usage timestamp".into());
        let when = OffsetDateTime::parse(&row.recorded_at, &Rfc3339).map_err(|_| invalid_time())?;
        if when < self.from || when >= self.to {
            return Ok(());
        }
        let number = |value: Option<i64>| -> Result<u64, StorageError> {
            u64::try_from(value.unwrap_or(0))
                .map_err(|_| StorageError::Unavailable("invalid usage count".into()))
        };
        let turn = Counters {
            input: number(row.input_tokens)?,
            cache_read: number(row.cached_read_tokens)?,
            cache_write: number(row.cached_write_tokens)?,
            output: number(row.output_tokens)?,
        };
        let cost = TurnCost::of(&row, turn);
        let day = local_day(when, &self.zone).ok_or_else(invalid_time)?;
        self.totals.add(turn, cost)?;
        self.days.entry(day).or_default().add(turn, cost)?;
        let agent = self.agents.entry(row.agent_slug).or_default();
        agent.totals.add(turn, cost)?;
        agent
            .models
            .entry((row.provider_slug.clone(), row.model))
            .or_default()
            .add(turn, cost)?;
        let latest = (when, row.operation_id);
        if (self.providers.get(&row.provider_slug)).is_none_or(|known| known.latest < latest) {
            self.providers.insert(
                row.provider_slug,
                Provider {
                    name: row.provider_name,
                    label: row.label,
                    latest,
                },
            );
        }
        Ok(())
    }

    /// The days in order, and the assistants and their models with the most tokens first,
    /// ties by key.
    pub(super) fn finish(self) -> UsageReport {
        let Self {
            totals,
            days,
            agents,
            providers,
            ..
        } = self;
        let models = |models: BTreeMap<(String, String), Totals>| {
            let mut models: Vec<_> = models
                .into_iter()
                .map(|((provider_slug, model), totals)| {
                    let provider = &providers[&provider_slug];
                    UsageAgentModel {
                        model,
                        provider_name: provider.name.clone(),
                        label: provider.label.clone(),
                        provider_slug,
                        totals: totals.finish(),
                    }
                })
                .collect();
            // Stable, over groups already in key order.
            models.sort_by_key(|group| std::cmp::Reverse(all_tokens(&group.totals)));
            models
        };
        let mut agents: Vec<_> = agents
            .into_iter()
            .map(|(agent_slug, agent)| UsageAgent {
                agent_slug,
                totals: agent.totals.finish(),
                models: models(agent.models),
            })
            .collect();
        agents.sort_by_key(|group| std::cmp::Reverse(all_tokens(&group.totals)));
        UsageReport {
            totals: totals.finish(),
            days: days
                .into_iter()
                .map(|(date, totals)| UsageDay {
                    date: date.to_string(),
                    totals: totals.finish(),
                })
                .collect(),
            agents,
        }
    }
}
