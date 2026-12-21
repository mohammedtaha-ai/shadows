//! One job: applying one batch of plan edits.
//!
//! The batch is refused as a whole or applied as a whole. What can be judged
//! from the operations alone is refused first; otherwise every operation is
//! applied in order and the final state is checked, so a task can be added and
//! linked in one call.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::dependencies::TaskParent;
use super::model::Model;
use super::model::{Link, LinkKind, PlanContent, TaskContent};
use super::rules::Problem;
use super::rules::Rules;

/// One edit operation. The names are the `plan_edit` tool's, exactly.
#[derive(
    Debug,
    Clone,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PlanOp {
    BindingPut {
        binding: super::AgreementBinding,
    },
    BindingRemove {
        task: u32,
        #[schemars(with = "String")]
        agreement_id: core_design::AgreementId,
        role: core_design::AgreementRole,
    },
    PlanPut {
        title: String,
        goal: String,
    },
    TaskAdd {
        task: TaskContent,
    },
    TaskUpdate {
        task: TaskContent,
    },
    /// Replaces only the fields `set` gives; every other field of the task stays.
    TaskPatch {
        number: u32,
        set: TaskFields,
    },
    PhasesSet {
        task: u32,
        phases: Vec<crate::PhaseInput>,
    },
    TaskRemove {
        number: u32,
    },
    /// Adds the link, or replaces the one with the same `task`, `after` and
    /// `kind`: at most one link of each kind between two tasks.
    LinkPut {
        link: Link,
    },
    LinkRemove {
        task: u32,
        after: TaskParent,
        kind: LinkKind,
    },
    /// Ties the plan to roadmap outcomes it serves, each the project's; an outcome
    /// already linked stays. A plan is approved only once it serves one.
    OutcomesLink {
        #[schemars(with = "Vec<String>")]
        #[schema(value_type = Vec<String>)]
        outcomes: Vec<core_design::OutcomeId>,
    },
}

/// The fields a `task_patch` replaces. An absent field keeps the task's; a given one replaces
/// it (an empty list empties it). `contract: null` removes the contract; null is refused for
/// every other field. Serializing keeps absent and null apart, since an edit's fingerprint is
/// the JSON of its operations.
#[derive(
    Debug,
    Clone,
    Default,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
#[serde(default, deny_unknown_fields)]
pub struct TaskFields {
    #[serde(
        deserialize_with = "TaskFields::given",
        skip_serializing_if = "Option::is_none"
    )]
    pub title: Option<String>,
    #[serde(
        deserialize_with = "TaskFields::given",
        skip_serializing_if = "Option::is_none"
    )]
    pub goal: Option<String>,
    #[serde(
        deserialize_with = "TaskFields::given",
        skip_serializing_if = "Option::is_none"
    )]
    pub reads: Option<Vec<String>>,
    #[serde(
        deserialize_with = "TaskFields::given",
        skip_serializing_if = "Option::is_none"
    )]
    pub writes: Option<Vec<String>>,
    #[serde(
        deserialize_with = "TaskFields::given",
        skip_serializing_if = "Option::is_none"
    )]
    pub acceptance: Option<Vec<super::model::AcceptanceItem>>,
    /// Absent keeps the contract, null removes it, a value replaces it.
    #[serde(
        deserialize_with = "TaskFields::given",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<crate::TaskContract>")]
    #[schema(value_type = Option<crate::TaskContract>)]
    pub contract: Option<Option<crate::TaskContract>>,
}

impl TaskFields {
    /// A field that is present: its value, never read as absent. For `contract` the value is
    /// itself an Option, so null reads as a removal.
    fn given<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
    where
        D: serde::Deserializer<'de>,
        T: serde::Deserialize<'de>,
    {
        T::deserialize(deserializer).map(Some)
    }

    fn sets_nothing(&self) -> bool {
        *self == Self::default()
    }

    fn apply(&self, task: &mut TaskContent) {
        if let Some(title) = &self.title {
            task.title = title.clone();
        }
        if let Some(goal) = &self.goal {
            task.goal = goal.clone();
        }
        if let Some(reads) = &self.reads {
            task.reads = reads.clone();
        }
        if let Some(writes) = &self.writes {
            task.writes = writes.clone();
        }
        if let Some(acceptance) = &self.acceptance {
            task.acceptance = acceptance.clone();
        }
        if let Some(contract) = &self.contract {
            task.contract = contract.clone();
        }
    }
}

/// A batch that held: the new content, and what it touched.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct Applied {
    pub content: PlanContent,
    /// Sorted, without repeats: every task a `task_*` op named and both ends
    /// of every `link_*` op.
    pub changed_tasks: Vec<u32>,
    /// One line a person can read, e.g. `2 changes: added T4, linked T4 → T2`.
    pub summary: String,
}

/// What one operation acts on. Two operations on one object in a batch are
/// refused rather than resolved by their order.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Object {
    Plan,
    Task(u32),
    Link(u32, TaskParent, LinkKind),
    Binding(u32, core_design::AgreementId, core_design::AgreementRole),
    Outcomes,
}

impl Object {
    /// A link's identity: at most one link of each kind between two tasks.
    fn of_link(l: &Link) -> Self {
        Object::Link(l.task, l.after.clone(), l.kind)
    }

    fn name(&self) -> String {
        match self {
            Object::Plan => "the plan".to_string(),
            Object::Task(n) => format!("T{n}"),
            Object::Link(task, after, kind) => Model::link_name(*task, after, *kind),
            Object::Binding(task, id, role) => format!("T{task} {role:?} agreement {id}"),
            Object::Outcomes => "the plan's outcomes".to_string(),
        }
    }
}

impl PlanOp {
    fn object(&self) -> Object {
        match self {
            PlanOp::PlanPut { .. } => Object::Plan,
            PlanOp::BindingPut { binding } => {
                Object::Binding(binding.task, binding.agreement_id.clone(), binding.role)
            }
            PlanOp::BindingRemove {
                task,
                agreement_id,
                role,
            } => Object::Binding(*task, agreement_id.clone(), *role),
            PlanOp::TaskAdd { task } | PlanOp::TaskUpdate { task } => Object::Task(task.number),
            PlanOp::TaskRemove { number } | PlanOp::TaskPatch { number, .. } => {
                Object::Task(*number)
            }
            PlanOp::PhasesSet { task, .. } => Object::Task(*task),
            PlanOp::LinkPut { link } => Object::of_link(link),
            PlanOp::LinkRemove { task, after, kind } => Object::Link(*task, after.clone(), *kind),
            PlanOp::OutcomesLink { .. } => Object::Outcomes,
        }
    }

    /// The task as this operation leaves it, for an op that adds or changes one: what an
    /// edit's file checks and read warnings look at before the batch is applied.
    pub(crate) fn task_after(&self, current: &PlanContent) -> Option<TaskContent> {
        match self {
            PlanOp::TaskAdd { task } | PlanOp::TaskUpdate { task } => Some(task.clone()),
            PlanOp::TaskPatch { number, set } => current.tasks.get(number).map(|task| {
                let mut task = task.clone();
                set.apply(&mut task);
                task
            }),
            PlanOp::PhasesSet { task, .. } => current.tasks.get(task).cloned(),
            _ => None,
        }
    }

    pub(crate) fn edited_task_number(&self) -> Option<u32> {
        match self {
            PlanOp::TaskAdd { task } | PlanOp::TaskUpdate { task } => Some(task.number),
            PlanOp::TaskPatch { number, .. } | PlanOp::PhasesSet { task: number, .. } => {
                Some(*number)
            }
            _ => None,
        }
    }

    /// Every task number the operation names.
    fn numbers(&self) -> Vec<u32> {
        match self {
            PlanOp::PlanPut { .. } => vec![],
            PlanOp::BindingPut { binding } => vec![binding.task],
            PlanOp::BindingRemove { task, .. } => vec![*task],
            PlanOp::TaskAdd { task } | PlanOp::TaskUpdate { task } => vec![task.number],
            PlanOp::TaskRemove { number } | PlanOp::TaskPatch { number, .. } => vec![*number],
            PlanOp::PhasesSet { task, .. } => vec![*task],
            PlanOp::LinkPut { link } => std::iter::once(link.task)
                .chain(link.after.local())
                .collect(),
            PlanOp::LinkRemove { task, after, .. } => {
                std::iter::once(*task).chain(after.local()).collect()
            }
            PlanOp::OutcomesLink { .. } => vec![],
        }
    }
}

impl Ops {
    /// Applies `ops` in order to a copy of `current`. Refused, with every
    /// problem found, when an operation cannot apply or the final state breaks
    /// an edit rule; `current` is never changed.
    pub fn apply(current: &PlanContent, ops: &[PlanOp]) -> Result<Applied, Vec<Problem>> {
        let refusals = refusals(current, ops);
        if !refusals.is_empty() {
            return Err(refusals);
        }

        let mut content = current.clone();
        let mut parts = Vec::with_capacity(ops.len());
        let mut changed = BTreeSet::new();
        let mut removed = BTreeSet::new();
        for op in ops {
            changed.extend(op.numbers());
            parts.push(apply_one(&mut content, op, &mut removed));
        }

        let mut problems = Rules::edit_problems_after_removing(&content, &removed);
        for binding in &content.bindings {
            if !content.tasks.contains_key(&binding.task) {
                problems.push(Problem::new(format!(
                    "binding names missing T{}",
                    binding.task
                )));
            }
            if binding.version < 1 || binding.operations.is_empty() {
                problems.push(Problem::new(
                    "a binding needs a positive version and operations",
                ));
            }
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        let count = match ops.len() {
            1 => "1 change".to_string(),
            n => format!("{n} changes"),
        };
        Ok(Applied {
            content,
            changed_tasks: changed.into_iter().collect(),
            summary: format!("{count}: {}", parts.join(", ")),
        })
    }
}

/// Applies one operation already known to apply, and says what it did.
fn apply_one(content: &mut PlanContent, op: &PlanOp, removed: &mut BTreeSet<u32>) -> String {
    match op {
        PlanOp::BindingPut { binding } => {
            content.bindings.retain(|b| {
                !(b.task == binding.task
                    && b.agreement_id == binding.agreement_id
                    && b.role == binding.role)
            });
            content.bindings.push(binding.clone());
            content
                .bindings
                .sort_by_key(|b| (b.task, b.agreement_id.to_string(), format!("{:?}", b.role)));
            format!("bound T{} to agreement v{}", binding.task, binding.version)
        }
        PlanOp::BindingRemove {
            task,
            agreement_id,
            role,
        } => {
            content.bindings.retain(|b| {
                !(b.task == *task && b.agreement_id == *agreement_id && b.role == *role)
            });
            format!("removed T{task} agreement binding")
        }
        PlanOp::PlanPut { title, goal } => {
            content.title = title.clone();
            content.goal = goal.clone();
            "renamed the plan".to_string()
        }
        PlanOp::TaskAdd { task } => {
            content.tasks.insert(task.number, task.clone());
            format!("added T{}", task.number)
        }
        PlanOp::TaskUpdate { task } => {
            let mut updated = task.clone();
            updated.phases = content.tasks[&task.number].phases.clone();
            content.tasks.insert(task.number, updated);
            format!("updated T{}", task.number)
        }
        PlanOp::TaskPatch { number, set } => {
            set.apply(content.tasks.get_mut(number).expect("validated task"));
            format!("updated T{number}")
        }
        PlanOp::PhasesSet { task, phases } => {
            content.tasks.get_mut(task).expect("validated task").phases = phases
                .iter()
                .enumerate()
                .map(|(index, input)| crate::Phase {
                    id: input.id.clone().unwrap_or_else(crate::PhaseId::generate),
                    number: (index + 1) as u32,
                    title: input.title.trim().into(),
                    goal: input.goal.trim().into(),
                    acceptance: input.acceptance.clone(),
                    waits_for: input.waits_for.clone(),
                })
                .collect();
            format!("set phases of T{task}")
        }
        PlanOp::TaskRemove { number } => {
            content.tasks.remove(number);
            content.bindings.retain(|b| b.task != *number);
            removed.insert(*number);
            format!("removed T{number}")
        }
        PlanOp::LinkPut { link } => {
            match content
                .links
                .iter_mut()
                .find(|l| Object::of_link(l) == op.object())
            {
                Some(existing) => *existing = link.clone(),
                None => content.links.push(link.clone()),
            }
            format!("linked T{} → {}", link.task, link.after)
        }
        PlanOp::LinkRemove { task, after, .. } => {
            content.links.retain(|l| Object::of_link(l) != op.object());
            format!("unlinked T{task} → {after}")
        }
        // The link is a row beside the plan, written by the edit's store; the content stays.
        PlanOp::OutcomesLink { outcomes } => format!(
            "linked to {} roadmap outcome{}",
            outcomes.len(),
            if outcomes.len() == 1 { "" } else { "s" }
        ),
    }
}

/// What can be refused from the operations and `current` alone, in op order.
/// An object named twice is reported once, and its operations are not judged
/// further: which of them the writer meant is exactly what is unknown.
fn refusals(current: &PlanContent, ops: &[PlanOp]) -> Vec<Problem> {
    if ops.is_empty() {
        return vec![Problem::new("an edit needs at least one operation")];
    }
    let mut uses: HashMap<Object, usize> = HashMap::new();
    for op in ops {
        *uses.entry(op.object()).or_default() += 1;
    }
    let mut reported = HashSet::new();
    let mut problems = Vec::new();
    for op in ops {
        let object = op.object();
        if uses[&object] > 1 {
            if reported.insert(object.clone()) {
                problems.push(Problem::new(format!(
                    "two operations on {} in one edit",
                    object.name()
                )));
            }
        } else if let Some(message) = refusal(current, op) {
            problems.push(Problem::new(message));
        }
    }
    problems
}

fn refusal(current: &PlanContent, op: &PlanOp) -> Option<String> {
    if op.numbers().contains(&0) {
        return Some("T0 is not a task number; numbers start at 1".to_string());
    }
    let exists = |n: &u32| current.tasks.contains_key(n);
    match op {
        PlanOp::OutcomesLink { outcomes } if outcomes.is_empty() => {
            Some("outcomes_link names no outcome".into())
        }
        PlanOp::PhasesSet { task, phases } => {
            let Some(old) = current.tasks.get(task) else {
                return Some(format!("T{task} does not exist in this plan"));
            };
            if phases.len() > u32::MAX as usize {
                return Some("too many phases in one task".into());
            }
            let mut seen = HashSet::new();
            for id in phases.iter().filter_map(|p| p.id.as_ref()) {
                if !old.phases.iter().any(|p| p.id == *id) || !seen.insert(id) {
                    return Some(format!("T{task}: unknown or repeated phase id {id}"));
                }
            }
            None
        }
        PlanOp::TaskAdd { task } if !task.phases.is_empty() => {
            Some("use phases_set to create phases with server identities".into())
        }
        PlanOp::TaskUpdate { task }
            if !task.phases.is_empty()
                && current
                    .tasks
                    .get(&task.number)
                    .is_some_and(|old| old.phases != task.phases) =>
        {
            Some("use phases_set to change phases".into())
        }
        PlanOp::TaskAdd { task } if exists(&task.number) => Some(format!(
            "T{} already exists; use task_update to change it",
            task.number
        )),
        PlanOp::TaskUpdate {
            task: TaskContent { number, .. },
        }
        | PlanOp::TaskRemove { number }
        | PlanOp::TaskPatch { number, .. }
            if !exists(number) =>
        {
            Some(format!("T{number} does not exist in this plan"))
        }
        PlanOp::TaskPatch { number, set } if set.sets_nothing() => {
            Some(format!("T{number}: task_patch sets nothing"))
        }
        PlanOp::LinkRemove { task, after, kind }
            if !current
                .links
                .iter()
                .any(|l| Object::of_link(l) == op.object()) =>
        {
            Some(format!(
                "{} does not exist",
                Model::link_name(*task, after, *kind)
            ))
        }
        _ => None,
    }
}

pub struct Ops;
