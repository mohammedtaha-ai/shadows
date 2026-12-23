//! One job: the wait a usage limit puts on an account.
//!
//! A cut turn's ending starts the wait of the account it ran on. Time passing does not
//! end it: only a turn the person began after the cut, completed on that account, does.
use core_db::StorageError;
use core_operations::OperationId;
use shadows_agent::AccountKey;
use shadows_agent::events::{AccountLimits, LimitCut};
use sqlx::SqliteConnection;

use super::store::HarnessStore;
use crate::{BegunBy, Harness};

impl Harness {
    /// The cut of a turn on `account` of `kind`, at `now` in Unix seconds. A reset the
    /// provider reported for this cut stands when it is still to come; otherwise the time
    /// is an estimate from that account's own windows, or none.
    pub async fn limit_cut(
        &self,
        kind: &str,
        account: Option<&AccountKey>,
        rejected_until: Option<i64>,
        now: i64,
    ) -> Result<LimitCut, StorageError> {
        let cut = |resets_at, reported| LimitCut {
            resets_at,
            reported,
            account: account.cloned(),
        };
        if let Some(at) = rejected_until.filter(|at| *at > now) {
            return Ok(cut(Some(at), true));
        }
        // The unknown account's row may hold several accounts' windows, so it says nothing.
        let limits = match account {
            Some(_) => self.store.latest_limits(kind, account).await?,
            None => None,
        };
        Ok(cut(limits.and_then(|l| Self::likely_reset(&l, now)), false))
    }

    /// Every full window must reset, so the latest of them; with none full, the fullest
    /// from 90%.
    fn likely_reset(limits: &AccountLimits, now: i64) -> Option<i64> {
        let open: Vec<_> = [&limits.five_hour, &limits.seven_day]
            .into_iter()
            .flatten()
            .filter(|window| window.resets_at > now)
            .collect();
        let full = open.iter().filter(|window| window.utilization >= 1.0);
        full.map(|window| window.resets_at).max().or_else(|| {
            open.iter()
                .filter(|window| window.utilization >= 0.9)
                .max_by(|a, b| a.utilization.total_cmp(&b.utilization))
                .map(|window| window.resets_at)
        })
    }

    /// Starts the wait of the account the cut turn ran on, in the write that ends the
    /// turn. A new cut on a waiting account moves its time on.
    pub async fn begin_wait_in(
        conn: &mut SqliteConnection,
        operation: &OperationId,
        cut: &LimitCut,
        ts: &str,
    ) -> Result<(), StorageError> {
        HarnessStore::begin_wait_in(conn, operation, cut, ts).await
    }

    /// Ends the wait of the account the completed turn ran on, when the person began that
    /// turn after the cut. It is judged by when the turn was recorded, not when it ran.
    pub async fn end_wait_in(
        conn: &mut SqliteConnection,
        operation: &OperationId,
    ) -> Result<(), StorageError> {
        let origin = HarnessStore::invocation_origin_in(conn, operation.as_str()).await?;
        let Some((kind, account, BegunBy::Person)) = origin else {
            return Ok(());
        };
        let turn = core_operations::Operations::get_operation_in(conn, operation).await?;
        HarnessStore::end_wait_in(conn, &kind, &account, &turn.created_at).await
    }

    /// The cut `account` of `kind` waits for, when it waits.
    pub async fn waits_in(
        conn: &mut SqliteConnection,
        kind: &str,
        account: Option<&AccountKey>,
    ) -> Result<Option<LimitCut>, StorageError> {
        let wait = HarnessStore::wait_in(conn, kind, account).await?;
        Ok(wait.map(|(cut, _)| cut))
    }

    /// Whom the recorded turn acts for.
    pub async fn begun_by_in(
        conn: &mut SqliteConnection,
        operation: &OperationId,
    ) -> Result<BegunBy, StorageError> {
        let origin = HarnessStore::invocation_origin_in(conn, operation.as_str()).await?;
        Ok(origin.map_or(BegunBy::Shadows, |(_, _, begun_by)| begun_by))
    }
}
