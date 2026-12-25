//! One job: what a read of every project at once needs of the plans, in one query each.
use crate::{LatestDraft, LivePlan, PlanId, Plans, PlansError, WorkflowId};
use core_db::StorageError;
use core_projects::ProjectId;
use core_threads::ThreadId;
use sqlx::SqliteConnection;
use std::collections::HashMap;

impl Plans {
    /// Every Active plan whose latest version is still a Draft, by project then plan. Whether
    /// it could be approved is `draft_readiness`'s to say.
    pub async fn latest_drafts(&self) -> Result<Vec<LatestDraft>, PlansError> {
        type Row = (String, String, i64, String, Option<String>, String);
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT p.project_id, w.id, w.version, w.title, w.written_by_thread, w.updated_at
               FROM workflow w JOIN plan p ON p.id = w.plan_id
              WHERE p.state = 'Active' AND w.state = 'Draft'
                AND w.version = (SELECT MAX(version) FROM workflow WHERE plan_id = w.plan_id)
              ORDER BY p.project_id, p.id",
        )
        .fetch_all(self.store.storage.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(
                |(project, workflow, version, title, thread, updated_at)| LatestDraft {
                    project_id: ProjectId::from_recorded(project),
                    workflow_id: WorkflowId::from_recorded(workflow),
                    version,
                    title,
                    thread_id: thread.map(ThreadId::from_recorded),
                    updated_at,
                },
            )
            .collect())
    }

    /// The version work goes by of every Active plan: its highest approved one.
    pub async fn live_plans_in(conn: &mut SqliteConnection) -> Result<Vec<LivePlan>, StorageError> {
        let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
            "SELECT p.project_id, p.id, w.id, w.version
               FROM workflow w JOIN plan p ON p.id = w.plan_id
              WHERE p.state = 'Active' AND w.state = 'Frozen'
                AND w.version = (SELECT MAX(version) FROM workflow
                                  WHERE plan_id = w.plan_id AND state = 'Frozen')
              ORDER BY p.project_id, p.id",
        )
        .fetch_all(conn)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(project, plan, workflow, version)| LivePlan {
                project_id: ProjectId::from_recorded(project),
                plan_id: PlanId::from_recorded(plan),
                workflow_id: WorkflowId::from_recorded(workflow),
                version,
            })
            .collect())
    }

    /// The titles of the named tasks, a divided task's parts included; one that is no longer
    /// in its version is left out.
    pub async fn task_titles_in(
        conn: &mut SqliteConnection,
        tasks: &[(WorkflowId, u32)],
    ) -> Result<HashMap<(WorkflowId, u32), String>, StorageError> {
        let rows: Vec<(String, u32, String)> = sqlx::query_as(
            "WITH named(workflow_id, number) AS (
                 SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]')
                   FROM json_each(?))
             SELECT t.workflow_id, t.number, json_extract(t.contract_json, '$.title')
               FROM named n JOIN task t ON t.workflow_id = n.workflow_id AND t.number = n.number
             UNION ALL
             SELECT s.workflow_id, s.number, json_extract(s.part_json, '$.title')
               FROM named n JOIN task_split_part s
                 ON s.workflow_id = n.workflow_id AND s.number = n.number
             ORDER BY 1, 2",
        )
        .bind(serde_json::to_string(tasks)?)
        .fetch_all(conn)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(workflow, number, title)| ((WorkflowId::from_recorded(workflow), number), title))
            .collect())
    }
}
