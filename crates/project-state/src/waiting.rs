//! One job: everything in a project that waits for the person: what agents proposed, as Design
//! lists it, and the work that goes on only once the person acts.
use core_design::Waiting;
use core_plans::WorkflowId;
use core_projects::ProjectId;
use core_runs::{AttemptState, Runs};
use core_standards::StructureProposalStatus;
use core_threads::ThreadId;

use crate::{ProjectState, ProjectStateError};

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ProjectWaiting {
    #[serde(flatten)]
    pub proposals: Waiting,
    pub work: Vec<WaitingWork>,
}

/// Work that stands still until the person acts on its page.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WaitingWork {
    /// What the Planner asked the person, in the conversation that goes on once it is answered.
    Question {
        id: String,
        thread_id: ThreadId,
        title: String,
    },
    /// A structure a conversation proposed; its card there answers it.
    Structure {
        id: String,
        thread_id: ThreadId,
        title: String,
    },
    /// A plan version nothing keeps from being approved.
    Plan {
        workflow_id: WorkflowId,
        version: i64,
        title: String,
    },
    /// A finished branch to read and merge.
    Merge {
        workflow_id: WorkflowId,
        /// The task whose own branch it is; null for the plan's.
        #[schema(required)]
        task: Option<u32>,
        title: String,
        branch: String,
        base: String,
        /// What stopped the last try to merge it.
        #[schema(required)]
        note: Option<String>,
    },
    /// A task whose last attempt ended with nothing to judge: it starts again only when the
    /// person says so.
    Task {
        workflow_id: WorkflowId,
        version: i64,
        task: u32,
        title: String,
        plan_title: String,
        state: AttemptState,
    },
}

impl ProjectState {
    pub async fn waiting(&self, project: &ProjectId) -> Result<ProjectWaiting, ProjectStateError> {
        let proposals = self.design.waiting(project).await?;
        let layout = self.design.layout(project).await?;
        let live = (self.plans)
            .live_versions_for_layout(project, &layout)
            .await?;
        let mut work: Vec<_> = (self.turns.open_questions(project).await?.into_iter())
            .map(|asked| WaitingWork::Question {
                id: asked.id.to_string(),
                thread_id: asked.thread_id,
                title: asked.question,
            })
            .collect();
        let structures = self.standards.structure_proposals(project).await?;
        work.extend(
            (structures.into_iter())
                .filter(|p| p.status == StructureProposalStatus::Pending && p.outdated.is_none())
                .map(|p| WaitingWork::Structure {
                    id: p.id,
                    thread_id: p.thread_id,
                    title: p.name,
                }),
        );
        for draft in live.iter().filter_map(|plan| plan.draft.as_ref()) {
            let ready = self.plans.draft_readiness(draft).await?;
            if !(ready.blockers.is_empty() && ready.bindings.is_empty() && ready.missing.is_empty())
            {
                continue;
            }
            let plan = self.plans.get(draft).await?;
            if !self.runs.still_written(&plan).await? {
                work.push(WaitingWork::Plan {
                    workflow_id: plan.id,
                    version: plan.version,
                    title: plan.title,
                });
            }
        }
        work.extend(
            (self.runs.waiting_merges(project).await?.into_iter()).map(|merge| {
                WaitingWork::Merge {
                    workflow_id: merge.workflow_id,
                    task: merge.task,
                    title: merge.plan_title,
                    branch: merge.branch,
                    base: merge.base,
                    note: merge.note,
                }
            }),
        );
        let mut read =
            (self.storage.reader().begin().await).map_err(core_db::StorageError::from)?;
        for plan in &live {
            let Some(frozen) = &plan.live else { continue };
            let numbers = frozen.tasks.iter().map(|task| task.number);
            let progress =
                Runs::progress_in(&mut read, &frozen.workflow_id, frozen.version, numbers).await?;
            for (task, now) in frozen.tasks.iter().zip(progress) {
                let ended = now.state.filter(|state| {
                    use AttemptState::{Failed, Interrupted, Stopped};
                    !now.done && matches!(state, Failed | Interrupted | Stopped)
                });
                if let Some(state) = ended {
                    work.push(WaitingWork::Task {
                        workflow_id: frozen.workflow_id.clone(),
                        version: frozen.version,
                        task: task.number,
                        title: task.title.clone(),
                        plan_title: plan.title.clone(),
                        state,
                    });
                }
            }
        }
        Ok(ProjectWaiting { proposals, work })
    }
}
