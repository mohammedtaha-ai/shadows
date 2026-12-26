//! One job: composing the project's state from its owners' reads.

use std::collections::{BTreeMap, HashMap};

use code_record::{BuildState, ElementState, PlannedPin};
use core_design::{DesignElement, OutcomeId, PartId, ProjectLayout, StageView};
use core_grants::Grant;
use core_plans::{LiveTask, LiveVersion};
use core_projects::ProjectId;
use core_runs::TaskProgress;

use crate::model::{
    AgentStateView, ElementGap, ElementView, OutcomeDelivery, OutcomePlanProgress, OutcomeProgress,
    PartDetail, PartState, PlanProgress, PlanTasks, ProjectStateView, ScopeAccess, StateCounts,
    TaskCounts, TaskLine,
};
use crate::{ProjectState, ProjectStateError};

/// At most this many parts in the state.
const PARTS_MAX: usize = 200;
/// At most this many plans under one part, and unassigned.
const PLANS_PER_PART: usize = 20;
/// At most this many gaps.
const GAPS_MAX: usize = 100;
/// At most this many plans in a part's detail.
const DETAIL_PLANS_MAX: usize = 50;
/// At most this many outcomes in the summary.
const OUTCOMES_MAX: usize = 100;

/// What every read of the state is composed from, read in one fixed order.
pub(super) struct Facts {
    pub(super) stage: StageView,
    pub(super) layout: ProjectLayout,
    elements: Vec<DesignElement>,
    pub(super) live: Vec<LiveVersion>,
    /// The progress of `live[i]`'s live version; empty for a plan with only a Draft.
    pub(super) progress: Vec<Vec<TaskProgress>>,
    /// The state of `elements[i]`.
    states: Vec<ElementState>,
}

impl ProjectState {
    /// The project's stage, its parts in map order with their plans and elements counted by
    /// state, the plans tied to no part, the gaps, and with `part` that part in full.
    pub async fn state(
        &self,
        project: &ProjectId,
        part: Option<&PartId>,
    ) -> Result<ProjectStateView, ProjectStateError> {
        self.state_for(project, part, None).await
    }

    /// `state`, with at most one selector answered in full: a part, or an outcome
    /// with the Active plans that serve it.
    pub async fn state_for(
        &self,
        project: &ProjectId,
        part: Option<&PartId>,
        outcome: Option<&OutcomeId>,
    ) -> Result<ProjectStateView, ProjectStateError> {
        Ok(self.read_state(project, part, outcome).await?.0)
    }

    /// The agent menu is composed from the same state facts as the summary.
    pub async fn agent_state_for(
        &self,
        grant: &Grant,
        part: Option<&PartId>,
        outcome: Option<&OutcomeId>,
    ) -> Result<AgentStateView, ProjectStateError> {
        let (state, facts) = self.read_state(&grant.project_id, part, outcome).await?;
        let next = self.next(grant, &facts).await?;
        Ok(AgentStateView { state, next })
    }

    async fn read_state(
        &self,
        project: &ProjectId,
        part: Option<&PartId>,
        outcome: Option<&OutcomeId>,
    ) -> Result<(ProjectStateView, Facts), ProjectStateError> {
        if part.is_some() && outcome.is_some() {
            return Err(ProjectStateError::ConflictingSelectors);
        }
        let selected = match outcome {
            Some(id) => Some(self.plans.design_outcome(project, id).await?),
            None => None,
        };
        let facts = self.facts(project).await?;
        if let Some(part) = part
            && !facts.layout.parts.iter().any(|p| &p.id == part)
        {
            return Err(ProjectStateError::UnknownPart(format!(
                "part {part} is not a part of this project"
            )));
        }
        let plans: Vec<PlanProgress> = facts
            .live
            .iter()
            .zip(&facts.progress)
            .map(|(live, progress)| Self::plan_state(live, progress))
            .collect();
        let mut parts = Vec::new();
        for layout_part in facts.layout.parts.iter().take(PARTS_MAX) {
            let (listed, plans_more) = Self::bounded(
                facts
                    .live
                    .iter()
                    .zip(&plans)
                    .filter(|(live, _)| live.parts.contains(&layout_part.id))
                    .map(|(_, plan)| plan),
                PLANS_PER_PART,
            );
            let listed = listed.into_iter().cloned().collect();
            let mut counts = StateCounts::default();
            for (element, state) in facts.elements.iter().zip(&facts.states) {
                if element.part_id.as_ref() == Some(&layout_part.id) {
                    match state.state {
                        BuildState::Planned => counts.planned += 1,
                        BuildState::Built => counts.built += 1,
                        BuildState::Gap => counts.gap += 1,
                        BuildState::Unchecked => counts.unchecked += 1,
                        BuildState::Removed => {}
                    }
                }
            }
            parts.push(PartState {
                part_id: layout_part.id.clone(),
                parent: layout_part.parent.clone(),
                title: layout_part.title.clone(),
                kind: layout_part.kind.clone(),
                plans: listed,
                plans_more,
                elements: counts,
            });
        }
        let parts_more = Self::more(facts.layout.parts.len(), PARTS_MAX);
        let (unassigned, unassigned_more) = Self::bounded(
            facts
                .live
                .iter()
                .zip(&plans)
                .filter(|(live, _)| live.parts.is_empty())
                .map(|(_, plan)| plan),
            PLANS_PER_PART,
        );
        let unassigned = unassigned.into_iter().cloned().collect();
        let (gaps, gaps_more) = Self::bounded(Self::gaps(&facts).into_iter(), GAPS_MAX);
        let part = part.map(|part| Self::detail(&facts, part));
        // Each live task once: a plan is one row whatever it serves.
        let task_totals = plans.iter().fold(TaskCounts::default(), |sum, plan| {
            Self::add(sum, plan.tasks)
        });
        let summary = Self::outcome_summary(&facts, &plans);
        let outcomes_more = Self::more(summary.len(), OUTCOMES_MAX);
        let outcomes = summary.into_iter().take(OUTCOMES_MAX).collect();
        let outcome = selected.map(|view| Self::outcome_detail(&facts, &plans, view));
        let view = ProjectStateView {
            project_id: project.clone(),
            stage: facts.stage.stage,
            missing: facts.stage.missing.clone(),
            map_revision: facts.stage.map_revision,
            parts,
            parts_more,
            unassigned,
            unassigned_more,
            gaps,
            gaps_more,
            part,
            outcomes,
            outcomes_more,
            task_totals,
            outcome,
        };
        Ok((view, facts))
    }

    /// Every outcome an Active plan serves, by outcome id, with those plans' live tasks.
    fn outcome_summary(facts: &Facts, plans: &[PlanProgress]) -> Vec<OutcomeProgress> {
        let mut by_id: BTreeMap<&str, OutcomeProgress> = BTreeMap::new();
        for (live, plan) in facts.live.iter().zip(plans) {
            for outcome in &live.outcomes {
                let entry =
                    by_id
                        .entry(outcome.outcome_id.as_str())
                        .or_insert_with(|| OutcomeProgress {
                            outcome_id: outcome.outcome_id.clone(),
                            title: outcome.title.clone(),
                            tasks: TaskCounts::default(),
                        });
                entry.tasks = Self::add(entry.tasks, plan.tasks);
            }
        }
        by_id.into_values().collect()
    }

    /// One outcome in full: the Active plans serving it, each with its live task lines.
    fn outcome_detail(
        facts: &Facts,
        plans: &[PlanProgress],
        view: core_plans::OutcomeView,
    ) -> OutcomeDelivery {
        let id = &view.outcome.id;
        let serving = || {
            facts
                .live
                .iter()
                .zip(&facts.progress)
                .zip(plans)
                .filter(|((live, _), _)| live.outcomes.iter().any(|o| &o.outcome_id == id))
        };
        let tasks = serving().fold(TaskCounts::default(), |sum, (_, plan)| {
            Self::add(sum, plan.tasks)
        });
        let (kept, plans_more) = Self::bounded(serving(), DETAIL_PLANS_MAX);
        let plans = kept
            .into_iter()
            .map(|((live, progress), plan)| OutcomePlanProgress {
                plan: plan.clone(),
                tasks: live
                    .live
                    .as_ref()
                    .map(|frozen| Self::lines(frozen.tasks.iter(), progress, |_| None))
                    .unwrap_or_default(),
            })
            .collect();
        OutcomeDelivery {
            outcome_id: id.clone(),
            title: view.outcome.content.title,
            plans,
            plans_more,
            tasks,
        }
    }

    /// The lines of `tasks` with their Runs progress and, when asked, their access.
    fn lines<'a>(
        tasks: impl Iterator<Item = &'a LiveTask>,
        progress: &[TaskProgress],
        access: impl Fn(&LiveTask) -> Option<ScopeAccess>,
    ) -> Vec<TaskLine> {
        let by_task: HashMap<_, _> = progress.iter().map(|p| (p.task, p)).collect();
        tasks
            .map(|task| {
                let seen = by_task.get(&task.number);
                TaskLine {
                    number: task.number,
                    title: task.title.clone(),
                    done: seen.is_some_and(|p| p.done),
                    attempt: seen.and_then(|p| p.state),
                    access: access(task),
                }
            })
            .collect()
    }

    /// How `task` reaches `part`, if it does.
    fn access(task: &LiveTask, part: &PartId) -> Option<ScopeAccess> {
        let owns = |scopes: &[core_plans::ScopePath]| {
            scopes
                .iter()
                .any(|scope| scope.owners.iter().any(|o| &o.part_id == part))
        };
        match (owns(&task.ownership.reads), owns(&task.ownership.writes)) {
            (true, true) => Some(ScopeAccess::ReadWrite),
            (false, true) => Some(ScopeAccess::Write),
            (true, false) => Some(ScopeAccess::Read),
            (false, false) => None,
        }
    }

    fn add(a: TaskCounts, b: TaskCounts) -> TaskCounts {
        TaskCounts {
            total: a.total + b.total,
            done: a.done + b.done,
            started: a.started + b.started,
            not_started: a.not_started + b.not_started,
        }
    }

    /// Every element of the project with its state, by element number (at most 500).
    pub async fn elements(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<ElementView>, ProjectStateError> {
        let facts = self.facts(project).await?;
        Ok(facts
            .elements
            .into_iter()
            .zip(facts.states)
            .map(|(element, state)| ElementView { element, state })
            .collect())
    }

    /// Design's stage, layout and elements; Plans' live versions; Runs' progress of each; then
    /// CodeRecord's element states over the pins of the live tasks not done.
    async fn facts(&self, project: &ProjectId) -> Result<Facts, ProjectStateError> {
        let stage = self.design.stage(project).await?;
        let layout = self.design.layout(project).await?;
        let elements = self.design.elements(project).await?;
        let live = self
            .plans
            .live_versions_for_layout(project, &layout)
            .await?;
        let mut progress = Vec::with_capacity(live.len());
        let mut read =
            (self.storage.reader().begin().await).map_err(core_db::StorageError::from)?;
        for plan in &live {
            progress.push(match &plan.live {
                Some(frozen) => {
                    let numbers = frozen.tasks.iter().map(|task| task.number);
                    core_runs::Runs::progress_in(
                        &mut read,
                        &frozen.workflow_id,
                        frozen.version,
                        numbers,
                    )
                    .await?
                }
                None => Vec::new(),
            });
        }
        drop(read);
        let mut planned = Vec::new();
        for (plan, progress) in live.iter().zip(&progress) {
            let Some(frozen) = &plan.live else { continue };
            for task in &frozen.tasks {
                let done = progress.iter().any(|p| p.task == task.number && p.done);
                if done {
                    continue;
                }
                planned.extend(task.elements.iter().map(|pin| PlannedPin {
                    workflow_id: frozen.workflow_id.clone(),
                    version: frozen.version,
                    task: task.number,
                    pin: pin.clone(),
                }));
            }
        }
        let states = self
            .code_record
            .element_states(project, &elements, &planned)
            .await?;
        Ok(Facts {
            stage,
            layout,
            elements,
            live,
            progress,
            states,
        })
    }

    /// A plan's line: its live version, its Draft, and its live tasks counted.
    fn plan_state(live: &LiveVersion, progress: &[TaskProgress]) -> PlanProgress {
        let mut tasks = TaskCounts::default();
        for task in progress {
            tasks.total += 1;
            if task.done {
                tasks.done += 1;
            } else if task.state.is_some() {
                tasks.started += 1;
            } else {
                tasks.not_started += 1;
            }
        }
        PlanProgress {
            plan_id: live.plan_id.clone(),
            title: live.title.clone(),
            workflow_id: live.live.as_ref().map(|f| f.workflow_id.clone()),
            version: live.live.as_ref().map(|f| f.version),
            draft: live.draft.clone(),
            tasks,
        }
    }

    /// The elements in gap or unchecked, by their part's map order, then element number.
    fn gaps(facts: &Facts) -> Vec<ElementGap> {
        let order: HashMap<&PartId, usize> = (facts.layout.parts.iter())
            .enumerate()
            .map(|(i, p)| (&p.id, i))
            .collect();
        let mut gaps: Vec<(usize, ElementGap)> = facts
            .elements
            .iter()
            .zip(&facts.states)
            .filter(|(_, s)| matches!(s.state, BuildState::Gap | BuildState::Unchecked))
            .map(|(element, state)| {
                let place = (element.part_id.as_ref())
                    .and_then(|part| order.get(part).copied())
                    .unwrap_or(usize::MAX);
                let gap = ElementGap {
                    element_id: element.id.clone(),
                    kind: element.content.kind(),
                    name: element.content.name().to_string(),
                    part_id: element.part_id.clone(),
                    state: state.state,
                    why: state.why.clone().unwrap_or_default(),
                };
                (place, gap)
            })
            .collect();
        // Stable: the elements already come by element number.
        gaps.sort_by_key(|(place, _)| *place);
        gaps.into_iter().map(|(_, gap)| gap).collect()
    }

    /// One part in full: the live tasks that read or write it, under their plans, with
    /// their progress, and its elements. A plan whose task only reads the part is shown
    /// here, though reads never make it one of the part's plans.
    fn detail(facts: &Facts, part: &PartId) -> PartDetail {
        // Only the plans kept are built in full; the rest are counted.
        let (kept, plans_more) = Self::bounded(
            facts
                .live
                .iter()
                .zip(&facts.progress)
                .filter_map(|(live, progress)| Some((live, live.live.as_ref()?, progress)))
                .filter(|(live, frozen, _)| {
                    live.parts.contains(part)
                        || frozen.tasks.iter().any(|t| Self::access(t, part).is_some())
                }),
            DETAIL_PLANS_MAX,
        );
        let plans = kept
            .into_iter()
            .map(|(live, frozen, progress)| {
                let touching = frozen
                    .tasks
                    .iter()
                    .filter(|task| Self::access(task, part).is_some());
                let tasks = Self::lines(touching, progress, |task| Self::access(task, part));
                PlanTasks {
                    plan_id: live.plan_id.clone(),
                    title: live.title.clone(),
                    workflow_id: frozen.workflow_id.clone(),
                    version: frozen.version,
                    tasks,
                }
            })
            .collect();
        let elements = facts
            .elements
            .iter()
            .zip(&facts.states)
            .filter(|(element, _)| element.part_id.as_ref() == Some(part))
            .map(|(element, state)| ElementView {
                element: element.clone(),
                state: state.clone(),
            })
            .collect();
        PartDetail {
            part_id: part.clone(),
            plans,
            plans_more,
            elements,
        }
    }

    /// The first `max` items, and how many were left out; the rest are only counted.
    fn bounded<T>(mut items: impl Iterator<Item = T>, max: usize) -> (Vec<T>, u32) {
        let kept: Vec<T> = items.by_ref().take(max).collect();
        (kept, u32::try_from(items.count()).unwrap_or(u32::MAX))
    }

    fn more(len: usize, max: usize) -> u32 {
        u32::try_from(len.saturating_sub(max)).unwrap_or(u32::MAX)
    }
}
