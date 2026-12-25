//! One job: asking each owner for its part of one project's board within a bound.
use std::collections::HashMap;
use std::fmt::Display;
use std::future::Future;
use std::time::Duration;

use code_record::BuildState;
use core_design::{Design, Outcome};
use core_plans::WorkflowId;
use core_projects::ProjectId;
use core_runs::TaskProof;

use super::ProjectBoard;
use super::rank::{Facts, Plan, Stands, Task};
use crate::state::Facts as StateFacts;
use crate::{ProjectState, ProjectStateError};

/// How long one part may take.
const BOUND: Duration = Duration::from_secs(2);

/// A part of the read, or why it could not be read.
pub(super) type Read<T> = Result<T, String>;

/// What stands behind each done task that answered in time.
type Proofs = HashMap<(WorkflowId, u32), Read<TaskProof>>;

impl ProjectState {
    /// What stands between `project` and its goal, the worst first. A part that fails or takes
    /// more than two seconds is named in `unread`, and a done task whose proof did not come in
    /// that time is counted in `tasks_unread`; neither is ever taken for a good answer. Only a
    /// failed read of the project, its plans or the list of projects fails the read.
    pub async fn board(&self, project: &ProjectId) -> Result<ProjectBoard, ProjectStateError> {
        let facts = self.facts(project).await?;
        // Boxed: together these futures are large for one thread's stack.
        let (standing, roadmap, mut proofs) = tokio::join!(
            Box::pin(self.standing()),
            Box::pin(self.roadmap(project)),
            Box::pin(self.proofs(&facts)),
        );
        let standing = standing?;
        let mut rows = standing.projects.into_iter();
        let Some(row) = rows.find(|row| &row.project_id == project) else {
            return Err(core_db::StorageError::NotFound("project").into());
        };
        let mut plans = Vec::with_capacity(facts.live.len());
        for (plan, progress) in facts.live.iter().zip(&facts.progress) {
            let serves = plan.outcomes.iter().map(|o| o.outcome_id.clone()).collect();
            let Some(live) = &plan.live else {
                plans.push(Plan {
                    serves,
                    approved: None,
                });
                continue;
            };
            let mut tasks = Vec::with_capacity(live.tasks.len());
            for task in &live.tasks {
                let at = progress.iter().find(|at| at.task == task.number);
                let stands = match at {
                    Some(at) if at.done => Stands::Done {
                        by: at.done_by.unwrap_or(core_runs::DoneBy::Unknown),
                        no_longer_holds: at.no_longer_holds,
                        proof: proofs
                            .remove(&(live.workflow_id.clone(), task.number))
                            .unwrap_or_else(|| Err(late())),
                    },
                    Some(at) if at.state.is_some() => Stands::Begun,
                    _ => Stands::Idle,
                };
                tasks.push(Task {
                    number: task.number,
                    title: task.title.clone(),
                    stands,
                });
            }
            plans.push(Plan {
                serves,
                approved: Some((live.workflow_id.clone(), live.version, tasks)),
            });
        }
        let gaps = Self::gaps(&facts).into_iter();
        let gaps = gaps.filter(|gap| gap.state == BuildState::Gap);
        Ok(ProjectBoard::of(Facts {
            read_at: standing.read_at,
            unread: standing.unread,
            row,
            gaps: gaps.map(|gap| (gap.element_id, gap.name)).collect(),
            plans,
            roadmap,
        }))
    }

    async fn roadmap(&self, project: &ProjectId) -> Read<Vec<Outcome>> {
        bounded(async {
            let mut read = self.storage.reader().begin().await.map_err(told)?;
            let outcomes = Design::outcomes_in(&mut read, project).await;
            let outcomes = outcomes.map_err(told)?.into_iter();
            Ok(outcomes.map(|(outcome, _)| outcome).collect())
        })
        .await
    }

    /// What stands behind each done task of the live versions. Only the files are bounded: they are
    /// read once for every task, and may be many.
    async fn proofs(&self, facts: &StateFacts) -> Proofs {
        let mut tasks = Vec::new();
        for (plan, progress) in facts.live.iter().zip(&facts.progress) {
            let Some(live) = &plan.live else { continue };
            let done = progress.iter().filter(|at| at.done);
            tasks.extend(done.map(|at| (live.workflow_id.clone(), live.version, at.task)));
        }
        let proofs = self.runs.proofs(&tasks, Some(BOUND)).await.into_iter();
        let asked = tasks
            .into_iter()
            .map(|(workflow, _, task)| (workflow, task));
        asked.zip(proofs.map(|proof| proof.map_err(told))).collect()
    }
}

fn told(error: impl Display) -> String {
    error.to_string()
}

fn late() -> String {
    format!("it took longer than {} seconds", BOUND.as_secs())
}

async fn bounded<T>(read: impl Future<Output = Read<T>>) -> Read<T> {
    let read = tokio::time::timeout(BOUND, read).await;
    read.unwrap_or_else(|_| Err(late()))
}
