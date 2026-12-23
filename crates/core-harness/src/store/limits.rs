//! Latest reported account limit windows, and the account each CLI was last seen on.
use super::HarnessStore;
use core_db::{Storage, StorageError};
use shadows_agent::AccountKey;
use shadows_agent::events::{AccountLimits, LimitCut, LimitWindow};
use sqlx::SqliteConnection;
type LimitRow = (Option<f64>, Option<i64>, Option<f64>, Option<i64>, String);

fn window(utilization: Option<f64>, resets_at: Option<i64>) -> Option<LimitWindow> {
    Some(LimitWindow {
        utilization: utilization?,
        resets_at: resets_at?,
    })
}

/// An account as its rows are keyed; an unknown one has a row of its own.
pub(crate) fn keyed(account: Option<&AccountKey>) -> String {
    account.map_or_else(String::new, |a| a.as_str().to_owned())
}

impl HarnessStore {
    /// The latest limits `account` of `kind` reported, with when they were observed.
    pub async fn latest_limits(
        &self,
        kind: &str,
        account: Option<&AccountKey>,
    ) -> Result<Option<AccountLimits>, StorageError> {
        let row: Option<LimitRow> = sqlx::query_as(
            "SELECT five_hour_utilization, five_hour_resets_at,
                    seven_day_utilization, seven_day_resets_at, observed_at
               FROM harness_limit WHERE harness_kind = ? AND account = ?",
        )
        .bind(kind)
        .bind(keyed(account))
        .fetch_optional(self.storage.reader())
        .await?;
        Ok(row.map(|r| AccountLimits {
            five_hour: window(r.0, r.1),
            seven_day: window(r.2, r.3),
            observed_at: r.4,
        }))
    }

    /// The latest limits of the account `kind` was last seen signed in to; `None` when
    /// it was never seen on one, or that one reported nothing.
    pub async fn seen_limits(&self, kind: &str) -> Result<Option<AccountLimits>, StorageError> {
        let seen: Option<String> =
            sqlx::query_scalar("SELECT account FROM harness_account WHERE harness_kind = ?")
                .bind(kind)
                .fetch_optional(self.storage.reader())
                .await?;
        match seen {
            Some(account) => {
                let account = AccountKey::from_recorded(account);
                self.latest_limits(kind, account.as_ref()).await
            }
            None => Ok(None),
        }
    }

    /// Keeps `account` as the one `kind` was last seen signed in to; the latest wins.
    pub async fn see_account(
        &self,
        kind: &str,
        account: Option<&AccountKey>,
    ) -> Result<(), StorageError> {
        let (kind, account) = (kind.to_string(), keyed(account));
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO harness_account (harness_kind, account, seen_at)
                         VALUES (?,?,?)
                         ON CONFLICT (harness_kind) DO UPDATE SET
                           account = excluded.account, seen_at = excluded.seen_at",
                    )
                    .bind(&kind)
                    .bind(&account)
                    .bind(Storage::now())
                    .execute(&mut *conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// Records the limits `account` of `kind` just reported; the latest wins.
    pub async fn record_limits(
        &self,
        kind: &str,
        account: Option<&AccountKey>,
        limits: &AccountLimits,
    ) -> Result<(), StorageError> {
        let (kind, account, l) = (kind.to_string(), keyed(account), limits.clone());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    let (five, seven) = (l.five_hour.as_ref(), l.seven_day.as_ref());
                    sqlx::query(
                        "INSERT INTO harness_limit
                       (harness_kind, account, five_hour_utilization, five_hour_resets_at,
                        seven_day_utilization, seven_day_resets_at, observed_at)
                     VALUES (?,?,?,?,?,?,?)
                     ON CONFLICT (harness_kind, account) DO UPDATE SET
                       five_hour_utilization = excluded.five_hour_utilization,
                       five_hour_resets_at = excluded.five_hour_resets_at,
                       seven_day_utilization = excluded.seven_day_utilization,
                       seven_day_resets_at = excluded.seven_day_resets_at,
                       observed_at = excluded.observed_at",
                    )
                    .bind(&kind)
                    .bind(&account)
                    .bind(five.map(|w| w.utilization))
                    .bind(five.map(|w| w.resets_at))
                    .bind(seven.map(|w| w.utilization))
                    .bind(seven.map(|w| w.resets_at))
                    .bind(&l.observed_at)
                    .execute(&mut *conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }
}

impl HarnessStore {
    pub(crate) async fn begin_wait_in(
        conn: &mut SqliteConnection,
        operation: &core_operations::OperationId,
        cut: &LimitCut,
        ts: &str,
    ) -> Result<(), StorageError> {
        // A turn with no invocation ran on no account.
        let origin = Self::invocation_origin_in(conn, operation.as_str()).await?;
        let Some((kind, account, _)) = origin else {
            return Ok(());
        };
        sqlx::query(
            "INSERT INTO account_wait (harness_kind, account, operation_id, limit_json, cut_at)
             VALUES (?,?,?,?,?)
             ON CONFLICT (harness_kind, account) DO UPDATE SET
               operation_id = excluded.operation_id, limit_json = excluded.limit_json,
               cut_at = excluded.cut_at",
        )
        .bind(kind)
        .bind(account)
        .bind(operation.as_str())
        .bind(serde_json::to_string(cut)?)
        .bind(ts)
        .execute(conn)
        .await?;
        Ok(())
    }

    /// Ends the account's wait when its cut came before `begun_at`.
    pub(crate) async fn end_wait_in(
        conn: &mut SqliteConnection,
        kind: &str,
        account: &str,
        begun_at: &str,
    ) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM account_wait WHERE harness_kind=? AND account=? AND cut_at < ?")
            .bind(kind)
            .bind(account)
            .bind(begun_at)
            .execute(conn)
            .await?;
        Ok(())
    }

    /// The account's cut and when it came, while it waits.
    pub(crate) async fn wait_in(
        conn: &mut SqliteConnection,
        kind: &str,
        account: Option<&AccountKey>,
    ) -> Result<Option<(LimitCut, String)>, StorageError> {
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT limit_json, cut_at FROM account_wait WHERE harness_kind=? AND account=?",
        )
        .bind(kind)
        .bind(keyed(account))
        .fetch_optional(conn)
        .await?;
        row.map(|(cut, at)| Ok((serde_json::from_str(&cut)?, at)))
            .transpose()
    }
}
