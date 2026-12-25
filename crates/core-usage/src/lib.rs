//! Measured usage: what each ended turn consumed, and reports over a period. AYLUL's turns and
//! the project turns are kept apart, so none is ever in the other's total.
mod model;
mod projects;
mod report;
mod store;

pub use model::{
    AgentUsage, ModelUsage, ProjectSession, ProjectTurns, ProjectUsage, ProviderUsage,
    SessionUsage, TurnTotals, UsageReport,
};
pub use model::{ProjectTurnRecord, TokenCounts, UsageRecord};

mod error;
use core_db::{Storage, StorageError};
pub use error::UsageError;
use sqlx::SqliteConnection;
use std::sync::Arc;
use store::UsageStore;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub struct Usage {
    store: UsageStore,
}

impl Usage {
    pub fn new(storage: Arc<Storage>) -> Self {
        Self {
            store: UsageStore::new(storage),
        }
    }

    /// Aggregates the measurements recorded in the half-open period `[from, to)`.
    pub async fn usage(&self, from: &str, to: &str) -> Result<UsageReport, UsageError> {
        let invalid = || UsageError::InvalidPeriod;
        let from = OffsetDateTime::parse(from, &Rfc3339).map_err(|_| invalid())?;
        let to = OffsetDateTime::parse(to, &Rfc3339).map_err(|_| invalid())?;
        if from >= to {
            return Err(invalid());
        }
        let period = report::Period { from, to };
        let mut aylul = report::Accumulator::new(period);
        self.store
            .for_each_candidate(period, |row| aylul.push(row))
            .await?;
        let mut projects = projects::ProjectAccumulator::new(period);
        self.store
            .for_each_project_turn(period, |row| projects.push(row))
            .await?;
        let (by_provider, by_model) = aylul.finish();
        Ok(UsageReport {
            by_provider,
            by_model,
            project_turns: projects.finish(self.store.project_turns_since().await?),
        })
    }

    /// Records one finished AYLUL invocation inside the caller's write. Its cost is kept only
    /// when trusted.
    pub async fn record_in(
        conn: &mut SqliteConnection,
        mut record: UsageRecord,
        ts: &str,
    ) -> Result<(), StorageError> {
        record.cost = record.cost.filter(|(amount, currency)| {
            Self::trusted_cost(record.preset.as_deref(), Some(currency), *amount).is_some()
        });
        UsageStore::insert_in(conn, &record, ts).await
    }

    /// Records one ended project turn inside the caller's write.
    pub async fn record_project_turn_in(
        conn: &mut SqliteConnection,
        record: ProjectTurnRecord,
        ts: &str,
    ) -> Result<(), StorageError> {
        UsageStore::insert_project_turn_in(conn, &record, ts).await
    }

    /// The one pricing rule: only Anthropic's finite, non-negative USD cost is trusted.
    fn trusted_cost(preset: Option<&str>, currency: Option<&str>, amount: f64) -> Option<f64> {
        (preset == Some("anthropic")
            && currency == Some("USD")
            && amount.is_finite()
            && amount >= 0.0)
            .then_some(amount)
    }
}
