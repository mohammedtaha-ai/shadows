//! One job: every Active plan of a project in outline, as one snapshot holds them.
use sqlx::SqliteConnection;

use super::task::TaskRows;
use crate::{PlanId, PlanOutline, Plans, PlansError, TaskOutline, TaskOwnership, WorkflowId};
use core_design::ProjectLayout;
use core_projects::ProjectId;

impl Plans {
    /// Each Active plan of `project` by its highest approved version, or by its Draft while it
    /// has only that, in the order the plans were created.
    pub async fn outlines_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        layout: &ProjectLayout,
    ) -> Result<Vec<PlanOutline>, PlansError> {
        // `Frozen` sorts after `Draft`, so an approved version is chosen before a Draft.
        let rows: Vec<(String, String, i64, String, String, bool, String)> = sqlx::query_as(
            "SELECT p.id, w.id, w.version, w.state, w.title,
                    EXISTS(SELECT 1 FROM workflow n WHERE n.plan_id = p.id
                            AND n.version > w.version),
                    p.created_at
               FROM plan p JOIN workflow w ON w.id = (
                    SELECT v.id FROM workflow v WHERE v.plan_id = p.id
                     ORDER BY v.state DESC, v.version DESC LIMIT 1)
              WHERE p.project_id = ? AND p.state = 'Active'
              ORDER BY julianday(p.created_at), p.id",
        )
        .bind(project.as_str())
        .fetch_all(&mut *conn)
        .await
        .map_err(core_db::StorageError::from)?;
        let mut outlines = Vec::with_capacity(rows.len());
        for (plan, workflow, version, state, title, superseded, created_at) in rows {
            let (plan_id, workflow_id) = (
                PlanId::from_recorded(plan),
                WorkflowId::from_recorded(workflow),
            );
            let mut needs: std::collections::HashMap<u32, Vec<_>> =
                std::collections::HashMap::new();
            let (tasks, links) = TaskRows::working(conn, &workflow_id).await?;
            for link in links {
                if link.kind == crate::LinkKind::Needs {
                    needs.entry(link.task).or_default().push(link.after);
                }
            }
            let mut ownership = Vec::new();
            let tasks = tasks
                .into_iter()
                .map(|task| {
                    ownership.push(TaskOwnership::resolve(layout, &task.content));
                    let number = task.content.number;
                    TaskOutline {
                        number,
                        part_of: task.part_of,
                        title: task.content.title,
                        needs: needs.remove(&number).unwrap_or_default(),
                        elements: task
                            .content
                            .contract
                            .map(|contract| contract.elements)
                            .unwrap_or_default(),
                    }
                })
                .collect();
            // The saved links in map order, so the first part is the same on every read.
            let mut explicit = Self::plan_parts_in(conn, project, &plan_id).await?;
            explicit.sort_by_key(|id| layout.parts.iter().position(|part| part.id == *id));
            outlines.push(PlanOutline {
                parts: Self::effective_parts(&explicit, &ownership),
                outcomes: Self::delivery_outcomes_in(conn, project, &plan_id)
                    .await?
                    .into_iter()
                    .map(|outcome| outcome.outcome_id)
                    .collect(),
                plan_id,
                workflow_id,
                version,
                approved: state == "Frozen",
                superseded,
                created_at,
                title,
                tasks,
            });
        }
        Ok(outlines)
    }
}
