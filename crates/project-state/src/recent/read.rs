//! One job: asking each owner for its part of the recent reading within a bound.
use std::collections::HashMap;
use std::fmt::Display;
use std::future::Future;
use std::time::Duration;

use core_db::StorageError;
use core_events::EventCursor;
use core_plans::{LatestDraft, LivePlan, Plans};
use core_projects::{Project, ProjectId};
use core_runs::{Runs, StandingTask, TaskProgress};
use core_turns::OpenQuestion;
use tokio::time::Instant;

use super::changes::{EVENTS_MAX, KINDS, Now};
use super::{PlanCounts, ProjectRecent, Recent, RecentChanges, RecentPart, Since, UnreadRecent};
use crate::{ProjectState, ProjectStateError, TaskCounts};

/// How long one part may take.
const BOUND: Duration = Duration::from_secs(2);

/// The recorded events that are somebody's work. The journal holds others that only keep the
/// record: settings, titles, links, permissions, the code index, a recheck's steps. A turn is
/// read from its owner, since the older ones' events do not name their project.
const WORK: &[&str] = &[
    "PersonQuestionChanged",
    "ProjectChangeNoted",
    "VisionProposed",
    "MapProposed",
    "RoadmapProposed",
    "DecisionProposed",
    "ProjectDesignChanged",
    "DesignElementChanged",
    "RoadmapApproved",
    "DecisionAccepted",
    "VisionProposalDeclined",
    "MapProposalDeclined",
    "RoadmapProposalDeclined",
    "DecisionDeclined",
    "ProposalWithdrawn",
    "MockupSaved",
    "MockupApproved",
    "WorkflowDraftStarted",
    "WorkflowEdited",
    "WorkflowFrozen",
    "PlanArchived",
    "PlanUnarchived",
    "TaskProgressChanged",
];

/// A part of the read, or what could not be read.
type Read<T> = Result<T, UnreadRecent>;

/// An approved version work goes by, with what its tasks came to.
pub(super) struct Live {
    pub plan: LivePlan,
    pub title: String,
    /// Each task's title and progress, in task order.
    pub tasks: Vec<(String, TaskProgress)>,
}

/// What every project's row is made from; `None` where it could not be read for any of them.
struct Facts {
    /// When a project last had an event that is somebody's work.
    worked: Option<HashMap<String, String>>,
    /// When a project's conversations last began or ended a turn.
    turned: Option<HashMap<String, i64>>,
    drafts: Option<Vec<LatestDraft>>,
    live: Option<HashMap<String, Read<Vec<Live>>>>,
    /// What a change is held against besides the plans; not asked for without a `since`.
    stopped: Vec<StandingTask>,
    questions: Vec<OpenQuestion>,
}

impl ProjectState {
    /// How far each project has come and when somebody last worked there and, for each project
    /// `since` names, what came after that look and is still so. A named project that is gone
    /// is left out. A part that fails or takes more than two seconds is named in `unread` and
    /// the rest is answered; only a failed list of projects fails the read.
    pub async fn recent(&self, since: &[Since]) -> Result<Recent, ProjectStateError> {
        let projects = self.projects.list().await?;
        // Taken before anything is read: what is recorded meanwhile belongs to the next look.
        let upto = self.events.newest();
        let mut unread = Vec::new();
        let mut facts = self.recent_facts(&projects, since, &mut unread).await;
        let mut rows = Vec::with_capacity(projects.len());
        for project in &projects {
            let look = since.iter().find(|look| look.project_id == project.id);
            let between = look.map(|look| (EventCursor(look.after), upto));
            rows.push(self.recent_of(&project.id, between, &mut facts).await);
        }
        Ok(Recent {
            read_at: time::OffsetDateTime::now_utc().unix_timestamp(),
            upto: upto.0,
            projects: rows,
            unread,
        })
    }

    async fn recent_facts(
        &self,
        projects: &[Project],
        since: &[Since],
        unread: &mut Vec<UnreadRecent>,
    ) -> Facts {
        let ids: Vec<&ProjectId> = projects.iter().map(|project| &project.id).collect();
        let (worked, turned, drafts, live) = tokio::join!(
            Box::pin(bounded(
                RecentPart::Activity,
                self.events.last_of(&ids, WORK)
            )),
            Box::pin(bounded(RecentPart::Turns, self.last_turns())),
            Box::pin(bounded(RecentPart::Plans, self.plans.latest_drafts())),
            Box::pin(self.live_of_all()),
        );
        let mut facts = Facts {
            worked: kept(worked, unread),
            turned: kept(turned, unread),
            drafts: kept(drafts, unread),
            live: kept(live, unread),
            stopped: Vec::new(),
            questions: Vec::new(),
        };
        if !since.is_empty() {
            let (tasks, questions) = tokio::join!(
                Box::pin(bounded(RecentPart::Tasks, self.runs.standing_tasks())),
                Box::pin(bounded(RecentPart::Questions, self.turns.open_questions())),
            );
            facts.stopped = kept(tasks, unread).unwrap_or_default();
            facts.questions = kept(questions, unread).unwrap_or_default();
        }
        facts
    }

    /// When each project's conversations and executors last began or ended a turn. One found
    /// interrupted ended when Shadows started again, so its beginning counts.
    async fn last_turns(&self) -> Result<HashMap<String, i64>, ProjectStateError> {
        let threads = self.threads.briefs().await?.into_iter();
        let projects: HashMap<String, ProjectId> = threads
            .map(|thread| (thread.id.as_str().to_owned(), thread.project_id))
            .collect();
        let mut last = HashMap::new();
        for turn in self.operations.latest_of_threads().await? {
            let project = turn.thread_id.as_ref().and_then(|id| projects.get(id));
            let Some(project) = project else { continue };
            let ended = turn.finished_at.as_ref();
            let ended = ended.filter(|_| turn.status_kind != "Interrupted");
            let at = super::seconds(ended.unwrap_or(&turn.created_at))?;
            let last = last.entry(project.as_str().to_owned()).or_insert(at);
            *last = at.max(*last);
        }
        Ok(last)
    }

    /// Each project's approved versions work goes by. One project's failure is its own.
    async fn live_of_all(&self) -> Read<HashMap<String, Read<Vec<Live>>>> {
        const PART: RecentPart = RecentPart::Plans;
        let until = Instant::now() + BOUND;
        let plans = until_bound(PART, until, async {
            let mut read = (self.storage.reader().begin().await).map_err(StorageError::from)?;
            Plans::live_plans_in(&mut read).await
        });
        let mut found: HashMap<String, Read<Vec<Live>>> = HashMap::new();
        for plan in plans.await? {
            let of = found
                .entry(plan.project_id.as_str().to_owned())
                .or_insert_with(|| Ok(Vec::new()));
            let Ok(versions) = of else { continue };
            match until_bound(PART, until, self.live(plan)).await {
                Ok(version) => versions.push(version),
                Err(lost) => *of = Err(lost),
            }
        }
        Ok(found)
    }

    async fn live(&self, plan: LivePlan) -> Result<Live, ProjectStateError> {
        let mut read = (self.storage.reader().begin().await).map_err(StorageError::from)?;
        let content = Plans::version_in(&mut read, &plan.workflow_id).await?;
        let numbers = content.tasks.iter().map(|task| task.content.number);
        let progress =
            Runs::progress_in(&mut read, &plan.workflow_id, plan.version, numbers).await?;
        let titles = content.tasks.iter().map(|task| task.content.title.clone());
        Ok(Live {
            tasks: titles.zip(progress).collect(),
            title: content.title,
            plan,
        })
    }

    async fn recent_of(
        &self,
        project: &ProjectId,
        between: Option<(EventCursor, EventCursor)>,
        facts: &mut Facts,
    ) -> ProjectRecent {
        let mut unread = Vec::new();
        let last_at = facts.worked.as_ref().zip(facts.turned.as_ref());
        let last_at = last_at.and_then(|(worked, turned)| {
            let worked = worked.get(project.as_str()).map(|at| super::seconds(at));
            let worked = worked.transpose().map_err(lost(RecentPart::Activity));
            let turned = turned.get(project.as_str()).copied();
            // `None` is the smallest: whichever there is, and the later of two.
            kept(worked, &mut unread).and_then(|worked| worked.max(turned))
        });
        let live = facts.live.as_mut().and_then(|live| {
            let own = live.remove(project.as_str());
            kept(own.unwrap_or_else(|| Ok(Vec::new())), &mut unread)
        });
        let drafts = facts.drafts.as_ref().map(|drafts| {
            let own = drafts.iter().filter(|draft| draft.project_id == *project);
            own.count()
        });
        let changes = match between {
            Some(between) => {
                let live = live.as_deref().unwrap_or_default();
                let now = Now::of(project, live, &facts.stopped, &facts.questions);
                self.changes(project, between, now, &mut unread).await
            }
            None => None,
        };
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        ProjectRecent {
            project_id: project.clone(),
            last_at,
            plans: live.as_ref().zip(drafts).map(|(live, drafts)| PlanCounts {
                approved: count(live.len()),
                draft: count(drafts),
            }),
            tasks: live.map(|live| {
                let tasks = live.iter().flat_map(|version| &version.tasks);
                TaskCounts::of(tasks.map(|(_, progress)| progress))
            }),
            changes,
            unread,
        }
    }

    async fn changes(
        &self,
        project: &ProjectId,
        between: (EventCursor, EventCursor),
        now: Now,
        unread: &mut Vec<UnreadRecent>,
    ) -> Option<RecentChanges> {
        let recorded = self.events.recorded(project, between, KINDS, EVENTS_MAX);
        let events = kept(bounded(RecentPart::Activity, recorded).await, unread)?;
        let decisions = bounded(RecentPart::Decisions, self.design.decisions(project));
        let decisions = kept(decisions.await, unread).unwrap_or_default();
        let changes = now.with_decisions(decisions).changes(&events);
        kept(changes.map_err(lost(RecentPart::Activity)), unread)
    }
}

fn kept<T>(read: Read<T>, unread: &mut Vec<UnreadRecent>) -> Option<T> {
    read.map_err(|lost| unread.push(lost)).ok()
}

fn lost<E: Display>(part: RecentPart) -> impl FnOnce(E) -> UnreadRecent {
    move |error| {
        let reason = error.to_string();
        tracing::warn!(?part, %reason, "project_state.recent_part_unread");
        UnreadRecent { part, reason }
    }
}

async fn bounded<T, E: Display>(
    part: RecentPart,
    read: impl Future<Output = Result<T, E>>,
) -> Read<T> {
    until_bound(part, Instant::now() + BOUND, read).await
}

async fn until_bound<T, E: Display>(
    part: RecentPart,
    until: Instant,
    read: impl Future<Output = Result<T, E>>,
) -> Read<T> {
    match tokio::time::timeout_at(until, read).await {
        Ok(answer) => answer.map_err(lost(part)),
        Err(_) => {
            let late = format!("it took longer than {} seconds", BOUND.as_secs());
            Err(lost(part)(late))
        }
    }
}
