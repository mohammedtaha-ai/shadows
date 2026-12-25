//! One job: the finished results of a task's own checks, from every table that keeps one.
use core_plans::WorkflowId;

use super::RunsStore;
use crate::basis::Basis;
use crate::proof::{Judged, ProofRun};
use crate::{Attempt, CheckOutcome, RunsError, Witness};

#[derive(sqlx::FromRow)]
struct Row {
    check_id: String,
    outcome: Option<String>,
    proved_nothing: Option<bool>,
    head: Option<String>,
    basis_json: Option<String>,
    /// Only an attempt's own results have one.
    #[sqlx(default)]
    witness_json: Option<String>,
    finished_at: String,
}

impl Row {
    /// None for a row that ended with no outcome.
    fn judged(self, run: ProofRun) -> Result<Option<Judged>, RunsError> {
        let Some(outcome) = CheckOutcome::read(self.outcome)? else {
            return Ok(None);
        };
        Ok(Some(Judged {
            id: self.check_id,
            run,
            outcome,
            proved_nothing: self.proved_nothing == Some(true),
            head: self.head,
            basis: Basis::read(self.basis_json)?,
            witness: Witness::read(self.witness_json)?,
            at: self.finished_at,
        }))
    }
}

impl RunsStore {
    /// What the checks of the task of `attempt` came to on it, at its end and in every recheck.
    pub async fn attempt_judged(&self, attempt: &Attempt) -> Result<Vec<Judged>, RunsError> {
        let own: Vec<Row> = sqlx::query_as(
            "SELECT check_id, outcome, proved_nothing, head_after AS head, basis_json,
                    witness_json, finished_at
               FROM run_checks
              WHERE attempt_id=? AND for_task=? AND finished_at IS NOT NULL ORDER BY ordinal",
        )
        .bind(attempt.id.as_str())
        .bind(i64::from(attempt.task))
        .fetch_all(self.storage.reader())
        .await?;
        let again: Vec<Row> = sqlx::query_as(
            "SELECT check_id, outcome, proved_nothing, head, basis_json, finished_at
               FROM run_recheck_results
              WHERE attempt_id=? AND task=? AND finished_at IS NOT NULL
              ORDER BY finished_at, recheck_id, ordinal",
        )
        .bind(attempt.id.as_str())
        .bind(i64::from(attempt.task))
        .fetch_all(self.storage.reader())
        .await?;
        let own = own.into_iter().map(|row| row.judged(ProofRun::Attempt));
        let again = again.into_iter().map(|row| row.judged(ProofRun::Recheck));
        own.chain(again).filter_map(Result::transpose).collect()
    }

    /// What the checks a divided task kept came to.
    pub async fn closing_judged(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Vec<Judged>, RunsError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT check_id, outcome, proved_nothing, head, basis_json, finished_at
               FROM run_closing_checks
              WHERE workflow_id=? AND version=? AND task=? AND finished_at IS NOT NULL
              ORDER BY ordinal",
        )
        .bind(workflow.as_str())
        .bind(version)
        .bind(i64::from(task))
        .fetch_all(self.storage.reader())
        .await?;
        (rows.into_iter())
            .map(|row| row.judged(ProofRun::Closing))
            .filter_map(Result::transpose)
            .collect()
    }
}
