//! One job: the whole project as nodes and links, for one drawing of it.

use std::collections::{BTreeSet, HashMap, HashSet};

use code_record::{BuildState, CodeRecord, PlannedPin};
use core_design::{Design, DesignElement, ElementContent, OutcomeId, PartId};
use core_plans::{PlanId, PlanOutline, Plans, TaskOutline, TaskParent, WorkflowId};
use core_projects::{ProjectId, Projects};
use core_runs::{AttemptState, Runs, TaskProgress};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{ProjectState, ProjectStateError};

/// At most this many nodes; the tasks of the newest plans are left out first.
const NODES_MAX: usize = 6000;

/// The project drawn as a galaxy: its parts are suns, and everything else orbits one.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Galaxy {
    pub project: GalaxyProject,
    /// Oldest first, whatever its kind, then every plan's tasks in order: something added later
    /// comes after its siblings, so a drawing that places them by order moves none.
    pub nodes: Vec<GalaxyNode>,
    /// Both ends of every link are in `nodes`.
    pub links: Vec<GalaxyLink>,
    /// Some nodes were left out.
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct GalaxyProject {
    pub id: ProjectId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct GalaxyNode {
    /// `<kind>:<id>`, and `task:<plan id>/<number>`: the same from one plan version to the next.
    pub id: String,
    /// `part`, `outcome`, `plan`, `task`, `screen` or `table`. More kinds may come: a reader
    /// draws one it does not know as a plain node.
    pub kind: String,
    /// The node this one orbits; null for one at the galaxy's centre.
    #[schema(required)]
    pub parent: Option<String>,
    pub title: String,
    pub state: NodeState,
    /// The live tasks under this node; null where none are.
    #[schema(required)]
    pub progress: Option<Progress>,
    /// What the node's page is opened with.
    #[serde(rename = "ref")]
    pub reference: GalaxyRef,
}

/// How far a node's work is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NodeState {
    /// Nothing plans it yet.
    Idea,
    /// Only a draft plan holds it.
    Draft,
    /// An approved plan holds it, and none of it may start now.
    Approved,
    /// Work on it may start now.
    Ready,
    Running,
    /// It waits for a task it needs, or its finished attempt waits to be judged.
    Waiting,
    Done,
    /// It was built and the code no longer holds it.
    Gap,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct GalaxyRef {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub part_id: Option<PartId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub outcome_id: Option<OutcomeId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub workflow_id: Option<WorkflowId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub version: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub task: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub element_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, ToSchema)]
pub struct GalaxyLink {
    pub from: String,
    pub to: String,
    pub kind: LinkRole,
}

/// What `from` is to `to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkRole {
    /// A task waits for a task.
    Needs,
    /// A plan serves an outcome or another part; an outcome serves its parent outcome and parts.
    Serves,
    /// A screen leads to a screen.
    LeadsTo,
    /// A table's column references a table.
    References,
    /// A task builds a screen or a table.
    Builds,
}

/// A plan as the snapshot held it: its outline, and its tasks' progress in the same order.
struct Orbit {
    plan: PlanOutline,
    progress: Vec<TaskProgress>,
}

impl ProjectState {
    /// The whole project as nodes and links, read in one snapshot. Only whether a built
    /// element's file is still in the folder is asked after it closes.
    pub async fn galaxy(&self, project: &ProjectId) -> Result<Galaxy, ProjectStateError> {
        let mut read =
            (self.storage.reader().begin().await).map_err(core_db::StorageError::from)?;
        let name = Projects::get_in(&mut read, project).await?.name;
        let layout = Design::layout_in(&mut read, project).await?;
        let outcomes = Design::outcomes_in(&mut read, project).await?;
        let elements = Design::elements_in(&mut read, project).await?;
        let mut orbits = Vec::new();
        for plan in Plans::outlines_in(&mut read, project, &layout).await? {
            let progress = if plan.approved {
                let numbers = plan.tasks.iter().map(|task| task.number);
                Runs::progress_in(&mut read, &plan.workflow_id, plan.version, numbers).await?
            } else {
                Vec::new()
            };
            orbits.push(Orbit { plan, progress });
        }
        let pins = CodeRecord::element_pins_in(&mut read, project).await?;
        let added = Design::added_in(&mut read, project).await?;
        read.commit().await.map_err(core_db::StorageError::from)?;

        let planned = Self::planned(&orbits);
        let built = (self.code_record)
            .judge_elements(project, &elements, &planned, pins)
            .await;
        let mut sky = Sky::default();
        let states = sky.tasks(&orbits);
        let known: HashSet<&PartId> = layout.parts.iter().map(|part| &part.id).collect();
        let mut under: HashMap<PartId, Under> = HashMap::new();
        let mut serving: HashMap<OutcomeId, Under> = HashMap::new();

        let mut plan_nodes = Vec::new();
        for (orbit, tasks) in orbits.iter().zip(&states) {
            let plan = &orbit.plan;
            let id = Sky::plan_id(&plan.plan_id);
            let state = if plan.approved {
                NodeState::of(tasks).unwrap_or(NodeState::Approved)
            } else {
                NodeState::Draft
            };
            let progress = plan.approved.then(|| Progress {
                done: orbit.progress.iter().filter(|p| p.done).count() as u32,
                total: orbit.progress.len() as u32,
            });
            let mut parts: Vec<&PartId> = plan.parts.iter().collect();
            parts.retain(|part| known.contains(part));
            if let Some(home) = parts.first() {
                (under.entry((*home).clone()).or_default()).add(state, progress);
            }
            for part in parts.iter().skip(1) {
                sky.link(&id, &Sky::part_id(part), LinkRole::Serves);
            }
            for outcome in &plan.outcomes {
                (serving.entry(outcome.clone()).or_default()).add(state, progress);
                sky.link(&id, &Sky::outcome_id(outcome), LinkRole::Serves);
            }
            plan_nodes.push(GalaxyNode {
                parent: parts.first().map(|part| Sky::part_id(part)),
                id,
                kind: "plan".into(),
                title: plan.title.clone(),
                state,
                progress,
                reference: GalaxyRef {
                    workflow_id: Some(plan.workflow_id.clone()),
                    version: Some(plan.version),
                    ..GalaxyRef::default()
                },
            });
        }

        let working = Self::working(&orbits, &states);
        let mut element_nodes = Vec::new();
        for (element, state) in elements.iter().zip(&built) {
            let state = match state.state {
                BuildState::Removed => continue,
                BuildState::Gap => NodeState::Gap,
                BuildState::Built | BuildState::Unchecked => NodeState::Done,
                BuildState::Planned => {
                    (working.get(&element.id).copied()).unwrap_or(match element.approved_at {
                        Some(_) => NodeState::Approved,
                        None => NodeState::Idea,
                    })
                }
            };
            // Before the map, or until a plan places it, an element orbits the project itself.
            let part = element.part_id.as_ref().filter(|id| known.contains(id));
            if let Some(part) = part {
                (under.entry(part.clone()).or_default()).add(state, None);
            }
            element_nodes.push(GalaxyNode {
                id: Sky::element_id(element),
                kind: Sky::element_kind(element).into(),
                parent: part.map(Sky::part_id),
                title: element.content.name().to_string(),
                state,
                progress: None,
                reference: GalaxyRef {
                    part_id: element.part_id.clone(),
                    element_id: Some(element.id.clone()),
                    ..GalaxyRef::default()
                },
            });
            sky.element_links(element);
        }

        // What worked before Shadows planned here is done in its part.
        for (outcome, parts) in &outcomes {
            if let Some(home) = parts.first().filter(|part| known.contains(part))
                && !outcome.content.built_from.is_empty()
            {
                (under.entry(home.clone()).or_default()).add(NodeState::Done, None);
            }
        }

        // A part sums what orbits it and the parts under it.
        let parents: HashMap<&PartId, Option<&PartId>> = (layout.parts.iter())
            .map(|part| (&part.id, part.parent.as_ref()))
            .collect();
        let mut sums: HashMap<&PartId, Under> = HashMap::new();
        for (part, own) in &under {
            let mut at = parents.get_key_value(part).map(|(id, _)| *id);
            let mut seen = HashSet::new();
            while let Some(id) = at.filter(|id| seen.insert(*id)) {
                sums.entry(id).or_default().merge(own);
                at = parents.get(id).copied().flatten();
            }
        }
        for part in &layout.parts {
            let sum = sums.get(&part.id);
            sky.nodes.push(GalaxyNode {
                id: Sky::part_id(&part.id),
                kind: "part".into(),
                parent: part.parent.as_ref().map(Sky::part_id),
                title: part.title.clone(),
                state: sum.and_then(Under::state).unwrap_or(NodeState::Idea),
                progress: sum.and_then(|sum| sum.progress),
                reference: GalaxyRef {
                    part_id: Some(part.id.clone()),
                    ..GalaxyRef::default()
                },
            });
        }
        for (outcome, parts) in &outcomes {
            let id = Sky::outcome_id(&outcome.id);
            let own = serving.get(&outcome.id);
            for part in parts.iter().skip(1) {
                sky.link(&id, &Sky::part_id(part), LinkRole::Serves);
            }
            if let Some(parent) = &outcome.parent {
                sky.link(&id, &Sky::outcome_id(parent), LinkRole::Serves);
            }
            sky.nodes.push(GalaxyNode {
                parent: parts.first().map(Sky::part_id),
                id,
                kind: "outcome".into(),
                title: outcome.content.title.clone(),
                state: own.and_then(Under::state).unwrap_or(
                    if outcome.content.built_from.is_empty() {
                        NodeState::Idea
                    } else {
                        NodeState::Done
                    },
                ),
                progress: own.and_then(|own| own.progress),
                reference: GalaxyRef {
                    outcome_id: Some(outcome.id.clone()),
                    ..GalaxyRef::default()
                },
            });
        }
        sky.nodes.append(&mut element_nodes);
        sky.nodes.append(&mut plan_nodes);
        let mut born: HashMap<String, i128> = HashMap::new();
        for orbit in &orbits {
            let at = core_db::Storage::instant(&orbit.plan.created_at)?;
            born.insert(Sky::plan_id(&orbit.plan.plan_id), at);
        }
        for (id, at) in &added {
            let at = core_db::Storage::instant(at)?;
            for kind in ["part", "outcome", "screen", "table"] {
                born.insert(format!("{kind}:{id}"), at);
            }
        }
        // Stable: nodes of one change keep the map's, the roadmap's and the elements' order.
        (sky.nodes).sort_by_key(|node| born.get(&node.id).copied().unwrap_or_default());
        for (orbit, states) in orbits.iter().zip(&states) {
            sky.nodes.extend(
                (orbit.plan.tasks.iter().zip(states))
                    .map(|(task, state)| Sky::task_node(&orbit.plan, task, *state)),
            );
        }
        Ok(sky.galaxy(GalaxyProject {
            id: project.clone(),
            name,
        }))
    }

    /// The element pins of every approved task not marked done.
    fn planned(orbits: &[Orbit]) -> Vec<PlannedPin> {
        orbits
            .iter()
            .flat_map(|orbit| {
                (orbit.plan.tasks.iter().zip(&orbit.progress))
                    .filter(|(_, progress)| !progress.done)
                    .flat_map(|(task, _)| {
                        task.elements.iter().map(|pin| PlannedPin {
                            workflow_id: orbit.plan.workflow_id.clone(),
                            version: orbit.plan.version,
                            task: task.number,
                            pin: pin.clone(),
                        })
                    })
            })
            .collect()
    }

    /// The state an unbuilt element takes from the tasks that build it.
    fn working(orbits: &[Orbit], states: &[Vec<NodeState>]) -> HashMap<String, NodeState> {
        let mut by_element: HashMap<String, Vec<NodeState>> = HashMap::new();
        for (orbit, states) in orbits.iter().zip(states) {
            for (task, state) in orbit.plan.tasks.iter().zip(states) {
                for pin in &task.elements {
                    by_element.entry(pin.id.clone()).or_default().push(*state);
                }
            }
        }
        by_element
            .into_iter()
            .filter_map(|(id, states)| {
                let state = match NodeState::of(&states)? {
                    // Its task may start or waits; the element itself is only planned.
                    NodeState::Ready | NodeState::Waiting => NodeState::Approved,
                    other => other,
                };
                Some((id, state))
            })
            .collect()
    }
}

impl NodeState {
    /// The state of a node over what it holds: what runs or broke first, done only when all is.
    fn of(states: &[NodeState]) -> Option<NodeState> {
        let any = |state| states.contains(&state);
        if states.is_empty() {
            None
        } else if any(Self::Running) {
            Some(Self::Running)
        } else if any(Self::Gap) {
            Some(Self::Gap)
        } else if states.iter().all(|state| *state == Self::Done) {
            Some(Self::Done)
        } else if any(Self::Ready) {
            Some(Self::Ready)
        } else if any(Self::Waiting) {
            Some(Self::Waiting)
        } else if any(Self::Approved) || any(Self::Done) {
            Some(Self::Approved)
        } else if any(Self::Draft) {
            Some(Self::Draft)
        } else {
            Some(Self::Idea)
        }
    }
}

/// What orbits one node: the states under it and their tasks counted.
#[derive(Default)]
struct Under {
    states: Vec<NodeState>,
    progress: Option<Progress>,
}

impl Under {
    fn add(&mut self, state: NodeState, progress: Option<Progress>) {
        self.states.push(state);
        if let Some(more) = progress {
            let sum = self.progress.get_or_insert_default();
            sum.done += more.done;
            sum.total += more.total;
        }
    }

    fn merge(&mut self, other: &Under) {
        self.states.extend(&other.states);
        if let Some(more) = other.progress {
            let sum = self.progress.get_or_insert_default();
            sum.done += more.done;
            sum.total += more.total;
        }
    }

    fn state(&self) -> Option<NodeState> {
        NodeState::of(&self.states)
    }
}

/// The drawing while it is put together.
#[derive(Default)]
struct Sky {
    nodes: Vec<GalaxyNode>,
    links: Vec<GalaxyLink>,
}

impl Sky {
    fn part_id(id: &PartId) -> String {
        format!("part:{id}")
    }

    fn outcome_id(id: &OutcomeId) -> String {
        format!("outcome:{id}")
    }

    fn plan_id(id: &PlanId) -> String {
        format!("plan:{id}")
    }

    fn task_id(plan: &PlanId, number: u32) -> String {
        format!("task:{plan}/{number}")
    }

    fn element_kind(element: &DesignElement) -> &'static str {
        match element.content {
            ElementContent::Screen(_) => "screen",
            ElementContent::Table(_) => "table",
            ElementContent::Flow(_) => "flow",
            ElementContent::Technology(_) => "technology",
        }
    }

    fn element_id(element: &DesignElement) -> String {
        format!("{}:{}", Self::element_kind(element), element.id)
    }

    fn link(&mut self, from: &str, to: &str, kind: LinkRole) {
        self.links.push(GalaxyLink {
            from: from.into(),
            to: to.into(),
            kind,
        });
    }

    /// A screen leads to screens only, a table references tables only, and a flow passes through
    /// both.
    fn element_links(&mut self, element: &DesignElement) {
        let from = Self::element_id(element);
        match &element.content {
            ElementContent::Screen(screen) => {
                for link in &screen.leads_to {
                    self.link(&from, &format!("screen:{}", link.screen), LinkRole::LeadsTo);
                }
            }
            ElementContent::Table(table) => {
                for column in table.columns.iter().filter_map(|c| c.references.as_ref()) {
                    self.link(
                        &from,
                        &format!("table:{}", column.table),
                        LinkRole::References,
                    );
                }
            }
            ElementContent::Flow(flow) => {
                for screen in &flow.screens {
                    self.link(&from, &format!("screen:{screen}"), LinkRole::References);
                }
                let tables: BTreeSet<_> = flow.reads.iter().chain(&flow.writes).collect();
                for table in tables {
                    self.link(&from, &format!("table:{table}"), LinkRole::References);
                }
            }
            ElementContent::Technology(_) => {}
        }
    }

    /// Every task's state in its plan's order, and the links tasks make.
    fn tasks(&mut self, orbits: &[Orbit]) -> Vec<Vec<NodeState>> {
        let done: HashSet<(&PlanId, u32)> = orbits
            .iter()
            .flat_map(|orbit| {
                (orbit.progress.iter())
                    .filter(|progress| progress.done)
                    .map(|progress| (&orbit.plan.plan_id, progress.task))
            })
            .collect();
        let mut states = Vec::with_capacity(orbits.len());
        for Orbit { plan, progress } in orbits {
            let mut own = Vec::with_capacity(plan.tasks.len());
            for (at, task) in plan.tasks.iter().enumerate() {
                let from = Self::task_id(&plan.plan_id, task.number);
                let mut waits = false;
                for after in &task.needs {
                    let target = match after {
                        TaskParent::Local(number) => (&plan.plan_id, *number),
                        TaskParent::Plan { plan_id, task } => (plan_id, *task),
                    };
                    waits |= !done.contains(&target);
                    self.link(&from, &Self::task_id(target.0, target.1), LinkRole::Needs);
                }
                for pin in &task.elements {
                    // The pin holds no kind; the link that names no node is dropped later.
                    for kind in ["screen", "table", "flow", "technology"] {
                        self.link(&from, &format!("{kind}:{}", pin.id), LinkRole::Builds);
                    }
                }
                own.push(match progress.get(at) {
                    None => NodeState::Draft,
                    Some(progress) if progress.done => NodeState::Done,
                    Some(progress) => match progress.state {
                        Some(AttemptState::Running) => NodeState::Running,
                        Some(AttemptState::Committed) => NodeState::Waiting,
                        _ if plan.superseded => NodeState::Approved,
                        _ if waits => NodeState::Waiting,
                        _ => NodeState::Ready,
                    },
                });
            }
            states.push(own);
        }
        states
    }

    fn task_node(plan: &PlanOutline, task: &TaskOutline, state: NodeState) -> GalaxyNode {
        GalaxyNode {
            id: Self::task_id(&plan.plan_id, task.number),
            kind: "task".into(),
            parent: Some(match task.part_of {
                Some(whole) => Self::task_id(&plan.plan_id, whole),
                None => Self::plan_id(&plan.plan_id),
            }),
            title: task.title.clone(),
            state,
            progress: None,
            reference: GalaxyRef {
                workflow_id: Some(plan.workflow_id.clone()),
                version: Some(plan.version),
                task: Some(task.number),
                ..GalaxyRef::default()
            },
        }
    }

    /// The nodes within the bound, and the links whose two ends are among them, each once.
    fn galaxy(self, project: GalaxyProject) -> Galaxy {
        let Self {
            mut nodes,
            mut links,
        } = self;
        let truncated = nodes.len() > NODES_MAX;
        nodes.truncate(NODES_MAX);
        let kept: HashSet<&str> = nodes.iter().map(|node| node.id.as_str()).collect();
        let mut seen = HashSet::new();
        links.retain(|link| {
            kept.contains(link.from.as_str())
                && kept.contains(link.to.as_str())
                && seen.insert(link.clone())
        });
        Galaxy {
            project,
            nodes,
            links,
            truncated,
        }
    }
}
