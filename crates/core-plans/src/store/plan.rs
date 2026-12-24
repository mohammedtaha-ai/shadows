//! One job: a plan's state lifecycle with its versions.

use super::PlansStore;
use sqlx::SqliteConnection;

use super::read::ReadRows;
use crate::model::{PlanId, PlanState, PlanVersions, VersionLine, WorkflowId};
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError};
use core_projects::ProjectId;

/// Design's association check, inside the caller's serialized transaction.
/// Archived plans remain valid identities; their versions are not touched.
impl crate::Plans {
    pub async fn check_design_plan_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        plan: &PlanId,
    ) -> Result<(), StorageError> {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM plan WHERE project_id=? AND id=?)")
                .bind(project.as_str())
                .bind(plan.as_str())
                .fetch_one(conn)
                .await?;
        if exists {
            Ok(())
        } else {
            Err(StorageError::Constraint(format!(
                "plan {plan} does not belong to project {project}"
            )))
        }
    }
}
impl PlansStore {
    pub async fn version_ids_in(
        conn: &mut core_db::Tx,
        plan: &PlanId,
    ) -> Result<Vec<(WorkflowId, i64)>, StorageError> {
        let rows: Vec<(String, i64)> =
            sqlx::query_as("SELECT id,version FROM workflow WHERE plan_id=? ORDER BY version,id")
                .bind(plan.as_str())
                .fetch_all(&mut *conn)
                .await?;
        Ok(rows
            .into_iter()
            .map(|(id, version)| (WorkflowId::from_recorded(id), version))
            .collect())
    }
    /// One plan with every version, oldest first.
    pub async fn get_plan_versions(&self, plan: &PlanId) -> Result<PlanVersions, StorageError> {
        let mut conn = self.storage.reader().acquire().await?;
        PlanRows::load_plan_versions(&mut conn, plan).await
    }

    /// Archives `plan`: state becomes `Archived`, `archived_at` is set.
    /// Archiving an already archived plan answers it unchanged.
    pub async fn archive_plan(
        &self,
        ctx: &CommandContext,
        plan: &PlanId,
    ) -> Result<PlanVersions, StorageError> {
        let (ctx, plan_id, ts) = (ctx.clone(), plan.clone(), Storage::now());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    if CommandContext::classify(conn, &ctx, "Plan", plan_id.as_str())
                        .await?
                        .is_some()
                    {
                        return PlanRows::load_plan_versions(conn, &plan_id).await;
                    }
                    let current = PlanRows::load_plan_versions(conn, &plan_id).await?;
                    if current.state != PlanState::Archived {
                        sqlx::query(
                            "UPDATE plan SET state = 'Archived', archived_at = ? WHERE id = ?",
                        )
                        .bind(&ts)
                        .bind(plan_id.as_str())
                        .execute(&mut *conn)
                        .await?;
                        let actor = Actor::user(&ctx.principal_id);
                        JournalEntry::append_event(
                            conn,
                            JournalEntry::new("PlanArchived", actor)
                                .with_project(current.project_id.as_str())
                                .with_payload(serde_json::json!({ "plan": plan_id }))
                                .clone(),
                            &ts,
                        )
                        .await?;
                        super::notifications::NotificationsRows::notify_plan(
                            conn,
                            &current.project_id,
                            &plan_id,
                            &[],
                            &Actor::user(&ctx.principal_id),
                            &ts,
                        )
                        .await?;
                    }
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Plan",
                        plan_id.as_str(),
                        "Plan",
                        plan_id.as_str(),
                        &ts,
                    )
                    .await?;
                    PlanRows::load_plan_versions(conn, &plan_id).await
                })
            })
            .await
    }

    /// Unarchives `plan`: state returns to `Active`, `archived_at` is cleared.
    /// Unarchiving an already active plan answers it unchanged.
    pub async fn unarchive_plan(
        &self,
        ctx: &CommandContext,
        plan: &PlanId,
    ) -> Result<PlanVersions, StorageError> {
        let (ctx, plan_id, ts) = (ctx.clone(), plan.clone(), Storage::now());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    if CommandContext::classify(conn, &ctx, "Plan", plan_id.as_str())
                        .await?
                        .is_some()
                    {
                        return PlanRows::load_plan_versions(conn, &plan_id).await;
                    }
                    let current = PlanRows::load_plan_versions(conn, &plan_id).await?;
                    if current.state != PlanState::Active {
                        sqlx::query(
                            "UPDATE plan SET state = 'Active', archived_at = NULL WHERE id = ?",
                        )
                        .bind(plan_id.as_str())
                        .execute(&mut *conn)
                        .await?;
                        let actor = Actor::user(&ctx.principal_id);
                        JournalEntry::append_event(
                            conn,
                            JournalEntry::new("PlanUnarchived", actor)
                                .with_project(current.project_id.as_str())
                                .with_payload(serde_json::json!({ "plan": plan_id }))
                                .clone(),
                            &ts,
                        )
                        .await?;
                        super::notifications::NotificationsRows::notify_plan(
                            conn,
                            &current.project_id,
                            &plan_id,
                            &[],
                            &Actor::user(&ctx.principal_id),
                            &ts,
                        )
                        .await?;
                    }
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Plan",
                        plan_id.as_str(),
                        "Plan",
                        plan_id.as_str(),
                        &ts,
                    )
                    .await?;
                    PlanRows::load_plan_versions(conn, &plan_id).await
                })
            })
            .await
    }
}

/// Reads the plan and each of its versions in order, oldest first.
/// A plan of a removed project is not found.
impl PlanRows {
    pub(super) async fn load_plan_versions(
        conn: &mut SqliteConnection,
        plan_id: &PlanId,
    ) -> Result<PlanVersions, StorageError> {
        let (project, state, archived_at): (String, String, Option<String>) = sqlx::query_as(
            "SELECT p.project_id, p.state, p.archived_at
           FROM plan p
          WHERE p.id = ?",
        )
        .bind(plan_id.as_str())
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(StorageError::NotFound("plan"))?;

        if !core_projects::Projects::is_live_in(conn, &ProjectId::from_recorded(project.clone()))
            .await?
        {
            return Err(StorageError::NotFound("plan"));
        }
        type VersionRow = (
            String,
            i64,
            String,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            String,
        );

        let rows: Vec<VersionRow> = sqlx::query_as(
            "SELECT id, version, state, title, change_reason,
                written_by_thread, written_by_operation, written_by_grant, created_at
           FROM workflow
          WHERE plan_id = ?
          ORDER BY version ASC",
        )
        .bind(plan_id.as_str())
        .fetch_all(&mut *conn)
        .await?;

        let mut versions = Vec::with_capacity(rows.len());
        for (id, version, state, title, change_reason, thread, operation, grant, created_at) in rows
        {
            let workflow_id = WorkflowId::from_stored(id);
            let written_by =
                ReadRows::written_by(conn, &workflow_id, (thread, operation, grant)).await?;
            versions.push(VersionLine {
                workflow_id,
                version,
                state: ReadRows::parse_state(&state)?,
                title,
                written_by,
                change_reason,
                created_at,
            });
        }

        Ok(PlanVersions {
            plan_id: plan_id.clone(),
            project_id: ProjectId::from_recorded(project),
            state: ReadRows::parse_plan_state(&state)?,
            archived_at,
            versions,
        })
    }
}

/// Every new version write rechecks the plan's state in its own transaction.
/// A service's earlier scope check cannot decide the state after an archive.
impl PlanRows {
    pub(super) async fn require_active(
        conn: &mut SqliteConnection,
        plan: &PlanId,
    ) -> Result<(), crate::PlansError> {
        let state: String = sqlx::query_scalar("SELECT state FROM plan WHERE id = ?")
            .bind(plan.as_str())
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(StorageError::NotFound("plan"))?;
        if state == "Archived" {
            return Err(crate::PlansError::PlanArchived(plan.clone()));
        }
        Ok(())
    }
}

pub(crate) struct PlanRows;
impl crate::Plans {
    /// `task_lineage_in` of every task of `workflow`, by task number.
    pub async fn task_lineages_in(
        conn: &mut core_db::Tx,
        workflow: &crate::WorkflowId,
    ) -> Result<std::collections::HashMap<u32, Vec<crate::TaskId>>, crate::PlansError> {
        // The depth bound ends a cycle, which only a damaged file could hold.
        let rows: Vec<(u32, String)> = sqlx::query_as(
            "WITH RECURSIVE line(number, id, copied_from, depth) AS (
               SELECT number, id, copied_from, 0 FROM task WHERE workflow_id = ?1
               UNION
               SELECT line.number, t.id, t.copied_from, line.depth + 1
                 FROM line JOIN task t ON t.id = line.copied_from
                WHERE line.depth < 10000), part(number, id, copied_from, depth) AS (
               SELECT number, id, copied_from, 0 FROM task_split_part WHERE workflow_id = ?1
               UNION
               SELECT part.number, p.id, p.copied_from, part.depth + 1
                 FROM part JOIN task_split_part p ON p.id = part.copied_from
                WHERE part.depth < 10000)
             SELECT number, id FROM (
               SELECT number, id, depth FROM line UNION ALL SELECT number, id, depth FROM part)
             ORDER BY number, depth",
        )
        .bind(workflow.as_str())
        .fetch_all(conn)
        .await
        .map_err(core_db::StorageError::from)?;
        let mut lineages: std::collections::HashMap<u32, Vec<crate::TaskId>> =
            std::collections::HashMap::new();
        for (number, id) in rows {
            lineages
                .entry(number)
                .or_default()
                .push(crate::TaskId::from_stored(id));
        }
        Ok(lineages)
    }

    /// The task's own id and its explicitly recorded ancestors, newest first.
    pub async fn task_lineage_in(
        conn: &mut core_db::Tx,
        workflow: &crate::WorkflowId,
        task: u32,
    ) -> Result<Vec<crate::TaskId>, crate::PlansError> {
        type Row = (String, Option<String>);
        let mut row: Option<Row> =
            sqlx::query_as(
                "SELECT id, copied_from FROM task WHERE workflow_id = ?1 AND number = ?2
                 UNION ALL
                 SELECT id, copied_from FROM task_split_part WHERE workflow_id = ?1 AND number = ?2",
            )
                .bind(workflow.as_str())
                .bind(i64::from(task))
                .fetch_optional(&mut *conn)
                .await
                .map_err(core_db::StorageError::from)?;
        let mut ids = Vec::new();
        let mut seen = std::collections::HashSet::new();
        while let Some((id, parent)) = row.take() {
            if !seen.insert(id.clone()) {
                return Err(core_db::StorageError::Constraint("task copy cycle".into()).into());
            }
            ids.push(crate::TaskId::from_stored(id));
            let Some(parent) = parent else { break };
            row = sqlx::query_as(
                "SELECT id, copied_from FROM task WHERE id = ?1
                 UNION ALL SELECT id, copied_from FROM task_split_part WHERE id = ?1",
            )
                .bind(parent)
                .fetch_optional(&mut *conn)
                .await
                .map_err(core_db::StorageError::from)?;
        }
        Ok(ids)
    }
}
