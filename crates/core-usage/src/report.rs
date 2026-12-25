//! Grouping AYLUL's measurements by provider and model, without mutable-provider joins.
use super::Usage;
use super::model::{ModelUsage, ProviderUsage, StoredCounts, UsageRow};
use core_db::StorageError;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/// The half-open period of one report.
#[derive(Clone, Copy)]
pub(super) struct Period {
    pub(super) from: OffsetDateTime,
    pub(super) to: OffsetDateTime,
}

impl Period {
    /// When a row was recorded, if that lies exactly inside the period.
    pub(super) fn when(self, recorded_at: &str) -> Result<Option<OffsetDateTime>, StorageError> {
        let when = OffsetDateTime::parse(recorded_at, &Rfc3339)
            .map_err(|_| StorageError::Unavailable("invalid usage timestamp".into()))?;
        Ok((when >= self.from && when < self.to).then_some(when))
    }
}

/// The tokens one turn read and wrote.
#[derive(Clone, Copy, Default)]
pub(super) struct Spent {
    pub(super) input: u64,
    pub(super) output: u64,
}

impl StoredCounts {
    /// Every token in, the cached ones once, and every token out. `None` for a turn that gave no
    /// numbers: a program that measured nothing may say zero for everything, and no turn of a
    /// model costs that.
    pub(super) fn spent(&self) -> Result<Option<Spent>, StorageError> {
        let number = |value: Option<i64>| {
            u64::try_from(value.unwrap_or(0))
                .map_err(|_| StorageError::Unavailable("invalid usage count".into()))
        };
        let input = number(self.input)?
            .checked_add(number(self.cached_read)?)
            .and_then(|n| n.checked_add(number(self.cached_write).ok()?))
            .ok_or_else(|| StorageError::Unavailable("usage count overflow".into()))?;
        let output = number(self.output)?;
        Ok((input > 0 || output > 0).then_some(Spent { input, output }))
    }
}

pub(super) fn added(total: u64, more: u64) -> Result<u64, StorageError> {
    total
        .checked_add(more)
        .ok_or_else(|| StorageError::Unavailable("usage total exceeds report capacity".into()))
}

/// Puts the largest token total first. Equal ones keep the order of their groups' keys.
pub(super) fn largest_first<T>(rows: &mut [T], tokens: impl Fn(&T) -> (u64, u64)) {
    rows.sort_by_key(|row| {
        let (input, output) = tokens(row);
        Reverse(u128::from(input) + u128::from(output))
    });
}

#[derive(Default)]
struct Totals {
    requests: u64,
    unreported: u64,
    spent: Spent,
    cost: Option<f64>,
    complete: bool,
}

impl Totals {
    fn add(&mut self, spent: Option<Spent>, cost: Option<f64>) -> Result<(), StorageError> {
        if self.requests == 0 {
            self.complete = true;
        }
        self.requests = added(self.requests, 1)?;
        self.unreported = added(self.unreported, u64::from(spent.is_none()))?;
        let spent = spent.unwrap_or_default();
        self.spent.input = added(self.spent.input, spent.input)?;
        self.spent.output = added(self.spent.output, spent.output)?;
        self.complete &= cost.is_some();
        self.cost = if self.complete {
            Some(self.cost.unwrap_or(0.0) + cost.unwrap_or(0.0))
        } else {
            None
        };
        if self.cost.is_some_and(|v| !v.is_finite()) {
            self.cost = None;
            self.complete = false;
        }
        Ok(())
    }
}

/// A provider's totals and the metadata of its latest row, by recorded time then operation id.
type ProviderGroup = (Totals, String, Option<String>, OffsetDateTime, String);

/// One report's running groups, fed one row at a time in recorded order, so a long period
/// is never held in memory.
pub(super) struct Accumulator {
    period: Period,
    providers: BTreeMap<String, ProviderGroup>,
    models: BTreeMap<(String, String), Totals>,
}

impl Accumulator {
    pub(super) fn new(period: Period) -> Self {
        Self {
            period,
            providers: BTreeMap::new(),
            models: BTreeMap::new(),
        }
    }

    /// Adds one row when it lies exactly inside the period.
    pub(super) fn push(&mut self, row: UsageRow) -> Result<(), StorageError> {
        let Some(when) = self.period.when(&row.recorded_at)? else {
            return Ok(());
        };
        let spent = row.counts.spent()?;
        let cost = row
            .cost
            .and_then(|v| Usage::trusted_cost(row.preset.as_deref(), row.currency.as_deref(), v));
        let UsageRow {
            provider_slug: slug,
            operation_id: op,
            provider_name: name,
            label,
            model,
            ..
        } = row;
        let entry = self.providers.entry(slug.clone()).or_insert_with(|| {
            (
                Totals::default(),
                name.clone(),
                label.clone(),
                when,
                op.clone(),
            )
        });
        entry.0.add(spent, cost)?;
        if (when, &op) > (entry.3, &entry.4) {
            *entry = (std::mem::take(&mut entry.0), name, label, when, op);
        }
        self.models
            .entry((slug, model))
            .or_default()
            .add(spent, cost)
    }

    /// The groups, largest token total first, ties by key.
    pub(super) fn finish(self) -> (Vec<ProviderUsage>, Vec<ModelUsage>) {
        let mut by_provider: Vec<_> = self
            .providers
            .into_iter()
            .map(|(slug, (t, name, label, _, _))| ProviderUsage {
                provider_slug: slug,
                provider_name: name,
                label,
                requests: t.requests,
                unreported: t.unreported,
                tokens_in: t.spent.input,
                tokens_out: t.spent.output,
                cost: t.cost,
                currency: t.cost.map(|_| "USD".into()),
            })
            .collect();
        let mut by_model: Vec<_> = self
            .models
            .into_iter()
            .map(|((slug, model), t)| ModelUsage {
                provider_slug: slug,
                model,
                requests: t.requests,
                unreported: t.unreported,
                tokens_in: t.spent.input,
                tokens_out: t.spent.output,
                cost: t.cost,
                currency: t.cost.map(|_| "USD".into()),
            })
            .collect();
        largest_first(&mut by_provider, |row| (row.tokens_in, row.tokens_out));
        largest_first(&mut by_model, |row| (row.tokens_in, row.tokens_out));
        (by_provider, by_model)
    }
}
