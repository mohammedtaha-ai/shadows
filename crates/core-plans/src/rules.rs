//! One job: what makes a plan invalid or unready.
//!
//! One validator answers both levels, so the web client's list of what blocks
//! approval and the approval route's refusal never disagree. Problems come in a
//! stable order — tasks ascending, then links in stored order, then a cycle —
//! so the same plan always yields the same list.

use std::collections::{BTreeSet, HashSet};

use super::dependency_graph::DependencyGraph;

use super::model::Model;
use super::model::{Link, LinkKind, PlanContent};
use crate::tier::{TaskTier, Tier};
use crate::{PlanOp, TaskContent, WritePaths};

/// One broken or missing thing, named so a person can act on it: tasks as `T4`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct Problem {
    pub message: String,
}

impl Problem {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl Rules {
    /// What every edit's final state must hold. Empty means
    /// the content may be stored as a `Draft`.
    pub fn edit_problems(content: &PlanContent) -> Vec<Problem> {
        Rules::edit_problems_after_removing(content, &BTreeSet::new())
    }
}

/// An acceptance item no check of its task proves: something to know before approving, never a
/// reason to refuse.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct UnprovenItem {
    pub task: u32,
    pub item: u32,
    pub text: String,
}

impl Rules {
    /// The acceptance items no check proves, tasks ascending. A task that only changes words is
    /// left out: a test of a wording proves nothing worth its keeping. The person's choice of
    /// less care leaves nothing out: they still see what nobody proves. `tiers` are its tasks'.
    pub fn unproven(content: &PlanContent, tiers: &[TaskTier]) -> Vec<UnprovenItem> {
        let only_words = |t: &TaskTier| t.computed.max(t.tier) == Tier::Words;
        let mut out = Vec::new();
        for (&n, task) in &content.tasks {
            if tiers.iter().any(|t| t.task == n && only_words(t)) {
                continue;
            }
            let checks = || task.contract.iter().flat_map(|c| &c.checks);
            let unproven = (task.acceptance.iter())
                .filter(|item| !checks().any(|check| check.proves.contains(&item.number)));
            out.extend(unproven.map(|item| UnprovenItem {
                task: n,
                item: item.number,
                text: item.text.clone(),
            }));
        }
        out
    }

    /// [`Self::edit_problems`], plus what a plan needs before it can be
    /// approved. Empty means the content may be frozen.
    pub fn approval_problems(content: &PlanContent) -> Vec<Problem> {
        let mut problems = Rules::edit_problems(content);
        if content.title.trim().is_empty() {
            problems.push(Problem::new("the plan has no title"));
        }
        if content.tasks.is_empty() {
            problems.push(Problem::new("the plan has no tasks"));
        }
        for (n, task) in &content.tasks {
            if task.goal.trim().is_empty() {
                problems.push(Problem::new(format!("T{n} has no goal")));
            }
            if task.acceptance.is_empty() {
                problems.push(Problem::new(format!("T{n} has no acceptance item")));
            }
        }
        problems.extend(crate::task_contract::ContractRules::approval_problems(
            content,
        ));
        problems
    }
}

impl Rules {
    /// [`Self::edit_problems`] for the state an edit left behind: a link still
    /// naming a task the same edit removed says so ("T4 is still linked from
    /// T2"), instead of calling it a task that never existed. Nothing is
    /// removed implicitly.
    pub(super) fn edit_problems_after_removing(
        content: &PlanContent,
        removed: &BTreeSet<u32>,
    ) -> Vec<Problem> {
        let mut problems = crate::phases::PhaseRules::problems(content);
        problems.extend(crate::task_contract::ContractRules::problems(content));
        for (&n, task) in &content.tasks {
            if n == 0 || task.number == 0 {
                problems.push(Problem::new("T0 is not a task number; numbers start at 1"));
            }
            if task.number != n {
                problems.push(Problem::new(format!(
                    "the task stored as T{n} is numbered T{}",
                    task.number
                )));
            }
            let mut seen = BTreeSet::new();
            let repeated: BTreeSet<u32> = task
                .acceptance
                .iter()
                .filter(|item| !seen.insert(item.number))
                .map(|item| item.number)
                .collect();
            for item in repeated {
                problems.push(Problem::new(format!(
                    "T{n} has more than one acceptance item {item}"
                )));
            }
            for (field, paths) in [("reads", &task.reads), ("writes", &task.writes)] {
                for path in paths.iter().filter(|path| Self::leaves_project(path)) {
                    problems.push(Problem::new(format!(
                        "T{n} {field} `{path}` leaves the project"
                    )));
                }
            }
        }
        let mut seen_links = HashSet::new();
        let mut reported_links = HashSet::new();
        for link in &content.links {
            let identity = (link.task, link.after.clone(), link.kind);
            if !seen_links.insert(identity.clone()) && reported_links.insert(identity) {
                problems.push(Problem::new(format!(
                    "{} occurs more than once",
                    Model::link_name(link.task, &link.after, link.kind)
                )));
            }
            problems.extend(
                link_problems(content, removed, link)
                    .into_iter()
                    .map(Problem::new),
            );
        }
        if let Some(tasks) = cycle(content) {
            let names = tasks;
            problems.push(Problem::new(format!(
                "these links form a cycle: {}",
                names.join(", ")
            )));
        }
        problems
    }

    /// A task path is project-relative with forward slashes: an absolute path, a drive, a
    /// backslash or a `..` part would name a file outside the project folder.
    fn leaves_project(path: &str) -> bool {
        path.starts_with('/')
            || path.contains('\\')
            || path.contains(':')
            || path.split('/').any(|part| part == "..")
    }

    pub(crate) fn exact_reads(task: &TaskContent) -> impl Iterator<Item = &str> {
        task.reads
            .iter()
            .map(String::as_str)
            .filter(|path| !path.contains(['*', '?', '[']))
    }

    pub(crate) fn read_warnings(
        content: &PlanContent,
        ops: &[PlanOp],
        present: &HashSet<String>,
    ) -> Vec<String> {
        let numbers: BTreeSet<_> = ops.iter().filter_map(PlanOp::edited_task_number).collect();
        let writes = std::cell::OnceCell::new();
        let mut warnings = Vec::new();
        for task in numbers.iter().filter_map(|n| content.tasks.get(n)) {
            for path in Self::exact_reads(task).filter(|path| !present.contains(*path)) {
                let writes = writes.get_or_init(|| {
                    content
                        .tasks
                        .values()
                        .filter_map(|task| WritePaths::new(&task.writes).ok())
                        .collect::<Vec<_>>()
                });
                if !writes.iter().any(|writes| writes.admits(path)) {
                    warnings.push(format!(
                        "T{} reads `{path}`, which is not in the project and no task of this \
                         plan writes it",
                        task.number
                    ));
                }
            }
        }
        warnings
    }
}

fn link_problems(content: &PlanContent, removed: &BTreeSet<u32>, link: &Link) -> Vec<String> {
    if link.after.number() == 0 {
        return vec!["T0 is not a task number; numbers start at 1".into()];
    }
    let mut ends = vec![(link.task, link.after.to_string(), "to")];
    if let Some(after) = link.after.local() {
        ends.insert(0, (after, format!("T{}", link.task), "from"));
        if link.task == after {
            ends.truncate(1);
        }
    }
    let missing: Vec<String> = ends
        .iter()
        .filter(|(end, _, _)| !content.tasks.contains_key(end))
        .map(|(end, other, direction)| {
            if removed.contains(end) {
                format!("T{end} is still linked {direction} {other}")
            } else {
                format!("the link {direction} {other} names T{end}, which does not exist")
            }
        })
        .collect();
    if !missing.is_empty() {
        return missing;
    }
    if link.after.local() == Some(link.task) {
        return vec![format!("T{} cannot be linked to itself", link.task)];
    }
    let name = Model::link_name(link.task, &link.after, link.kind);
    match link.kind {
        LinkKind::Needs if !link.waiting_items.is_empty() => vec![format!(
            "{name} names acceptance items; a needs link waits for the whole task"
        )],
        LinkKind::Needs => vec![],
        LinkKind::CompletesAfter if link.waiting_items.is_empty() => {
            vec![format!("{name} names no acceptance item")]
        }
        LinkKind::CompletesAfter => {
            let waiting = &content.tasks[&link.task];
            link.waiting_items
                .iter()
                .filter(|&&n| !waiting.acceptance.iter().any(|item| item.number == n))
                .map(|n| format!("T{} has no acceptance item {n}", link.task))
                .collect()
        }
    }
}

/// Each task is two events, start and complete, start before complete.
/// `B needs A`: complete(A) → start(B). `B completes_after A`: complete(A) → complete(B).
/// A cycle is a strongly connected set of more than one event; its tasks are
/// named, never a task that merely comes after it. When several exist, the one
/// whose sorted task list is smallest is reported, so the message is stable.
fn cycle(content: &PlanContent) -> Option<Vec<String>> {
    let mut graph = DependencyGraph::new();
    for task in content.tasks.values() {
        graph.phases("", task);
    }
    for task in content.tasks.values() {
        for phase in &task.phases {
            for target in &phase.waits_for {
                if let crate::PhaseRef::Local {
                    task: number,
                    phase: id,
                } = target
                {
                    graph.wait(
                        ("", task.number, phase.id.as_str()),
                        ("", *number, id.as_str()),
                    );
                }
            }
        }
    }
    for link in &content.links {
        graph.link("", link);
    }
    graph
        .cycle()
        .map(|tasks| tasks.into_iter().map(|event| event.task_label()).collect())
}

pub struct Rules;
