//! Persist task choices and immutable command outcomes.
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_grants::{Grant, Grants};
use core_plans::{Plan, PlanState, Plans, TaskId, WorkflowId};

use super::RunsStore;
use crate::{Chooser, ExecutorChoice, ExecutorInput, RunsError};

const SCOPE: &str = "run.executor_set";

#[cfg(feature = "test-support")]
impl RunsStore {
    pub fn pause_next_save(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        let (reached, heard) = tokio::sync::oneshot::channel();
        let (go, release) = tokio::sync::oneshot::channel();
        *self.save_gate.lock().unwrap() = Some(super::Gate { reached, release });
        (heard, go)
    }

    pub async fn choose_executor_for_test(
        &self,
        workflow: &WorkflowId,
        task: u32,
        input: ExecutorInput,
    ) -> Result<(), RunsError> {
        let workflow = workflow.clone();
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    let plan = Plans::version_in(tx, &workflow)
                        .await
                        .map_err(RunsError::from_plans)?;
                    let id = plan
                        .tasks
                        .iter()
                        .find(|row| row.content.number == task)
                        .map(|row| row.id.as_str())
                        .ok_or(RunsError::NotFound)?;
                    sqlx::query(
                        "INSERT INTO run_task_executors
                    (task_id, plan_id, harness, model, effort, chosen_by, chosen_at)
                 VALUES (?, ?, ?, ?, ?, 'person', ?)
                 ON CONFLICT(task_id) DO NOTHING",
                    )
                    .bind(id)
                    .bind(plan.plan_id.as_str())
                    .bind(input.harness)
                    .bind(input.model)
                    .bind(input.effort)
                    .bind(Storage::now())
                    .execute(tx)
                    .await?;
                    Ok(())
                })
            })
            .await
    }
}

impl RunsStore {
    pub async fn executor_choice(
        &self,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<Option<ExecutorChoice>, RunsError> {
        let mut read = self
            .storage
            .reader()
            .begin()
            .await
            .map_err(StorageError::from)?;
        Self::executor_choice_in(&mut read, workflow, task).await
    }

    /// The task's own choice, or what its project, or every project, starts executors on.
    pub(super) async fn executor_choice_in(
        tx: &mut Tx,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<Option<ExecutorChoice>, RunsError> {
        let ids = Plans::task_lineage_in(tx, workflow, task)
            .await
            .map_err(RunsError::from_plans)?;
        for id in ids {
            let row = sqlx::query_as::<_, (String, String, Option<String>, String, String)>(
                "SELECT harness, model, effort, chosen_by, chosen_at
                 FROM run_task_executors WHERE task_id = ?",
            )
            .bind(id.as_str())
            .fetch_optional(&mut *tx)
            .await?;
            if let Some((harness, model, effort, by, chosen_at)) = row {
                let chosen_by = match by.as_str() {
                    "person" => Chooser::Person,
                    "planner" => Chooser::Planner,
                    "external" => Chooser::External,
                    other => {
                        return Err(StorageError::Constraint(format!(
                            "run_task_executors.chosen_by: {other}"
                        ))
                        .into());
                    }
                };
                return Ok(Some(ExecutorChoice {
                    harness,
                    model,
                    effort,
                    chosen_by,
                    chosen_at,
                }));
            }
        }
        let project = Plans::project_of_in(tx, workflow).await?;
        let default = core_harness::Harness::default_executor_in(tx, &project).await?;
        Ok(default.map(|(choice, chosen_at)| ExecutorChoice {
            harness: choice.harness,
            model: choice.model,
            effort: choice.effort,
            chosen_by: Chooser::Default,
            chosen_at,
        }))
    }

    pub async fn executor_targets(
        &self,
        workflow: &WorkflowId,
        tasks: &[u32],
    ) -> Result<Vec<(u32, TaskId)>, RunsError> {
        let mut read = self
            .storage
            .reader()
            .begin()
            .await
            .map_err(StorageError::from)?;
        let plan = target_plan_in(&mut read, workflow).await?;
        tasks
            .iter()
            .map(|&task| Ok((task, target(&plan, task)?)))
            .collect()
    }

    pub async fn replay_executor_save(
        &self,
        command: &CommandContext,
    ) -> Result<Option<Vec<ExecutorChoice>>, RunsError> {
        let mut read = self
            .storage
            .reader()
            .begin()
            .await
            .map_err(StorageError::from)?;
        replay_in(&mut read, command).await
    }

    /// One write for every task of one choice: replay first; the grant checked live once; every
    /// task's target read again, and any task not in the newest version, or whose target moved
    /// since `targets` was read, is NotFound with nothing written; then each choice in task order.
    pub async fn record_executor_saves(
        &self,
        command: CommandContext,
        workflow: WorkflowId,
        targets: Vec<(u32, TaskId)>,
        input: ExecutorInput,
        grant: Option<Grant>,
    ) -> Result<Vec<ExecutorChoice>, RunsError> {
        #[cfg(feature = "test-support")]
        {
            let gate = self.save_gate.lock().unwrap().take();
            if let Some(gate) = gate {
                let _ = gate.reached.send(());
                let _ = gate.release.await;
            }
        }
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    if let Some(saved) = replay_in(tx, &command).await? {
                        return Ok(saved);
                    }
                    let (chosen_by, actor) = match &grant {
                        Some(grant) => {
                            Grants::check_live_in(tx, grant).await?;
                            crate::Runs::chooser_of(grant)?
                        }
                        None => (Chooser::Person, Actor::user("local")),
                    };
                    let plan = target_plan_in(tx, &workflow).await?;
                    if grant
                        .as_ref()
                        .is_some_and(|g| g.project_id != plan.project_id)
                    {
                        return Err(RunsError::NotFound);
                    }
                    for (task, expected) in &targets {
                        if *expected != target(&plan, *task)? {
                            return Err(RunsError::NotFound);
                        }
                    }
                    let (first, _) = targets.first().ok_or(RunsError::NotFound)?;
                    let by = chosen_by.as_str();
                    let chosen_at = Storage::now();
                    let choice = ExecutorChoice {
                        harness: input.harness,
                        model: input.model,
                        effort: input.effort,
                        chosen_by,
                        chosen_at: chosen_at.clone(),
                    };
                    for (task, target) in &targets {
                        sqlx::query(
                            "INSERT INTO run_task_executors
                   (task_id, plan_id, harness, model, effort, chosen_by, chosen_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(task_id) DO UPDATE SET harness=excluded.harness,
                   model=excluded.model, effort=excluded.effort, chosen_by=excluded.chosen_by,
                   chosen_at=excluded.chosen_at",
                        )
                        .bind(target.as_str())
                        .bind(plan.plan_id.as_str())
                        .bind(&choice.harness)
                        .bind(&choice.model)
                        .bind(&choice.effort)
                        .bind(by)
                        .bind(&chosen_at)
                        .execute(&mut *tx)
                        .await?;
                        let event = JournalEntry::new("TaskExecutorChosen", actor.clone())
                            .with_project(plan.project_id.as_str())
                            .with_payload(serde_json::json!({
                                "project_id": plan.project_id, "plan_id": plan.plan_id,
                                "task": task,
                            }));
                        JournalEntry::append_event(tx, event, &chosen_at).await?;
                    }
                    let saved = vec![choice; targets.len()];
                    let save_id = crate::AttemptId::generate();
                    sqlx::query(
                        "INSERT INTO run_executor_saves (id, plan_id, task, result_json, saved_at)
                 VALUES (?, ?, ?, ?, ?)",
                    )
                    .bind(save_id.as_str())
                    .bind(plan.plan_id.as_str())
                    .bind(i64::from(*first))
                    .bind(serde_json::to_string(&saved)?)
                    .bind(&chosen_at)
                    .execute(&mut *tx)
                    .await?;
                    CommandContext::record_command(
                        tx,
                        &command,
                        SCOPE,
                        "",
                        "ExecutorChoice",
                        save_id.as_str(),
                        &chosen_at,
                    )
                    .await?;
                    Ok(saved)
                })
            })
            .await
    }
}

async fn target_plan_in(tx: &mut Tx, workflow: &WorkflowId) -> Result<Plan, RunsError> {
    let plan = Plans::version_in(tx, workflow)
        .await
        .map_err(RunsError::from_plans)?;
    if plan.plan_state == PlanState::Archived {
        return Err(RunsError::Archived);
    }
    if plan.next.is_some() {
        return Err(RunsError::Superseded);
    }
    Ok(plan)
}

fn target(plan: &Plan, task: u32) -> Result<TaskId, RunsError> {
    plan.tasks
        .iter()
        .find(|row| row.content.number == task)
        .map(|row| row.id.clone())
        .ok_or(RunsError::NotFound)
}

/// The choices a recorded command saved; a row holding one choice reads as a list of one.
async fn replay_in(
    tx: &mut Tx,
    command: &CommandContext,
) -> Result<Option<Vec<ExecutorChoice>>, RunsError> {
    let save = CommandContext::classify(tx, command, SCOPE, "")
        .await
        .map_err(|err| match err {
            StorageError::CommandConflict => RunsError::CommandConflict,
            other => other.into(),
        })?;
    let Some(save) = save else { return Ok(None) };
    let json: String =
        sqlx::query_scalar("SELECT result_json FROM run_executor_saves WHERE id = ?")
            .bind(save)
            .fetch_one(tx)
            .await?;
    let saved: serde_json::Value = serde_json::from_str(&json)?;
    Ok(Some(match saved {
        serde_json::Value::Array(_) => serde_json::from_value(saved)?,
        one => vec![serde_json::from_value(one)?],
    }))
}
