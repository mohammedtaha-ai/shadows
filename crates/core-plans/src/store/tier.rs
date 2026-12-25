//! One job: the care a person chose for a task, in its own rows beside the versions.
use std::collections::{BTreeMap, HashMap};

use super::PlansStore;
use super::plan::PlanRows;
use super::read::ReadRows;
use crate::tier::TierChoice;
use crate::{Plan, PlansError, TaskId, TaskTier, Tier, WorkflowId};
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};

/// The project stream's word that a person chose how much care a task needs.
const EVENT: &str = "TaskTierChosen";

impl ReadRows {
    /// Lays every task's tier over the `plan` it was loaded with: what the paths mean, then the
    /// person's own choice for the task, for the one it was copied from, or for the whole it is a
    /// part of.
    pub(super) async fn lay_tiers(conn: &mut Tx, plan: &mut Plan) -> Result<(), StorageError> {
        plan.tiers = TaskTier::of_plan(&plan.content());
        let rows: Vec<(String, Option<String>, String)> = sqlx::query_as(
            "SELECT task_id, tier, seen FROM task_tier_choice WHERE plan_id = ? ORDER BY task_id",
        )
        .bind(plan.plan_id.as_str())
        .fetch_all(&mut *conn)
        .await?;
        if rows.is_empty() {
            return Ok(());
        }
        let read = |text: String| serde_json::from_value::<Tier>(serde_json::Value::String(text));
        let mut chosen: HashMap<String, TierChoice> = HashMap::new();
        for (task, tier, seen) in rows {
            let (tier, seen) = (tier.map(read).transpose()?, read(seen)?);
            chosen.insert(task, TierChoice { tier, seen });
        }
        let lineages = match crate::Plans::task_lineages_in(conn, &plan.id).await {
            Ok(lineages) => lineages,
            Err(PlansError::Storage(error)) => return Err(error),
            Err(other) => return Err(StorageError::Constraint(other.to_string())),
        };
        let choices: BTreeMap<u32, TierChoice> = (lineages.into_iter())
            .filter_map(|(task, ids)| {
                let newest = ids.iter().find_map(|id| chosen.get(id.as_str()));
                newest.map(|choice| (task, *choice))
            })
            .collect();
        for tier in &mut plan.tiers {
            let row = plan.tasks.iter().find(|t| t.content.number == tier.task);
            let whole = row.and_then(|row| row.part_of);
            let choice = choices.get(&tier.task);
            let choice = choice.or_else(|| whole.and_then(|whole| choices.get(&whole)));
            if let Some(choice) = choice {
                tier.choose(*choice);
            }
        }
        Ok(())
    }

    /// The id of `plan`'s task `task`, and its tier as `plan` was read.
    fn tier_of(plan: &Plan, task: u32) -> Result<(TaskId, TaskTier), PlansError> {
        let row = plan.tasks.iter().find(|row| row.content.number == task);
        let tier = plan.tiers.iter().find(|tier| tier.task == task);
        match (row, tier) {
            (Some(row), Some(tier)) => Ok((row.id.clone(), tier.clone())),
            _ => Err(PlansError::TaskNotInPlan(format!(
                "{} does not exist in this plan",
                crate::TaskLabel(task)
            ))),
        }
    }
}

impl PlansStore {
    pub(crate) async fn choose_tier(
        &self,
        ctx: CommandContext,
        workflow: &WorkflowId,
        task: u32,
        tier: Option<Tier>,
    ) -> Result<TaskTier, PlansError> {
        let (workflow, ts) = (workflow.clone(), Storage::now());
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    let scope = ("Workflow", workflow.as_str());
                    let repeated = CommandContext::classify(tx, &ctx, scope.0, scope.1).await?;
                    let plan = ReadRows::load_plan(tx, &workflow, None).await?;
                    let (id, before) = ReadRows::tier_of(&plan, task)?;
                    if repeated.is_some() {
                        return Ok(before);
                    }
                    PlanRows::require_active(tx, &plan.plan_id).await?;
                    sqlx::query(
                        "INSERT INTO task_tier_choice (task_id, plan_id, tier, seen, chosen_at)
                         VALUES (?,?,?,?,?) ON CONFLICT (task_id) DO UPDATE SET
                         tier=excluded.tier, seen=excluded.seen, chosen_at=excluded.chosen_at",
                    )
                    .bind(id.as_str())
                    .bind(plan.plan_id.as_str())
                    .bind(tier.map(Tier::as_str))
                    .bind(before.computed.as_str())
                    .bind(&ts)
                    .execute(&mut *tx)
                    .await?;
                    let event = JournalEntry::new(EVENT, Actor::user(&ctx.principal_id))
                        .with_project(plan.project_id.as_str())
                        .with_payload(serde_json::json!({
                            "project_id": plan.project_id, "plan_id": plan.plan_id,
                            "workflow_id": plan.id, "version": plan.version, "task": task,
                        }));
                    JournalEntry::append_event(tx, event, &ts).await?;
                    let at = id.as_str();
                    CommandContext::record_command(tx, &ctx, scope.0, scope.1, "TaskTier", at, &ts)
                        .await?;
                    let plan = ReadRows::load_plan(tx, &workflow, None).await?;
                    Ok(ReadRows::tier_of(&plan, task)?.1)
                })
            })
            .await
    }
}
