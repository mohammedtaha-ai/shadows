//! Project workflow facts for design eligibility, including Draft pins.
use super::task::TaskRows;
use crate::{Plans, TaskContent, WorkflowId};
use core_db::{StorageError, Tx};
use core_projects::ProjectId;

pub struct DesignTask {
    pub id: core_threads::DesignTaskRef,
    pub workflow_revision: i64,
    pub draft: bool,
    pub live: bool,
    pub content: TaskContent,
}

impl Plans {
    /// Archived and superseded Frozen pins still require completion evidence from CodeRecord.
    pub async fn design_task_evidence_in(
        tx: &mut Tx,
        project: &ProjectId,
    ) -> Result<Vec<DesignTask>, StorageError> {
        let workflows: Vec<(String, i64, i64, String, bool)> = sqlx::query_as(
            "SELECT w.id,w.version,w.revision,w.state,
             p.state='Active' AND NOT EXISTS(SELECT 1 FROM workflow newer
             WHERE newer.plan_id=w.plan_id AND newer.state=w.state AND newer.version>w.version)
             FROM workflow w JOIN plan p ON p.id=w.plan_id
             WHERE p.project_id=? AND (w.state='Frozen' OR (w.state='Draft' AND p.state='Active'))
             ORDER BY w.id,w.version",
        )
        .bind(project.as_str())
        .fetch_all(&mut *tx)
        .await?;
        let mut result = Vec::new();
        for (workflow_id, version, workflow_revision, state, live) in workflows {
            let (tasks, _) =
                TaskRows::working(tx, &WorkflowId::from_recorded(workflow_id.clone())).await?;
            for task in tasks {
                if task
                    .content
                    .contract
                    .as_ref()
                    .is_some_and(|c| !c.elements.is_empty())
                {
                    result.push(DesignTask {
                        id: core_threads::DesignTaskRef {
                            workflow_id: workflow_id.clone(),
                            version,
                            task: task.content.number,
                        },
                        workflow_revision,
                        draft: state == "Draft",
                        live,
                        content: task.content,
                    });
                }
            }
        }
        Ok(result)
    }
}
