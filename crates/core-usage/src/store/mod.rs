//! SQL for measured usage rows.
use super::model::{ProjectTurnRecord, ProjectTurnRow, StoredCounts, UsageRecord, UsageRow};
use super::report::Period;
use core_db::{Storage, StorageError};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection};
use std::sync::Arc;
use time::format_description::well_known::Rfc3339;

const AYLUL_ROWS: &str = "SELECT * FROM aylul_usage
    WHERE julianday(recorded_at)>=julianday(?) AND julianday(recorded_at)<=julianday(?)
    ORDER BY recorded_at,operation_id";
const PROJECT_ROWS: &str = "SELECT * FROM project_usage
    WHERE julianday(recorded_at)>=julianday(?) AND julianday(recorded_at)<=julianday(?)
    ORDER BY recorded_at,operation_id";

/// The service's SQL, over the shared storage handle.
pub(super) struct UsageStore {
    storage: Arc<Storage>,
}

impl UsageStore {
    pub(super) fn new(storage: Arc<Storage>) -> Self {
        Self { storage }
    }

    /// AYLUL's rows that may lie in the period, as `candidates` reads them.
    pub(super) async fn for_each_candidate(
        &self,
        period: Period,
        mut each: impl FnMut(UsageRow) -> Result<(), StorageError> + Send,
    ) -> Result<(), StorageError> {
        self.candidates(AYLUL_ROWS, period, move |row| {
            Ok(each(UsageRow {
                recorded_at: row.try_get("recorded_at")?,
                operation_id: row.try_get("operation_id")?,
                provider_slug: row.try_get("provider_slug")?,
                provider_name: row.try_get("provider_name")?,
                label: row.try_get("label")?,
                preset: row.try_get("preset")?,
                model: row.try_get("model")?,
                counts: Self::counts(row)?,
                cost: row.try_get("cost")?,
                currency: row.try_get("currency")?,
            }))
        })
        .await
    }

    /// The project turns that may lie in the period, as `candidates` reads them.
    pub(super) async fn for_each_project_turn(
        &self,
        period: Period,
        mut each: impl FnMut(ProjectTurnRow) -> Result<(), StorageError> + Send,
    ) -> Result<(), StorageError> {
        self.candidates(PROJECT_ROWS, period, move |row| {
            Ok(each(ProjectTurnRow {
                recorded_at: row.try_get("recorded_at")?,
                operation_id: row.try_get("operation_id")?,
                project_id: row.try_get("project_id")?,
                project_name: row.try_get("project_name")?,
                session: row.try_get("session")?,
                harness: row.try_get("harness")?,
                model: row.try_get("model")?,
                on_subscription: row.try_get("on_subscription")?,
                counts: Self::counts(row)?,
            }))
        })
        .await
    }

    fn counts(row: &SqliteRow) -> Result<StoredCounts, sqlx::Error> {
        Ok(StoredCounts {
            input: row.try_get("input_tokens")?,
            output: row.try_get("output_tokens")?,
            cached_read: row.try_get("cached_read_tokens")?,
            cached_write: row.try_get("cached_write_tokens")?,
        })
    }

    /// Hands `each` the rows recorded within a second of the period, in recorded order, one
    /// at a time as SQLite returns them, so a report never holds its period in memory. SQLite
    /// narrows the candidates; the report keeps exact RFC3339 fractional endpoints. The first
    /// error from `each` stops the read and is returned.
    async fn candidates(
        &self,
        rows: &'static str,
        period: Period,
        mut each: impl FnMut(&SqliteRow) -> Result<Result<(), StorageError>, sqlx::Error> + Send,
    ) -> Result<(), StorageError> {
        let Period { from, to } = period;
        let second = time::Duration::seconds(1);
        let lower = (from.checked_sub(second).unwrap_or(from))
            .format(&Rfc3339)
            .map_err(|_| StorageError::Unavailable("usage period".into()))?;
        let upper = (to.checked_add(second).unwrap_or(to))
            .format(&Rfc3339)
            .map_err(|_| StorageError::Unavailable("usage period".into()))?;
        let mut refused = None;
        // Each row maps to `()`, so the collected vector never allocates.
        let read = sqlx::query(rows)
            .bind(lower)
            .bind(upper)
            .try_map(|row: SqliteRow| {
                each(&row)?.map_err(|error| {
                    refused = Some(error);
                    sqlx::Error::RowNotFound
                })
            })
            .fetch_all(self.storage.reader())
            .await;
        match refused {
            Some(error) => Err(error),
            None => read.map(drop).map_err(Into::into),
        }
    }

    /// When this database began to count the project turns.
    pub(super) async fn project_turns_since(&self) -> Result<String, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT at FROM project_usage_since WHERE id=1")
                .fetch_one(self.storage.reader())
                .await?,
        )
    }

    fn stored(value: Option<u64>) -> Result<Option<i64>, StorageError> {
        value
            .map(i64::try_from)
            .transpose()
            .map_err(|_| StorageError::Unavailable("usage count exceeds storage capacity".into()))
    }

    pub(super) async fn insert_in(
        conn: &mut SqliteConnection,
        record: &UsageRecord,
        ts: &str,
    ) -> Result<(), StorageError> {
        let tokens = record.tokens.as_ref();
        sqlx::query(
            "INSERT INTO aylul_usage
            (operation_id,thread_id,agent_slug,provider_slug,provider_name,label,preset,model,
             input_tokens,output_tokens,cached_read_tokens,cached_write_tokens,total_tokens,
             cost,currency,recorded_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(&record.operation_id)
        .bind(&record.thread_id)
        .bind(&record.agent_slug)
        .bind(&record.provider_slug)
        .bind(&record.provider_name)
        .bind(&record.label)
        .bind(&record.preset)
        .bind(&record.model)
        .bind(Self::stored(tokens.map(|t| t.input))?)
        .bind(Self::stored(tokens.map(|t| t.output))?)
        .bind(Self::stored(tokens.map(|t| t.cached_read))?)
        .bind(Self::stored(tokens.map(|t| t.cached_write))?)
        .bind(Self::stored(tokens.map(|t| t.total))?)
        .bind(record.cost.as_ref().map(|c| c.0))
        .bind(record.cost.as_ref().map(|c| c.1.as_str()))
        .bind(ts)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub(super) async fn insert_project_turn_in(
        conn: &mut SqliteConnection,
        record: &ProjectTurnRecord,
        ts: &str,
    ) -> Result<(), StorageError> {
        let tokens = record.tokens.as_ref();
        sqlx::query(
            "INSERT INTO project_usage
            (operation_id,thread_id,project_id,project_name,session,harness,model,on_subscription,
             input_tokens,output_tokens,cached_read_tokens,cached_write_tokens,total_tokens,
             recorded_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(&record.operation_id)
        .bind(&record.thread_id)
        .bind(&record.project_id)
        .bind(&record.project_name)
        .bind(record.session.as_str())
        .bind(&record.harness)
        .bind(&record.model)
        .bind(record.on_subscription)
        .bind(Self::stored(tokens.map(|t| t.input))?)
        .bind(Self::stored(tokens.map(|t| t.output))?)
        .bind(Self::stored(tokens.map(|t| t.cached_read))?)
        .bind(Self::stored(tokens.map(|t| t.cached_write))?)
        .bind(Self::stored(tokens.map(|t| t.total))?)
        .bind(ts)
        .execute(conn)
        .await?;
        Ok(())
    }
}
