//! The writes that divide a task, and the checks a divided task kept.
use super::RunsStore;
use super::checks::Finished;
use crate::model::ClosingCheck;
use crate::{CheckOutcome, Runs, RunsError};
use core_db::{Actor, CommandContext, Storage, StorageError, Tx};
use core_grants::{Grant, Grants};
use core_plans::{Plan, Plans, SplitPart, TaskCheck, TaskLabel, WorkflowId};

const SCOPE: &str = "run.split";

impl RunsStore {
    /// One write: replay first; then the version must still admit work, and nothing of the
    /// task, nor of the parts a restore removes, may have begun.
    pub async fn change_split(
        &self,
        command: CommandContext,
        workflow: WorkflowId,
        version: i64,
        task: u32,
        parts: Option<Vec<SplitPart>>,
        grant: Option<Grant>,
    ) -> Result<(), RunsError> {
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    let seen = CommandContext::classify(tx, &command, SCOPE, "").await;
                    let seen = seen.map_err(|error| match error {
                        StorageError::CommandConflict => RunsError::CommandConflict,
                        other => other.into(),
                    })?;
                    if seen.is_some() {
                        return Ok(());
                    }
                    let actor = match &grant {
                        Some(grant) => {
                            Grants::check_live_in(tx, grant).await?;
                            crate::Runs::chooser_of(grant)?.1
                        }
                        None => Actor::user("local"),
                    };
                    let execution = Plans::execution_plan_in(tx, &workflow, version)
                        .await
                        .map_err(RunsError::from_plans)?;
                    if let Some(refusal) = execution.refusal {
                        return Err(refusal.into());
                    }
                    let plan = execution.plan;
                    Self::untouched_in(tx, &plan, task).await?;
                    let ts = Storage::now();
                    match parts {
                        Some(parts) => {
                            let after = Plans::split_in(tx, &plan, task, &parts, actor, &ts)
                                .await
                                .map_err(RunsError::from_split)?;
                            Self::share_executor_in(tx, &plan, &after, task).await?;
                        }
                        None => {
                            if plan.parts(task).is_empty() {
                                return Err(RunsError::SplitRefused(format!(
                                    "{} was not divided",
                                    TaskLabel(task)
                                )));
                            }
                            for part in plan.parts(task) {
                                Self::untouched_in(tx, &plan, *part).await?;
                            }
                            Plans::unsplit_in(tx, &plan, task, actor, &ts)
                                .await
                                .map_err(RunsError::from_split)?;
                        }
                    }
                    let at = format!("{workflow}/{version}/{task}");
                    CommandContext::record_command(tx, &command, SCOPE, "", "TaskSplit", &at, &ts)
                        .await?;
                    Ok(())
                })
            })
            .await
    }

    /// No attempt at `task` runs or committed, and it is not marked done. One that ended with
    /// no commit left nothing a division would lose.
    async fn untouched_in(tx: &mut Tx, plan: &Plan, task: u32) -> Result<(), RunsError> {
        let label = TaskLabel(task);
        if Self::done_in(tx, &plan.id, plan.version, task).await? {
            return Err(RunsError::SplitRefused(format!("{label} is marked done")));
        }
        let begun: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM run_attempts WHERE workflow_id=? AND version=? AND task=?
              AND (state IN ('running','committed') OR released_at IS NULL))",
        )
        .bind(plan.id.as_str())
        .bind(plan.version)
        .bind(i64::from(task))
        .fetch_one(tx)
        .await?;
        if begun {
            return Err(RunsError::SplitRefused(format!(
                "work on {label} has begun: stop its attempt first, or let it finish"
            )));
        }
        Ok(())
    }

    /// The new parts of `task` start on the executor chosen for it.
    async fn share_executor_in(
        tx: &mut Tx,
        before: &Plan,
        after: &Plan,
        task: u32,
    ) -> Result<(), RunsError> {
        let Some(choice) = Self::executor_choice_in(tx, &before.id, task).await? else {
            return Ok(());
        };
        let new = (after.parts(task).iter()).filter(|n| !before.parts(task).contains(n));
        for number in new {
            let Some(part) = (after.tasks.iter()).find(|t| t.content.number == *number) else {
                continue;
            };
            sqlx::query(
                "INSERT INTO run_task_executors
                   (task_id, plan_id, harness, model, effort, chosen_by, chosen_at)
                 VALUES (?,?,?,?,?,?,?)",
            )
            .bind(part.id.as_str())
            .bind(after.plan_id.as_str())
            .bind(&choice.harness)
            .bind(&choice.model)
            .bind(&choice.effort)
            .bind(choice.chosen_by.as_str())
            .bind(&choice.chosen_at)
            .execute(&mut *tx)
            .await?;
        }
        Ok(())
    }

    /// Records that the checks `task` kept run now; false when they already do.
    pub async fn begin_closing(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        checks: &[TaskCheck],
    ) -> Result<bool, RunsError> {
        let (workflow, checks) = (workflow.clone(), checks.to_vec());
        // One closing at a time: rows a stopped daemon left are from before this process.
        let started = self.started.clone();
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    let running: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM run_closing_checks WHERE workflow_id=?
                          AND version=? AND task=? AND finished_at IS NULL AND started_at>=?)",
                    )
                    .bind(workflow.as_str())
                    .bind(version)
                    .bind(task)
                    .bind(&started)
                    .fetch_one(&mut *tx)
                    .await?;
                    if running {
                        return Ok(false);
                    }
                    sqlx::query(
                        "DELETE FROM run_closing_checks WHERE workflow_id=? AND version=? AND task=?",
                    )
                    .bind(workflow.as_str())
                    .bind(version)
                    .bind(task)
                    .execute(&mut *tx)
                    .await?;
                    let ts = Storage::now();
                    for (ordinal, check) in checks.iter().enumerate() {
                        sqlx::query(
                            "INSERT INTO run_closing_checks
                               (workflow_id, version, task, check_id, ordinal, started_at)
                             VALUES (?,?,?,?,?,?)",
                        )
                        .bind(workflow.as_str())
                        .bind(version)
                        .bind(task)
                        .bind(&check.id)
                        .bind(ordinal as i64)
                        .bind(&ts)
                        .execute(&mut *tx)
                        .await?;
                    }
                    Ok(true)
                })
            })
            .await
    }

    pub async fn finish_closing(
        &self,
        plan: &Plan,
        task: u32,
        check: &str,
        result: Finished,
    ) -> Result<(), RunsError> {
        let (plan, check) = (plan.clone(), check.to_string());
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    let ts = Storage::now();
                    sqlx::query(
                        "UPDATE run_closing_checks SET outcome=?,exit_code=?,head=?,output=?,
                           proved_nothing=?,basis_json=?,finished_at=?
                          WHERE workflow_id=? AND version=? AND task=? AND check_id=?",
                    )
                    .bind(serde_json::to_value(result.outcome)?.as_str())
                    .bind(result.exit_code)
                    .bind(result.head)
                    .bind(result.output)
                    .bind(result.proved_nothing)
                    .bind(crate::Basis::written(result.basis.as_ref())?)
                    .bind(&ts)
                    .bind(plan.id.as_str())
                    .bind(plan.version)
                    .bind(task)
                    .bind(check)
                    .execute(&mut *tx)
                    .await?;
                    let (project, workflow) = (&plan.project_id, &plan.id);
                    super::mark_progress_in(
                        tx,
                        project,
                        workflow,
                        plan.version,
                        task,
                        Actor::system(),
                        &ts,
                    )
                    .await
                })
            })
            .await
    }

    /// The unfinished checks of a closing that stopped read `not_run`, with why.
    pub async fn abandon_closing(
        &self,
        plan: &Plan,
        task: u32,
        why: &str,
    ) -> Result<(), RunsError> {
        let (workflow, version, why) = (plan.id.clone(), plan.version, why.to_string());
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE run_closing_checks SET outcome='not_run',output=?,finished_at=?
                          WHERE workflow_id=? AND version=? AND task=? AND finished_at IS NULL",
                    )
                    .bind(why)
                    .bind(Storage::now())
                    .bind(workflow.as_str())
                    .bind(version)
                    .bind(task)
                    .execute(tx)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    pub async fn unfinished_closings(&self) -> Result<Vec<(WorkflowId, i64, u32)>, RunsError> {
        let rows: Vec<(String, i64, u32)> = sqlx::query_as(
            "SELECT DISTINCT workflow_id, version, task FROM run_closing_checks
              WHERE finished_at IS NULL ORDER BY workflow_id, version, task",
        )
        .fetch_all(self.storage.reader())
        .await?;
        Ok((rows.into_iter())
            .map(|(workflow, version, task)| (WorkflowId::from_recorded(workflow), version, task))
            .collect())
    }

    pub async fn closing_checks(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Vec<ClosingCheck>, RunsError> {
        let mut conn = self.storage.reader().acquire().await?;
        Self::closing_checks_in(&mut conn, workflow, version, task).await
    }

    /// `closing_checks`, as `tx` sees them.
    pub(super) async fn closing_checks_in(
        tx: &mut Tx,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Vec<ClosingCheck>, RunsError> {
        type Row = (
            String,
            Option<String>,
            Option<bool>,
            Option<i32>,
            Option<String>,
            Option<String>,
        );
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT check_id, outcome, proved_nothing, exit_code, output, finished_at
               FROM run_closing_checks
              WHERE workflow_id=? AND version=? AND task=? ORDER BY ordinal",
        )
        .bind(workflow.as_str())
        .bind(version)
        .bind(task)
        .fetch_all(tx)
        .await?;
        rows.into_iter()
            .map(|(id, outcome, nothing, exit_code, output, finished_at)| {
                let outcome = CheckOutcome::read(outcome)?;
                Ok(ClosingCheck {
                    proved_nothing: Runs::proved_nothing(&id, outcome, nothing),
                    id,
                    outcome,
                    exit_code,
                    output,
                    finished_at,
                })
            })
            .collect()
    }
}
