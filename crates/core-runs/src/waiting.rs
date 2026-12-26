//! One job: what a project's plans wait for the person to do with their branches and drafts.
use core_plans::{Plan, WorkflowId, WrittenBy};
use core_projects::ProjectId;

use crate::{Runs, RunsError};

/// A branch whose work is finished and that only the person merges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingMerge {
    pub workflow_id: WorkflowId,
    /// The task whose own branch it is; none for the plan's.
    pub task: Option<u32>,
    pub plan_title: String,
    pub branch: String,
    pub base: String,
    /// What stopped the last try.
    pub note: Option<String>,
}

impl Runs {
    pub async fn waiting_merges(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<WaitingMerge>, RunsError> {
        let mut waiting = Vec::new();
        for place in self.inner.store.open_places(Some(project)).await? {
            let standing = match self.standing(&place).await {
                Ok(standing) => standing,
                Err(RunsError::NotFound) => continue,
                Err(error) => return Err(error),
            };
            let can = || self.can_with(&place, &standing);
            if !standing.finished() || !(place.note.is_some() || can().await?.merge.allowed) {
                continue;
            }
            waiting.push(WaitingMerge {
                workflow_id: WorkflowId::from_recorded(place.workflow_id),
                task: (place.task > 0).then_some(place.task),
                plan_title: standing.plan.title,
                branch: place.branch,
                base: place.base,
                note: place.note,
            });
        }
        Ok(waiting)
    }

    /// Whether the conversation that writes `draft` works now, so the draft may still change.
    pub async fn still_written(&self, draft: &Plan) -> Result<bool, RunsError> {
        match &draft.written_by {
            WrittenBy::Planner { thread_id, .. } => self.thread_busy(thread_id).await,
            _ => Ok(false),
        }
    }
}
