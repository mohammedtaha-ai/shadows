//! One job: asking each owner for its part of the standing within a bound.
use std::collections::{BTreeMap, HashMap};
use std::fmt::Display;
use std::future::Future;
use std::time::Duration;

use core_design::WaitingItem;
use core_harness::WaitingPermission;
use core_messages::{GroupId, Message};
use core_operations::{OperationId, OperationRecord};
use core_plans::{LatestDraft, WorkflowId};
use core_projects::Project;
use core_runs::{StandingResult, StandingTask};
use core_threads::{ThreadBrief, ThreadId};
use core_turns::{OpenQuestion, TurnSign};
use core_workspaces::{WorkOwner, Workspace};
use tokio::time::Instant;

use super::{Standing, StandingPart, place};
use crate::{ProjectState, ProjectStateError};

/// How long one part may take.
const BOUND: Duration = Duration::from_secs(2);

/// How long the sessions may take to say what they hold; under `BOUND`, so one busy session
/// costs its own project's permissions and not everyone's.
const SESSIONS_BOUND: Duration = Duration::from_secs(1);

/// A part of the read, or why it could not be read.
pub(super) type Read<T> = Result<T, String>;

/// What the owners answered.
pub(super) struct Facts {
    pub projects: Vec<Project>,
    pub talks: Read<Talks>,
    pub permissions: Read<(Vec<WaitingPermission>, Vec<ThreadId>)>,
    pub questions: Read<Vec<OpenQuestion>>,
    pub turns: Read<TurnFacts>,
    pub runs: Read<RunFacts>,
    pub works: Read<WorkFacts>,
    pub proposals: Read<BTreeMap<ProjectKey, Read<Vec<WaitingItem>>>>,
    pub drafts: Read<BTreeMap<ProjectKey, Read<Vec<LatestDraft>>>>,
    pub calls: Read<Vec<Message>>,
}

/// A project's id as text, which orders.
pub(super) type ProjectKey = String;

/// The conversations everything else is placed by.
pub(super) struct Talks {
    pub threads: HashMap<ThreadId, ThreadBrief>,
    pub groups: HashMap<ThreadId, GroupId>,
}

pub(super) struct TurnFacts {
    pub latest: Vec<OperationRecord>,
    pub signs: HashMap<ThreadId, TurnSign>,
    pub queued: HashMap<ThreadId, u32>,
}

pub(super) struct RunFacts {
    pub tasks: Vec<StandingTask>,
    /// The turns of the attempts that stopped.
    pub turns: HashMap<OperationId, OperationRecord>,
}

pub(super) struct WorkFacts {
    pub waiting: Vec<Workspace>,
    /// What each waiting task's newest attempt left.
    pub results: HashMap<(WorkflowId, u32), StandingResult>,
}

impl ProjectState {
    /// How every project stands. A part that fails or takes more than two seconds is named in
    /// `unread` and the rest is answered; only a failed list of projects fails the read.
    pub async fn standing(&self) -> Result<Standing, ProjectStateError> {
        let projects = self.projects.list().await?;
        // Boxed: together these futures are large for one thread's stack.
        let (talks, permissions, questions, turns, runs, works, proposals, drafts, calls) = tokio::join!(
            Box::pin(bounded(StandingPart::Turns, self.talks())),
            Box::pin(bounded(StandingPart::Permissions, async {
                let held = self.harness.waiting_permissions_within(SESSIONS_BOUND);
                Read::Ok(held.await)
            })),
            Box::pin(bounded(
                StandingPart::Questions,
                self.turns.open_questions()
            )),
            Box::pin(bounded(StandingPart::Turns, self.turn_facts())),
            Box::pin(bounded(StandingPart::Runs, self.run_facts())),
            Box::pin(bounded(StandingPart::Works, self.work_facts())),
            Box::pin(self.proposals()),
            Box::pin(self.ready_drafts()),
            Box::pin(bounded(StandingPart::Messages, self.messages.calls())),
        );
        Ok(place::standing(Facts {
            projects,
            talks,
            permissions,
            questions,
            turns,
            runs,
            works,
            proposals,
            drafts,
            calls,
        }))
    }

    async fn talks(&self) -> Read<Talks> {
        let threads = self.threads.briefs().await.map_err(told)?;
        Ok(Talks {
            threads: threads.into_iter().map(|t| (t.id.clone(), t)).collect(),
            groups: self.messages.member_threads().await.map_err(told)?,
        })
    }

    async fn turn_facts(&self) -> Read<TurnFacts> {
        Ok(TurnFacts {
            latest: self.operations.latest_of_threads().await.map_err(told)?,
            signs: self.turns.signs().await,
            queued: self.turns.queued_counts().await.map_err(told)?,
        })
    }

    async fn run_facts(&self) -> Read<RunFacts> {
        let tasks = self.runs.standing_tasks().await.map_err(told)?;
        let stopped: Vec<OperationId> = tasks
            .iter()
            .filter(|task| matches!(task.standing, core_runs::TaskStanding::Stopped { .. }))
            .filter_map(|task| task.attempt.as_ref()?.operation_id.clone())
            .collect();
        let turns = self.operations.records(&stopped).await.map_err(told)?;
        Ok(RunFacts {
            tasks,
            turns: turns.into_iter().map(|t| (t.id.clone(), t)).collect(),
        })
    }

    async fn work_facts(&self) -> Read<WorkFacts> {
        let waiting = self.workspaces.waiting().await.map_err(told)?;
        let tasks: Vec<_> = (waiting.iter())
            .filter_map(|work| match &work.owner {
                WorkOwner::Task {
                    workflow_id,
                    version,
                    task,
                } => {
                    let workflow = WorkflowId::from_recorded(workflow_id.clone());
                    Some((workflow, *version, *task))
                }
                WorkOwner::Thread { .. } => None,
            })
            .collect();
        let results = self.runs.standing_results(&tasks).await.map_err(told)?;
        Ok(WorkFacts { waiting, results })
    }

    /// Each project's proposals and decisions still waiting. One project's failure is its own.
    async fn proposals(&self) -> Read<BTreeMap<ProjectKey, Read<Vec<WaitingItem>>>> {
        const PART: StandingPart = StandingPart::Proposals;
        let until = Instant::now() + BOUND;
        let projects = until_bound(PART, until, self.design.projects_with_proposals()).await?;
        let mut found = BTreeMap::new();
        for project in projects {
            let items = until_bound(PART, until, self.design.waiting(&project)).await;
            let items = items.map(|waiting| waiting.items);
            found.insert(project.as_str().to_string(), items);
        }
        Ok(found)
    }

    /// Each project's drafts that approval would accept now. One project's failure is its own.
    async fn ready_drafts(&self) -> Read<BTreeMap<ProjectKey, Read<Vec<LatestDraft>>>> {
        const PART: StandingPart = StandingPart::Plans;
        let until = Instant::now() + BOUND;
        let mut found: BTreeMap<ProjectKey, Read<Vec<LatestDraft>>> = BTreeMap::new();
        for draft in until_bound(PART, until, self.plans.latest_drafts()).await? {
            let of = found
                .entry(draft.project_id.as_str().to_string())
                .or_insert_with(|| Ok(Vec::new()));
            let Ok(ready) = of else { continue };
            let readiness = self.plans.draft_readiness(&draft.workflow_id);
            match until_bound(PART, until, readiness).await {
                Ok(readiness) if readiness.ready() => ready.push(draft),
                Ok(_) => {}
                Err(reason) => *of = Err(reason),
            }
        }
        Ok(found)
    }
}

fn told(error: impl Display) -> String {
    error.to_string()
}

async fn bounded<T, E: Display>(
    part: StandingPart,
    read: impl Future<Output = Result<T, E>>,
) -> Read<T> {
    until_bound(part, Instant::now() + BOUND, read).await
}

async fn until_bound<T, E: Display>(
    part: StandingPart,
    until: Instant,
    read: impl Future<Output = Result<T, E>>,
) -> Read<T> {
    let reason = match tokio::time::timeout_at(until, read).await {
        Ok(Ok(found)) => return Ok(found),
        Ok(Err(error)) => told(error),
        Err(_) => format!("it took longer than {} seconds", BOUND.as_secs()),
    };
    tracing::warn!(?part, %reason, "project_state.standing_part_unread");
    Err(reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_part_past_its_bound_is_unread() {
        let read = std::future::pending::<Read<()>>();
        let answered = bounded(StandingPart::Runs, read).await;
        assert_eq!(answered, Err("it took longer than 2 seconds".to_string()));
    }
}
