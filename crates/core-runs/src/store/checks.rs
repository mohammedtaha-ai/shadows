//! Persistence of confirmations and their delivery on the owning attempt.
use super::RunsStore;
use crate::basis::Basis;
use crate::{
    AttemptId, CheckOutcome, CheckResult, CheckedCommit, ReportedOutcome, Runs, RunsError, Witness,
};
use core_db::{Actor, Storage};
use core_plans::{TaskCheck, WorkflowId};
use core_projects::ProjectId;
use core_threads::ThreadId;
use sqlx::Row;

#[derive(Clone)]
pub(crate) struct Finished {
    pub outcome: CheckOutcome,
    pub exit_code: Option<i32>,
    pub head: Option<String>,
    pub output: String,
    pub truncated: bool,
    /// It judged nothing (`Runs::proved_nothing`).
    pub proved_nothing: bool,
    /// Inconclusive only because of uncommitted files in another attempt's writes.
    pub foreign_leftovers: bool,
    /// None for a check that did not begin, and for the `contract` check.
    pub basis: Option<Basis>,
    /// What it says without the work; only for an attempt's own check that passed.
    pub witness: Option<Witness>,
}

#[derive(sqlx::FromRow)]
pub(crate) struct CheckScope {
    pub workflow_id: String,
    pub task: u32,
    pub number: i64,
    pub state: String,
    pub writes_json: String,
    pub held: bool,
    pub files_json: Option<String>,
}

impl RunsStore {
    /// Load attribution only for a blocked command, of the attempts that wrote in the project's
    /// folder. Newer scopes take precedence over older evidence on the same path.
    pub async fn check_scopes(&self, project: &ProjectId) -> Result<Vec<CheckScope>, RunsError> {
        Ok(sqlx::query_as(
            "SELECT a.workflow_id,a.task,a.number,a.state,a.writes_json,
                    a.released_at IS NULL AS held,s.files_json
             FROM run_attempts a LEFT JOIN run_attempt_saved s ON a.id=s.attempt_id
             WHERE a.project_id=? AND a.workspace_id IS NULL
             ORDER BY held DESC, a.started_at DESC, a.id DESC",
        )
        .bind(project.as_str())
        .fetch_all(self.storage.reader())
        .await?)
    }

    /// The attempt's committed or failed notice as first resolved, if it was.
    pub async fn ended_notice(&self, id: &AttemptId) -> Result<Option<String>, RunsError> {
        Ok(sqlx::query_scalar::<_, Option<String>>(
            "SELECT ended_notice_json FROM run_attempts WHERE id=?",
        )
        .bind(id.as_str())
        .fetch_optional(self.storage.reader())
        .await?
        .flatten())
    }

    /// Saves `notice` unless one is saved already, and answers the saved one.
    pub async fn keep_ended_notice(
        &self,
        id: &AttemptId,
        notice: String,
    ) -> Result<String, RunsError> {
        let id = id.clone();
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    sqlx::query_scalar(
                        "UPDATE run_attempts
                SET ended_notice_json=COALESCE(ended_notice_json,?)
                WHERE id=? RETURNING ended_notice_json",
                    )
                    .bind(notice)
                    .bind(id.as_str())
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(Into::into)
                })
            })
            .await
    }

    pub async fn check_specs(
        &self,
        id: &AttemptId,
    ) -> Result<Vec<(u32, usize, TaskCheck)>, RunsError> {
        let mut conn = self
            .storage
            .reader()
            .acquire()
            .await
            .map_err(core_db::StorageError::from)?;
        Self::specs_in(&mut conn, id).await
    }

    /// Whether the attempt's own saved contract gets a `contract` check (`Runs::contract_due`).
    pub(super) async fn contract_due_in(
        tx: &mut core_db::Tx,
        id: &AttemptId,
    ) -> Result<bool, RunsError> {
        let json: Option<String> =
            sqlx::query_scalar("SELECT context_json FROM run_attempt_context WHERE attempt_id=?")
                .bind(id.as_str())
                .fetch_optional(&mut *tx)
                .await?;
        let Some(json) = json else {
            return Ok(false);
        };
        let context: core_plans::TaskContext = serde_json::from_str(&json)?;
        Ok(context
            .task
            .contract
            .as_ref()
            .is_some_and(crate::Runs::contract_due))
    }

    pub(super) async fn specs_in(
        tx: &mut core_db::Tx,
        id: &AttemptId,
    ) -> Result<Vec<(u32, usize, TaskCheck)>, RunsError> {
        let own: Option<(String, i64, u32, String)> = sqlx::query_as(
            "SELECT a.workflow_id,a.version,a.task,c.context_json FROM run_attempts a
             JOIN run_attempt_context c ON c.attempt_id=a.id WHERE a.id=?",
        )
        .bind(id.as_str())
        .fetch_optional(&mut *tx)
        .await?;
        let Some((workflow, version, own, json)) = own else {
            return Ok(vec![]);
        };
        let context: core_plans::TaskContext = serde_json::from_str(&json)?;
        let Some(contract) = context.task.contract else {
            return Ok(vec![]);
        };
        let mut checks: Vec<_> = contract
            .checks
            .into_iter()
            .enumerate()
            .map(|(i, c)| (own, i, c))
            .collect();
        let mut used = std::collections::BTreeSet::new();
        for usage in contract.uses {
            if let core_plans::ContractSource::Task {
                target: core_plans::ContractTarget::Local { task },
                ..
            } = usage.source
                && used.insert(task)
            {
                let json: Option<String> = sqlx::query_scalar(
                    "SELECT c.context_json FROM run_attempts a JOIN run_attempt_context c
                     ON c.attempt_id=a.id WHERE a.workflow_id=? AND a.version=? AND a.task=?
                     AND a.state='committed' ORDER BY a.number DESC LIMIT 1",
                )
                .bind(&workflow)
                .bind(version)
                .bind(i64::from(task))
                .fetch_optional(&mut *tx)
                .await?;
                if let Some(json) = json {
                    let context: core_plans::TaskContext = serde_json::from_str(&json)?;
                    if let Some(contract) = context.task.contract {
                        checks.extend(
                            contract
                                .checks
                                .into_iter()
                                .enumerate()
                                .map(|(i, c)| (task, i, c)),
                        );
                    }
                }
            }
        }
        Ok(checks)
    }

    pub async fn check_results(&self, id: &AttemptId) -> Result<Vec<CheckResult>, RunsError> {
        let rows = sqlx::query(
            "SELECT c.*, a.commit_sha FROM run_checks c JOIN run_attempts a ON a.id=c.attempt_id
             WHERE c.attempt_id=? ORDER BY (c.for_task != a.task),c.for_task,c.ordinal",
        )
        .bind(id.as_str())
        .fetch_all(self.storage.reader())
        .await?;
        rows.into_iter()
            .map(|r| {
                let reported: Option<String> = r.try_get("reported")?;
                let outcome: Option<String> = r.try_get("outcome")?;
                let reported: Option<ReportedOutcome> = reported
                    .map(|s| serde_json::from_value(serde_json::Value::String(s)))
                    .transpose()?;
                let outcome = CheckOutcome::read(outcome)?;
                let matches = reported.zip(outcome).map(|(r, o)| {
                    matches!(
                        (r, o),
                        (ReportedOutcome::Passed, CheckOutcome::Passed)
                            | (
                                ReportedOutcome::Failed,
                                CheckOutcome::Failed | CheckOutcome::TimedOut
                            )
                            | (ReportedOutcome::NotRun, CheckOutcome::NotRun)
                    )
                });
                let id: String = r.try_get("check_id")?;
                let finished_at: Option<String> = r.try_get("finished_at")?;
                let head_before: Option<String> = r.try_get("head_before")?;
                let head_after: Option<String> = r.try_get("head_after")?;
                let commit: Option<String> = r.try_get("commit_sha")?;
                let checked_commit = match (&finished_at, &head_before, &head_after, commit) {
                    (Some(_), Some(before), Some(after), Some(commit)) => {
                        Some(if *before == commit && *after == commit {
                            CheckedCommit::Same
                        } else {
                            CheckedCommit::Another
                        })
                    }
                    _ => None,
                };
                Ok(CheckResult {
                    for_task: r.try_get::<u32, _>("for_task")?,
                    by_shadows: id == crate::checks::CONTRACT_CHECK,
                    proved_nothing: Runs::proved_nothing(
                        &id,
                        outcome,
                        r.try_get("proved_nothing")?,
                    ),
                    checked_commit,
                    id,
                    run: serde_json::from_str(r.try_get::<&str, _>("run_json")?)?,
                    folder: r.try_get("folder")?,
                    reported,
                    reported_note: r.try_get("reported_note")?,
                    outcome,
                    matches,
                    exit_code: r.try_get("exit_code")?,
                    head_before,
                    head_after,
                    output: r.try_get("output")?,
                    truncated: r.try_get("truncated")?,
                    started_at: r.try_get("started_at")?,
                    finished_at,
                    basis: Basis::read(r.try_get("basis_json")?)?,
                    witness: Witness::read(r.try_get("witness_json")?)?,
                })
            })
            .collect()
    }

    /// Whether any check of the attempt did not pass for a reason its executor can act on:
    /// every non-passed result but one made inconclusive only by another attempt's files,
    /// and a `contract` check that could not be run (no language server reads its files), and a
    /// pass that did not show the tests the plan names.
    pub async fn returnable_checks(&self, id: &AttemptId) -> Result<bool, RunsError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM run_checks WHERE attempt_id=?
             AND (outcome IS NULL OR outcome<>'passed'
                  OR json_array_length(basis_json,'$.not_shown')>0)
             AND foreign_leftovers=0
             AND NOT (check_id='contract' AND outcome='not_run'))",
        )
        .bind(id.as_str())
        .fetch_one(self.storage.reader())
        .await?)
    }

    pub async fn start_check(
        &self,
        id: &AttemptId,
        task: u32,
        check: &TaskCheck,
        ordinal: usize,
        head: Option<String>,
    ) -> Result<(), RunsError> {
        let (id, check) = (id.clone(), check.clone());
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO run_checks
                (attempt_id,for_task,check_id,ordinal,run_json,folder,started_at,head_before)
                VALUES (?,?,?,?,?,?,?,?) ON CONFLICT (attempt_id,for_task,check_id) DO UPDATE SET
                started_at=excluded.started_at,head_before=excluded.head_before,
                outcome=NULL,finished_at=NULL,exit_code=NULL,head_after=NULL,
                 output=NULL,truncated=0,foreign_leftovers=0,proved_nothing=NULL,
                 basis_json=NULL,witness_json=NULL",
                    )
                    .bind(id.as_str())
                    .bind(i64::from(task))
                    .bind(&check.id)
                    .bind(ordinal as i64)
                    .bind(serde_json::to_string(&check.run)?)
                    .bind(&check.folder)
                    .bind(Storage::now())
                    .bind(head)
                    .execute(&mut *tx)
                    .await?;
                    // A page open on the attempt sees its checks move from waiting to running.
                    super::attempt_progress_in(tx, &id, Actor::system(), &Storage::now()).await?;
                    Ok(())
                })
            })
            .await
    }

    pub async fn finish_check(
        &self,
        id: &AttemptId,
        task: u32,
        check: &str,
        result: Finished,
    ) -> Result<(), RunsError> {
        let (id, check) = (id.clone(), check.to_string());
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE run_checks SET outcome=?,exit_code=?,head_after=?,output=?,
                truncated=?,foreign_leftovers=?,proved_nothing=?,basis_json=?,witness_json=?,
                finished_at=?
                WHERE attempt_id=? AND for_task=? AND check_id=?",
                    )
                    .bind(serde_json::to_value(result.outcome)?.as_str().unwrap())
                    .bind(result.exit_code)
                    .bind(result.head)
                    .bind(result.output)
                    .bind(result.truncated)
                    .bind(result.foreign_leftovers)
                    .bind(result.proved_nothing)
                    .bind(Basis::written(result.basis.as_ref())?)
                    .bind(Witness::written(result.witness.as_ref())?)
                    .bind(Storage::now())
                    .bind(id.as_str())
                    .bind(i64::from(task))
                    .bind(check)
                    .execute(&mut *tx)
                    .await?;
                    Self::settle_mark_in(tx, &id).await?;
                    super::attempt_progress_in(tx, &id, Actor::system(), &Storage::now()).await?;
                    Ok(())
                })
            })
            .await
    }

    pub async fn clear_unfinished(&self, id: &AttemptId) -> Result<(), RunsError> {
        let id = id.clone();
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    sqlx::query(
                        "DELETE FROM run_checks WHERE attempt_id=? AND finished_at IS NULL
                AND for_task != (SELECT task FROM run_attempts WHERE id=?)",
                    )
                    .bind(id.as_str())
                    .bind(id.as_str())
                    .execute(&mut *tx)
                    .await?;
                    sqlx::query(
                        "UPDATE run_checks SET outcome=NULL,started_at=NULL,head_before=NULL,
                head_after=NULL,output=NULL,truncated=0,exit_code=NULL,foreign_leftovers=0
                WHERE attempt_id=? AND finished_at IS NULL",
                    )
                    .bind(id.as_str())
                    .execute(&mut *tx)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// The executor threads that may write in the project's own folder now.
    pub async fn quiet_threads(&self, project: &ProjectId) -> Result<Vec<ThreadId>, RunsError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT thread_id FROM run_attempts
            WHERE project_id=? AND workspace_id IS NULL AND released_at IS NULL
            UNION SELECT m.thread_id FROM run_agent_messages m JOIN run_attempts a
              ON a.id=m.attempt_id WHERE a.project_id=? AND a.workspace_id IS NULL
              AND m.state='sent' ORDER BY thread_id",
        )
        .bind(project.as_str())
        .bind(project.as_str())
        .fetch_all(self.storage.reader())
        .await?;
        Ok(ids.into_iter().map(ThreadId::from_recorded).collect())
    }

    /// The executor threads that ever wrote in the project's own folder.
    pub async fn executor_threads(&self, project: &ProjectId) -> Result<Vec<ThreadId>, RunsError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT thread_id FROM run_attempts
            WHERE project_id=? AND workspace_id IS NULL ORDER BY thread_id",
        )
        .bind(project.as_str())
        .fetch_all(self.storage.reader())
        .await?;
        Ok(ids.into_iter().map(ThreadId::from_recorded).collect())
    }

    /// What the attempts that worked in the project's own folder might write.
    pub async fn attempt_writes(&self, project: &ProjectId) -> Result<Vec<Vec<String>>, RunsError> {
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT writes_json FROM run_attempts
            WHERE project_id=? AND workspace_id IS NULL ORDER BY writes_json",
        )
        .bind(project.as_str())
        .fetch_all(self.storage.reader())
        .await?;
        rows.into_iter()
            .map(|s| serde_json::from_str(&s).map_err(Into::into))
            .collect()
    }

    pub async fn latest_committed(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Option<AttemptId>, RunsError> {
        let id: Option<String> = sqlx::query_scalar(
            "SELECT id FROM run_attempts
            WHERE workflow_id=? AND version=? AND task=? AND state='committed'
            ORDER BY number DESC LIMIT 1",
        )
        .bind(workflow.as_str())
        .bind(version)
        .bind(i64::from(task))
        .fetch_optional(self.storage.reader())
        .await?;
        Ok(id.map(AttemptId::from_recorded))
    }

    pub async fn previous_commit(&self, id: &AttemptId) -> Result<Option<String>, RunsError> {
        Ok(sqlx::query_scalar::<_, Option<String>>(
            "SELECT p.commit_sha FROM run_attempts a
            JOIN run_attempts p ON p.workflow_id=a.workflow_id AND p.version=a.version
            AND p.task=a.task AND p.number=a.number-1 WHERE a.id=?",
        )
        .bind(id.as_str())
        .fetch_optional(self.storage.reader())
        .await?
        .flatten())
    }

    /// The commit HEAD named when the work attempt `id` ends began: its own start, or, for one
    /// Shadows sent back over its checks, the start of the first attempt it was sent back to.
    pub async fn work_start(&self, id: &AttemptId) -> Result<Option<String>, RunsError> {
        Ok(sqlx::query_scalar::<_, Option<String>>(
            "SELECT p.start_head FROM run_attempts a
            JOIN run_attempts p ON p.workflow_id=a.workflow_id AND p.version=a.version
            AND p.task=a.task AND p.number<=a.number AND p.origin<>'checks'
            WHERE a.id=? ORDER BY p.number DESC LIMIT 1",
        )
        .bind(id.as_str())
        .fetch_optional(self.storage.reader())
        .await?
        .flatten())
    }

    pub async fn returns_since(&self, id: &AttemptId) -> Result<u32, RunsError> {
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT p.origin FROM run_attempts a
            JOIN run_attempts p ON p.workflow_id=a.workflow_id AND p.version=a.version
            AND p.task=a.task AND p.number<=a.number WHERE a.id=? ORDER BY p.number DESC",
        )
        .bind(id.as_str())
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows.iter().take_while(|s| s.as_str() == "checks").count() as u32)
    }

    pub async fn continued(&self, id: &AttemptId) -> Result<bool, RunsError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM run_attempts a JOIN run_attempts p
            ON p.workflow_id=a.workflow_id AND p.version=a.version AND p.task=a.task
            AND p.number>a.number WHERE a.id=?)",
        )
        .bind(id.as_str())
        .fetch_one(self.storage.reader())
        .await?)
    }

    pub async fn mark_notice_sent(&self, id: &AttemptId) -> Result<(), RunsError> {
        let id = id.clone();
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE run_attempts SET notice_sent_at=COALESCE(notice_sent_at,?)
                     WHERE id=?",
                    )
                    .bind(Storage::now())
                    .bind(id.as_str())
                    .execute(&mut *tx)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    pub async fn unsent_committed(&self) -> Result<Vec<AttemptId>, RunsError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT a.id FROM run_attempts a
            WHERE a.state='committed' AND a.notice_sent_at IS NULL AND NOT EXISTS
            (SELECT 1 FROM run_attempts n WHERE n.workflow_id=a.workflow_id AND n.version=a.version
             AND n.task=a.task AND n.number>a.number) ORDER BY a.started_at,a.id",
        )
        .fetch_all(self.storage.reader())
        .await?;
        Ok(ids.into_iter().map(AttemptId::from_recorded).collect())
    }
}
