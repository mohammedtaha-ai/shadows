//! The steps open at the project's current stage.
use core_design::{
    DecisionState, MapAction, OutcomeId, ProjectLayout, ProposalStatus, Stage, VisionField,
};
use core_grants::{Grant, GrantKind};
use core_plans::{DeliveryRequirement, LiveVersion};
use core_projects::ProjectId;
use core_runs::{ConfirmationState, ConfirmationWait, ResultPhase, TaskRun, WaitKind};
use core_standards::StructureProposalStatus;
use serde_json::{Value, json};

use crate::model::{Actor, NextStep};
use crate::state::Facts;
use crate::{ProjectState, ProjectStateError};

const STEP_LIMIT: usize = 10;
const ASK_THEN_APPROVE: &str = "ask the person, then approve on their Accept";

impl NextStep {
    fn tool(tool: &str, what: &str, needs: Value) -> Self {
        Self {
            tool: Some(tool.into()),
            by: Actor::Agent,
            what: what.into(),
            page: None,
            needs,
        }
    }

    fn person(page: &str, what: &str, needs: Value) -> Self {
        Self {
            tool: None,
            by: Actor::Person,
            what: what.into(),
            page: Some(page.into()),
            needs,
        }
    }

    fn note(what: &str, needs: Value) -> Self {
        Self {
            tool: None,
            by: Actor::Agent,
            what: what.into(),
            page: None,
            needs,
        }
    }
}

impl ProjectState {
    pub(super) async fn next(
        &self,
        grant: &Grant,
        facts: &Facts,
    ) -> Result<Vec<NextStep>, ProjectStateError> {
        let project = &grant.project_id;
        let mut steps = self.proposal_steps(grant, project).await?;
        let parts = || Self::menu_parts(&facts.layout);
        if facts.stage.stage == Stage::Map
            || (matches!(facts.stage.stage, Stage::Roadmap | Stage::Plans)
                && !facts.stage.missing.is_empty())
        {
            self.map_steps(project, facts, &mut steps).await?;
        }
        match facts.stage.stage {
            Stage::Idea | Stage::Vision => {
                let vision = self.design.vision(project).await?;
                for field in VisionField::ALL {
                    if vision.content.items(field).is_empty() {
                        steps.push(NextStep::tool(
                            "vision_propose",
                            "propose an item for the missing vision field",
                            json!({"action": "add", "field": field}),
                        ));
                    }
                }
            }
            Stage::Map => {}
            Stage::Roadmap => steps.push(NextStep::tool(
                "roadmap_propose",
                "propose the first roadmap",
                json!({"action": "first", "parts": parts()}),
            )),
            Stage::Plans => {
                let outcomes = self.menu_outcomes(project).await?;
                steps.push(NextStep::tool(
                    "draft_start",
                    "start a draft for the outcomes it serves",
                    json!({"parts": parts(), "outcomes": outcomes}),
                ));
                for plan in &facts.live {
                    if let Some(draft) = &plan.draft {
                        steps.extend(self.draft_steps(plan, draft, &facts.layout).await?);
                    }
                }
                for (plan, progress) in facts.live.iter().zip(&facts.progress) {
                    let Some(live) = &plan.live else { continue };
                    for task in &live.tasks {
                        if progress.iter().any(|p| p.task == task.number && p.done) {
                            continue;
                        }
                        let run = self
                            .runs
                            .task(&live.workflow_id, live.version, task.number)
                            .await?;
                        if !run.done {
                            steps.extend(self.task_steps(grant, &live.workflow_id, &run).await?);
                        }
                    }
                }
            }
        }
        let mut actionable = 0;
        let mut shared_tools = std::collections::BTreeSet::new();
        steps.retain(|step| {
            if step.tool.is_none() && step.by == Actor::Agent {
                return true;
            }
            if let Some(tool @ ("project_git_init" | "executor_catalog" | "task_wait")) =
                step.tool.as_deref()
                && !shared_tools.insert(tool.to_owned())
            {
                return false;
            }
            actionable += 1;
            actionable <= STEP_LIMIT
        });
        Ok(steps)
    }

    /// A pending proposal waits for the person, unless the project grant asking
    /// proposed it: that external agent asks the person, then approves on their
    /// Accept. A first map with a waiver stays the person's button.
    async fn proposal_steps(
        &self,
        grant: &Grant,
        project: &ProjectId,
    ) -> Result<Vec<NextStep>, ProjectStateError> {
        let own = |author: Option<&core_grants::GrantId>| {
            grant.kind == GrantKind::Project && author == Some(&grant.id)
        };
        let mut steps = Vec::new();
        for proposal in self.design.vision_proposals(project).await? {
            if proposal.status == ProposalStatus::Pending && !proposal.outdated {
                steps.push(Self::approve_proposal(
                    "vision",
                    &proposal.id,
                    own(proposal.grant_id.as_ref()),
                ));
            }
        }
        for proposal in self.design.map_proposals(project).await? {
            if proposal.status == ProposalStatus::Pending && !proposal.outdated {
                if proposal.action == MapAction::First && !proposal.waivers.is_empty() {
                    steps.push(NextStep::person(
                        "map",
                        "approve the first map with its waivers \
                         (the person's button, on the Waiting page)",
                        json!({"proposal_id": proposal.id}),
                    ));
                } else {
                    steps.push(Self::approve_proposal(
                        "map",
                        &proposal.id,
                        own(proposal.grant_id.as_ref()),
                    ));
                }
            }
        }
        for proposal in self.design.roadmap_proposals(project).await? {
            if proposal.status == ProposalStatus::Pending && !proposal.outdated {
                steps.push(Self::approve_proposal(
                    "roadmap",
                    &proposal.id,
                    own(proposal.grant_id.as_ref()),
                ));
            }
        }
        for proposal in self.standards.structure_proposals(project).await? {
            if proposal.status == StructureProposalStatus::Pending && proposal.outdated.is_none() {
                steps.push(NextStep::person(
                    "conversation",
                    "approve or decline the proposed structure on its card",
                    json!({"proposal_id": proposal.id}),
                ));
            }
        }
        if grant.kind == GrantKind::Project {
            let decisions = self.design.decisions(project).await?;
            for (index, decision) in decisions.iter().enumerate() {
                let latest = decisions
                    .get(index + 1)
                    .is_none_or(|next| next.id != decision.id);
                if latest
                    && decision.state == DecisionState::Proposed
                    && own(decision.grant_id.as_ref())
                {
                    steps.push(NextStep::tool(
                        "decision_accept",
                        ASK_THEN_APPROVE,
                        json!({"decision_id": decision.id, "version": decision.version}),
                    ));
                }
            }
        }
        Ok(steps)
    }

    fn approve_proposal(page: &str, id: &str, own: bool) -> NextStep {
        let needs = json!({"proposal_id": id});
        if own {
            NextStep::tool(&format!("{page}_approve"), ASK_THEN_APPROVE, needs)
        } else {
            NextStep::person(page, "approve the proposal", needs)
        }
    }

    async fn map_steps(
        &self,
        project: &ProjectId,
        facts: &Facts,
        steps: &mut Vec<NextStep>,
    ) -> Result<(), ProjectStateError> {
        let catalog = self.design.map_needs(project).await?;
        let vision = self.design.vision(project).await?;
        let vision_items: Vec<_> = VisionField::ALL
            .into_iter()
            .flat_map(|field| {
                vision
                    .content
                    .items(field)
                    .iter()
                    .map(move |item| json!({"field": field, "id": item.id, "text": item.text}))
            })
            .collect();
        if facts.stage.map_revision == 0 {
            steps.push(NextStep::tool(
                "map_propose",
                "propose the first map",
                json!({
                    "action": "first", "kinds": catalog.kinds,
                    "rules": catalog.rules, "vision_items": vision_items,
                }),
            ));
        } else {
            for kind in &facts.stage.missing {
                if let Some(need) = catalog.kinds.iter().find(|entry| entry.kind == *kind) {
                    steps.push(NextStep::tool(
                        "map_propose",
                        "add the missing part kind",
                        json!({
                            "action": "add", "kind": need,
                            "rules": catalog.rules, "vision_items": vision_items,
                        }),
                    ));
                }
            }
        }
        Ok(())
    }

    fn menu_parts(layout: &ProjectLayout) -> Vec<Value> {
        layout
            .parts
            .iter()
            .map(|part| json!({"part_id": part.id, "title": part.title, "folder": part.folder}))
            .collect()
    }

    async fn menu_outcomes(&self, project: &ProjectId) -> Result<Vec<Value>, ProjectStateError> {
        let mut outcomes = Vec::new();
        let mut parents = std::collections::VecDeque::from([None::<OutcomeId>]);
        while let Some(parent) = parents.pop_front() {
            let mut after = None;
            loop {
                let page = self
                    .design
                    .outcomes(project, parent.as_ref(), after.as_ref())
                    .await?;
                for outcome in page.items {
                    let mut row = json!({"outcome_id": outcome.id, "title": outcome.content.title});
                    if !outcome.content.built_from.is_empty() {
                        row["works_already"] = json!(true);
                    }
                    outcomes.push(row);
                    parents.push_back(Some(outcome.id));
                }
                after = page.next;
                if after.is_none() {
                    break;
                }
            }
        }
        Ok(outcomes)
    }

    async fn draft_steps(
        &self,
        plan: &LiveVersion,
        draft: &core_plans::WorkflowId,
        layout: &ProjectLayout,
    ) -> Result<Vec<NextStep>, ProjectStateError> {
        let readiness = self.plans.draft_readiness(draft).await?;
        let mut needs = json!({"plan_id": plan.plan_id, "workflow_id": draft});
        let mut steps = Vec::new();
        if !readiness.blockers.is_empty() || !readiness.bindings.is_empty() {
            needs["blockers"] = json!(readiness.blockers);
            needs["bindings"] = json!(readiness.bindings);
            steps.push(NextStep::tool(
                "plan_edit",
                "complete the draft",
                needs.clone(),
            ));
        }
        if readiness.missing.contains(&DeliveryRequirement::Part) {
            needs["parts"] = json!(Self::menu_parts(layout));
            steps.push(NextStep::tool(
                "plan_edit",
                "give a task writes inside an approved part",
                needs.clone(),
            ));
            steps.push(NextStep::person(
                "map",
                "link this plan to a part",
                needs.clone(),
            ));
        }
        if readiness.missing.contains(&DeliveryRequirement::Outcome) {
            steps.push(NextStep::tool(
                "plan_edit",
                "link this plan to an outcome with the operation outcomes_link",
                needs.clone(),
            ));
        }
        if steps.is_empty() {
            steps.push(NextStep::person("plan", "approve the plan", needs));
        }
        Ok(steps)
    }

    async fn task_steps(
        &self,
        grant: &Grant,
        workflow: &core_plans::WorkflowId,
        run: &TaskRun,
    ) -> Result<Vec<NextStep>, ProjectStateError> {
        let mut needs = json!({"workflow_id": workflow, "task_number": run.task});
        let Some(attempt) = &run.latest else {
            return Ok(match run.start.code.as_deref() {
                Some("not_git") => vec![NextStep::tool(
                    "project_git_init",
                    "initialize Git in the project folder",
                    json!({"project_id": grant.project_id}),
                )],
                Some("no_executor_choice") => vec![
                    NextStep::tool("executor_catalog", "list available executors", json!({})),
                    NextStep::tool(
                        "task_executor_set",
                        "choose an executor for the task, in one call with every task that \
                         takes the same one",
                        json!({"workflow_id": workflow, "task_numbers": [run.task]}),
                    ),
                ],
                _ if run.start.allowed => {
                    vec![NextStep::tool("task_start", "start the task", needs)]
                }
                _ => Vec::new(),
            });
        };
        let phase = self.runs.result_phase(attempt).await?;
        Ok(match phase {
            ResultPhase::Running | ResultPhase::Reporting | ResultPhase::ReportWaiting => {
                if !self.runs.hears(grant, workflow).await? {
                    vec![NextStep::note("another author's attempt", needs)]
                } else if grant.kind == GrantKind::Project {
                    let what = match phase {
                        ResultPhase::Reporting => Self::confirmation_wait(run),
                        _ => "hear the attempt's report".into(),
                    };
                    vec![NextStep::tool("task_wait", &what, json!({}))]
                } else {
                    vec![NextStep::note(
                        "Shadows reports it in this conversation",
                        needs,
                    )]
                }
            }
            ResultPhase::Review { amendable } => {
                let mut steps = vec![
                    NextStep::tool("task_checks", "read the attempt's checks", needs.clone()),
                    NextStep::tool("task_diff", "read the attempt's diff", needs.clone()),
                ];
                let mut done = needs.clone();
                done["done"] = json!(true);
                steps.push(NextStep::tool(
                    "task_done",
                    "mark the task done after review",
                    done,
                ));
                if amendable {
                    steps.push(NextStep::tool("task_amend", "ask for an addition", needs));
                } else {
                    steps.extend(Self::restart_step(run, needs));
                }
                steps
            }
            ResultPhase::NoCommit => {
                needs["report"] = json!(attempt.report);
                needs["reason"] = json!(attempt.reason);
                let mut steps = vec![NextStep::tool(
                    "task_runs",
                    "read why the attempt ended",
                    needs,
                )];
                steps.extend(Self::restart_step(
                    run,
                    json!({"workflow_id": workflow, "task_number": run.task}),
                ));
                steps
            }
        })
    }

    /// The wait step's text while Shadows has not checked a committed attempt yet: whom its
    /// confirmation waits for, as Runs names it at this read.
    fn confirmation_wait(run: &TaskRun) -> String {
        let Some(confirmation) = &run.confirmation else {
            return "hear the attempt's report".into();
        };
        if confirmation.state != ConfirmationState::Waiting {
            return "hear the attempt's report".into();
        }
        let when = match confirmation.waiting_for {
            Some(ConfirmationWait {
                kind: WaitKind::Executor,
                task: Some(task),
            }) => format!(
                "once {}'s executor has finished",
                core_plans::TaskLabel(task)
            ),
            Some(ConfirmationWait {
                kind: WaitKind::Check,
                task: Some(task),
            }) => format!("once {}'s check has run", core_plans::TaskLabel(task)),
            Some(ConfirmationWait {
                kind: WaitKind::Recheck,
                ..
            }) => "once the project recheck ends".into(),
            _ => "when the project is quiet".into(),
        };
        format!("hear the attempt's report; Shadows checks it {when}")
    }

    fn restart_step(run: &TaskRun, needs: Value) -> Option<NextStep> {
        if run.start.allowed {
            Some(NextStep::tool("task_start", "start a new attempt", needs))
        } else {
            run.start
                .reason
                .as_deref()
                .map(|reason| NextStep::note(reason, needs))
        }
    }
}
