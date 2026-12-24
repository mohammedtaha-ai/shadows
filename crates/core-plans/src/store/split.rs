//! One job: the parts a task of an approved version was divided into, in their own rows.
use sqlx::SqliteConnection;

use super::read::ReadRows;
use super::task::TaskRows;
use crate::split::{SplitPart, SplitRow, Splits, TaskLabel};
use crate::{
    Link, Plan, PlanTask, Plans, PlansError, SplitProposal, TaskId, TaskSplit, WorkflowId,
};
use core_db::{Actor, JournalEntry, StorageError, Tx};

/// The project stream's word that a task was divided or put back together.
const EVENT: &str = "TaskSplitChanged";

impl TaskRows {
    pub(super) async fn splits_of(
        conn: &mut SqliteConnection,
        workflow: &WorkflowId,
    ) -> Result<Vec<SplitRow>, StorageError> {
        let rows: Vec<(String, u32, u32, String)> = sqlx::query_as(
            "SELECT id, parent, ordinal, part_json FROM task_split_part
              WHERE workflow_id = ? ORDER BY parent, ordinal",
        )
        .bind(workflow.as_str())
        .fetch_all(&mut *conn)
        .await?;
        rows.into_iter()
            .map(|(id, parent, ordinal, part)| {
                Ok(SplitRow {
                    id: TaskId::from_stored(id),
                    parent,
                    ordinal,
                    part: serde_json::from_str(&part)?,
                })
            })
            .collect()
    }

    /// The version's tasks and links as they are worked on now: with its splits laid over them.
    pub(super) async fn working(
        conn: &mut SqliteConnection,
        workflow: &WorkflowId,
    ) -> Result<(Vec<PlanTask>, Vec<Link>), StorageError> {
        let tasks = Self::tasks_of(conn, workflow).await?;
        let links = Self::links_of(conn, workflow).await?;
        let rows = Self::splits_of(conn, workflow).await?;
        let (tasks, links, _) = Splits::apply(tasks, links, rows);
        Ok((tasks, links))
    }
}

impl Plans {
    /// How task `task` of the approved version `workflow` would divide by rule. A task that
    /// already has parts divides what it kept.
    pub async fn propose_split(
        &self,
        workflow: &WorkflowId,
        task: u32,
        count: Option<u32>,
    ) -> Result<SplitProposal, PlansError> {
        let plan = self.store.get_plan(workflow).await?;
        let content = Self::divisible(&plan, task)?;
        SplitProposal::of(content, count).ok_or_else(|| {
            PlansError::InvalidCommand(format!(
                "{} has one thing to do and nothing to divide",
                TaskLabel(task)
            ))
        })
    }

    /// Divides `parts` off task `task` of `plan`, the approved version as `tx` holds it, and
    /// answers the version after it. Whether its work has begun is the caller's to know.
    pub async fn split_in(
        tx: &mut Tx,
        plan: &Plan,
        task: u32,
        parts: &[SplitPart],
        actor: Actor,
        ts: &str,
    ) -> Result<Plan, PlansError> {
        let content = Self::divisible(plan, task)?;
        let held = plan.parts(task).len() as u32;
        let parts = Splits::divide(content, held, parts).map_err(PlansError::PlanInvalid)?;
        for (at, part) in parts.iter().enumerate() {
            let ordinal = held + at as u32 + 1;
            let number = TaskLabel::part(task, ordinal).ok_or_else(|| {
                PlansError::InvalidCommand(format!("{} has no more room", TaskLabel(task)))
            })?;
            sqlx::query(
                "INSERT INTO task_split_part
                   (id, workflow_id, parent, ordinal, number, part_json, created_at)
                 VALUES (?,?,?,?,?,?,?)",
            )
            .bind(TaskId::generate().as_str())
            .bind(plan.id.as_str())
            .bind(task)
            .bind(ordinal)
            .bind(number)
            .bind(serde_json::to_string(part)?)
            .bind(ts)
            .execute(&mut *tx)
            .await?;
        }
        Self::split_changed_in(tx, plan, task, actor, ts).await
    }

    /// Puts task `task` of `plan` back together, every part gone.
    pub async fn unsplit_in(
        tx: &mut Tx,
        plan: &Plan,
        task: u32,
        actor: Actor,
        ts: &str,
    ) -> Result<Plan, PlansError> {
        sqlx::query("DELETE FROM task_split_part WHERE workflow_id = ? AND parent = ?")
            .bind(plan.id.as_str())
            .bind(task)
            .execute(&mut *tx)
            .await?;
        Self::split_changed_in(tx, plan, task, actor, ts).await
    }

    async fn split_changed_in(
        tx: &mut Tx,
        plan: &Plan,
        task: u32,
        actor: Actor,
        ts: &str,
    ) -> Result<Plan, PlansError> {
        let event = JournalEntry::new(EVENT, actor)
            .with_project(plan.project_id.as_str())
            .with_payload(serde_json::json!({
                "project_id": plan.project_id, "plan_id": plan.plan_id,
                "workflow_id": plan.id, "version": plan.version, "task": task,
            }));
        JournalEntry::append_event(tx, event, ts).await?;
        Self::version_in(tx, &plan.id).await
    }

    /// The content of `task` that may still be divided.
    fn divisible(plan: &Plan, task: u32) -> Result<&crate::TaskContent, PlansError> {
        let label = TaskLabel(task);
        if plan.state != crate::WorkflowState::Frozen {
            return Err(PlansError::InvalidCommand(
                "a draft is edited, not split: split a task of an approved version".into(),
            ));
        }
        let found = (plan.tasks.iter().find(|t| t.content.number == task))
            .ok_or_else(|| PlansError::TaskNotInPlan(format!("{label} is not in this plan")))?;
        if let Some(whole) = found.part_of {
            return Err(PlansError::InvalidCommand(format!(
                "{label} is itself a part: split what {} kept, or put it back together and \
                 split it again",
                TaskLabel(whole)
            )));
        }
        Ok(&found.content)
    }

    /// Carries the splits of the version before `plan` to every task approved unchanged: its
    /// parts keep their numbers, their done marks and their executors.
    pub(super) async fn carry_splits_in(
        tx: &mut Tx,
        plan: &Plan,
        ts: &str,
    ) -> Result<(), PlansError> {
        let Some(previous) = &plan.previous else {
            return Ok(());
        };
        let rows = TaskRows::splits_of(tx, previous).await?;
        if rows.is_empty() {
            return Ok(());
        }
        let before = TaskRows::tasks_of(tx, previous).await?;
        for row in rows {
            let copy: Option<String> = sqlx::query_scalar(
                "SELECT copied_from FROM task WHERE workflow_id = ? AND number = ?",
            )
            .bind(plan.id.as_str())
            .bind(row.parent)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
            let same = (before
                .iter()
                .find(|t| Some(t.id.as_str()) == copy.as_deref()))
            .zip(plan.tasks.iter().find(|t| t.content.number == row.parent))
            .is_some_and(|(old, new)| old.content == new.content);
            if !same {
                continue;
            }
            sqlx::query(
                "INSERT INTO task_split_part
                   (id, workflow_id, parent, ordinal, number, part_json, copied_from, created_at)
                 SELECT ?, ?, parent, ordinal, number, part_json, id, ?
                   FROM task_split_part WHERE id = ?",
            )
            .bind(TaskId::generate().as_str())
            .bind(plan.id.as_str())
            .bind(ts)
            .bind(row.id.as_str())
            .execute(&mut *tx)
            .await?;
        }
        Ok(())
    }
}

impl ReadRows {
    /// Lays the version's splits over the tasks and links `plan` was loaded with.
    pub(super) async fn lay_splits(
        conn: &mut SqliteConnection,
        plan: &mut Plan,
    ) -> Result<(), StorageError> {
        let rows = TaskRows::splits_of(conn, &plan.id).await?;
        if rows.is_empty() {
            return Ok(());
        }
        plan.approved = Some(Box::new(crate::split::Approved {
            tasks: plan.tasks.clone(),
            links: plan.links.clone(),
        }));
        let tasks: Vec<PlanTask> = std::mem::take(&mut plan.tasks);
        let links = std::mem::take(&mut plan.links);
        let splits: Vec<TaskSplit>;
        (plan.tasks, plan.links, splits) = Splits::apply(tasks, links, rows);
        plan.splits = splits;
        Ok(())
    }
}
