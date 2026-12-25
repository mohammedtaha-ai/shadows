//! One job: a task of an approved version divided into parts — which piece each part holds,
//! and what the task and its parts then read as.
//!
//! The approved rows never change. A part only refers to pieces of its task's contract, so
//! what the parts and the closing step promise together is exactly what was approved. The
//! task keeps its number, waits for its parts and keeps the pieces no part took: that is its
//! closing step.
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::model::{Link, LinkKind, PlanContent, PlanTask, TaskContent, TaskId};
use crate::rules::Problem;
use crate::task_contract::{FileAction, FileWork, TaskCheck, TaskContract};
use crate::{Plan, TaskParent};

/// A task's number as people read it: `T12`, and `T12.1` for its first part.
///
/// A part's number is its task's and its place put together, so it is the same in every
/// version its task is unchanged in, and no approved or added task can hold it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TaskLabel(pub u32);

impl TaskLabel {
    /// Numbers from here on are parts: this, then the task times `SPAN`, then the place.
    const PARTS: u32 = 1_000_000;
    const SPAN: u32 = 1_000;

    /// The number of part `ordinal` of task `parent`.
    pub fn part(parent: u32, ordinal: u32) -> Option<u32> {
        (1..Self::SPAN).contains(&ordinal).then_some(())?;
        parent
            .checked_mul(Self::SPAN)?
            .checked_add(Self::PARTS + ordinal)
            .filter(|_| parent < Self::PARTS)
    }

    /// The task this number is a part of, and its place there.
    pub fn part_of(self) -> Option<(u32, u32)> {
        let place = self.0.checked_sub(Self::PARTS)?;
        Some((place / Self::SPAN, place % Self::SPAN))
    }

    /// The task whose contract this number's work belongs to: itself, or the one it is part of.
    pub fn whole(self) -> u32 {
        self.part_of().map_or(self.0, |(parent, _)| parent)
    }
}

impl fmt::Display for TaskLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.part_of() {
            Some((parent, ordinal)) => write!(f, "T{parent}.{ordinal}"),
            None => write!(f, "T{}", self.0),
        }
    }
}

/// One part to divide off a task: the pieces of the task's contract it takes.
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
#[serde(deny_unknown_fields)]
pub struct SplitPart {
    pub title: String,
    /// What this part is for, when its title does not say enough.
    #[serde(default)]
    pub goal: String,
    /// Numbers of the task's acceptance items this part meets.
    #[serde(default)]
    pub acceptance: Vec<u32>,
    /// Paths of the task's create, modify or delete files.
    #[serde(default)]
    pub files: Vec<String>,
    /// Ids of the task's symbols.
    #[serde(default)]
    pub symbols: Vec<String>,
    /// Ids of the task's checks.
    #[serde(default)]
    pub checks: Vec<String>,
    /// The parts that must be done before this one starts, by their place in the list: [1, 3]
    /// for the first and the third.
    #[serde(default)]
    pub needs: Vec<u32>,
}

/// A stored part. Its `needs` are places in the whole split.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SplitRow {
    pub(crate) id: TaskId,
    pub(crate) parent: u32,
    pub(crate) ordinal: u32,
    pub(crate) part: SplitPart,
}

/// A task divided into parts, as the version shows it now.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct TaskSplit {
    /// The task that was divided. It keeps what no part took and closes after them.
    pub task: u32,
    /// The parts' task numbers, in order.
    pub parts: Vec<u32>,
    /// The task as it was approved.
    pub original: TaskContent,
}

/// What a task holds once its parts are done.
#[derive(Debug, Clone, PartialEq)]
pub enum Closing {
    /// Every piece went to a part.
    Nothing,
    /// Only checks, and the acceptance items they prove.
    Checks(Vec<TaskCheck>),
    /// Files, symbols or acceptance items no check of its own proves.
    Work,
}

/// The rows of a version before its splits were laid over them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Approved {
    pub(crate) tasks: Vec<PlanTask>,
    pub(crate) links: Vec<Link>,
}

pub(crate) struct Splits;

impl Splits {
    /// The version's tasks and links with `rows` laid over them, each part after its task.
    pub(crate) fn apply(
        tasks: Vec<PlanTask>,
        links: Vec<Link>,
        rows: Vec<SplitRow>,
    ) -> (Vec<PlanTask>, Vec<Link>, Vec<TaskSplit>) {
        let mut by_task: BTreeMap<u32, Vec<SplitRow>> = BTreeMap::new();
        for row in rows {
            by_task.entry(row.parent).or_default().push(row);
        }
        let mut shown = Vec::with_capacity(tasks.len());
        let mut splits = Vec::new();
        for task in tasks {
            let Some(rows) = by_task.get(&task.content.number) else {
                shown.push(task);
                continue;
            };
            shown.push(PlanTask {
                id: task.id,
                part_of: None,
                content: Self::rest(&task.content, rows),
            });
            shown.extend(rows.iter().map(|row| PlanTask {
                id: row.id.clone(),
                part_of: Some(row.parent),
                content: Self::part(&task.content, row, rows),
            }));
            splits.push(TaskSplit {
                task: task.content.number,
                parts: rows.iter().filter_map(Self::number).collect(),
                original: task.content,
            });
        }
        let mut drawn = Vec::with_capacity(links.len());
        for mut link in links {
            for row in by_task.get(&link.task).into_iter().flatten() {
                let Some(number) = Self::number(row) else {
                    continue;
                };
                let mut own = Link {
                    task: number,
                    ..link.clone()
                };
                match link.kind {
                    LinkKind::Needs => drawn.push(own),
                    LinkKind::CompletesAfter => {
                        own.waiting_items
                            .retain(|item| row.part.acceptance.contains(item));
                        link.waiting_items
                            .retain(|item| !row.part.acceptance.contains(item));
                        if !own.waiting_items.is_empty() {
                            drawn.push(own);
                        }
                    }
                }
            }
            if link.kind == LinkKind::Needs || !link.waiting_items.is_empty() {
                drawn.push(link);
            }
        }
        for rows in by_task.values() {
            for row in rows {
                let Some(number) = Self::number(row) else {
                    continue;
                };
                let needs = |task: u32, after: u32, label: &str| Link {
                    task,
                    after: TaskParent::Local(after),
                    kind: LinkKind::Needs,
                    label: label.into(),
                    waiting_items: Vec::new(),
                };
                drawn.push(needs(row.parent, number, "its part"));
                for place in &row.part.needs {
                    if let Some(after) = TaskLabel::part(row.parent, *place) {
                        drawn.push(needs(number, after, "the part before it"));
                    }
                }
            }
        }
        (shown, drawn, splits)
    }

    fn number(row: &SplitRow) -> Option<u32> {
        TaskLabel::part(row.parent, row.ordinal)
    }

    /// The files `part` works on: its own, then those another part holds that its symbols are in.
    fn files(whole: &TaskContract, part: &SplitPart) -> Vec<FileWork> {
        let own = |path: &String| part.files.contains(path);
        let touched: BTreeSet<&str> = (whole.symbols.iter())
            .filter(|symbol| part.symbols.contains(&symbol.id))
            .map(|symbol| symbol.path.as_str())
            .collect();
        whole
            .files
            .iter()
            .filter(|file| file.action != FileAction::Read)
            .filter_map(|file| {
                if own(&file.path) {
                    return Some(file.clone());
                }
                touched.contains(file.path.as_str()).then(|| FileWork {
                    action: FileAction::Modify,
                    ..file.clone()
                })
            })
            .collect()
    }

    /// One part of `whole` as a task: the pieces it took, with everything that holds for all.
    fn part(whole: &TaskContent, row: &SplitRow, rows: &[SplitRow]) -> TaskContent {
        let part = &row.part;
        let contract = whole.contract.as_ref().map(|contract| {
            let mut files = Self::files(contract, part);
            files.extend(
                (contract.files.iter())
                    .filter(|file| file.action == FileAction::Read)
                    .cloned(),
            );
            let elements: Vec<_> = (contract.elements.iter())
                .filter(|pin| part.files.contains(&pin.file))
                .cloned()
                .collect();
            TaskContract {
                work: contract.work,
                tier: contract.tier,
                files,
                symbols: (contract.symbols.iter())
                    .filter(|symbol| part.symbols.contains(&symbol.id))
                    .cloned()
                    .collect(),
                produces: (contract.produces.iter())
                    .filter(|output| Self::makes(part, output))
                    .cloned()
                    .map(|mut output| {
                        output.acceptance.retain(|k| part.acceptance.contains(k));
                        output
                    })
                    .collect(),
                uses: contract.uses.clone(),
                steps: contract.steps.clone(),
                invariants: contract.invariants.clone(),
                forbidden: contract.forbidden.clone(),
                checks: (contract.checks.iter())
                    .filter(|check| part.checks.contains(&check.id))
                    .cloned()
                    .map(|mut check| {
                        check.proves.retain(|k| part.acceptance.contains(k));
                        check
                    })
                    .collect(),
                decisions: contract.decisions.clone(),
                mockups: (contract.mockups.iter())
                    .filter(|pin| {
                        // A design no pinned screen names is every part's.
                        !contract.elements.iter().any(|e| e.id == pin.screen_id)
                            || elements.iter().any(|e| e.id == pin.screen_id)
                    })
                    .cloned()
                    .collect(),
                elements,
            }
        });
        let mut writes: Vec<String> = (contract.iter().flat_map(|c| &c.files))
            .filter(|file| file.action != FileAction::Read)
            .map(|file| file.path.clone())
            .collect();
        if writes.is_empty() {
            writes = whole.writes.clone();
        }
        let mut reads = whole.reads.clone();
        for path in &whole.writes {
            if !reads.contains(path) {
                reads.push(path.clone());
            }
        }
        let others: Vec<String> = (rows.iter())
            .filter(|other| other.ordinal != row.ordinal)
            .filter_map(|other| Some((TaskLabel(Self::number(other)?), &other.part.title)))
            .map(|(label, title)| format!("{label} {title}"))
            .collect();
        let parent = TaskLabel(whole.number);
        let mut goal = String::new();
        if !part.goal.trim().is_empty() {
            goal.push_str(part.goal.trim());
            goal.push_str("\n\n");
        }
        goal.push_str(&format!(
            "This is one part of {parent} \"{}\", whose goal is: {}\nDo only what this part \
             names. Steps, rules and used outputs below are the whole task's.",
            whole.title, whole.goal
        ));
        if !others.is_empty() {
            goal.push_str(&format!(" Its other parts: {}.", others.join("; ")));
        }
        TaskContent {
            number: Self::number(row).unwrap_or(whole.number),
            title: part.title.clone(),
            goal,
            reads,
            writes,
            acceptance: (whole.acceptance.iter())
                .filter(|item| part.acceptance.contains(&item.number))
                .cloned()
                .collect(),
            phases: Vec::new(),
            contract,
        }
    }

    fn makes(part: &SplitPart, output: &crate::ProducedOutput) -> bool {
        output
            .symbol_id
            .as_ref()
            .is_some_and(|id| part.symbols.contains(id))
            || output
                .artifact
                .as_ref()
                .is_some_and(|path| part.files.contains(path))
    }

    /// What `whole` keeps after its parts took theirs.
    fn rest(whole: &TaskContent, rows: &[SplitRow]) -> TaskContent {
        let taken = |of: &dyn Fn(&SplitPart) -> bool| rows.iter().any(|row| of(&row.part));
        let named: Vec<String> = (rows.iter())
            .filter_map(|row| Some((TaskLabel(Self::number(row)?), &row.part.title)))
            .map(|(label, title)| format!("{label} {title}"))
            .collect();
        TaskContent {
            number: whole.number,
            title: whole.title.clone(),
            goal: format!(
                "{}\n\nIts parts do most of it: {}. This is its closing step, after them: what \
                 is still listed here, and that the parts work together.",
                whole.goal,
                named.join("; ")
            ),
            reads: whole.reads.clone(),
            writes: whole.writes.clone(),
            acceptance: (whole.acceptance.iter())
                .filter(|item| !taken(&|part| part.acceptance.contains(&item.number)))
                .cloned()
                .collect(),
            phases: whole.phases.clone(),
            contract: whole.contract.as_ref().map(|contract| {
                let kept = |path: &str| !taken(&|part| part.files.iter().any(|p| p == path));
                let mut rest = contract.clone();
                rest.files.retain(|file| kept(&file.path));
                (rest.symbols).retain(|s| !taken(&|part| part.symbols.contains(&s.id)));
                (rest.produces).retain(|output| !taken(&|part| Self::makes(part, output)));
                (rest.checks).retain(|check| !taken(&|part| part.checks.contains(&check.id)));
                rest.elements.retain(|pin| kept(&pin.file));
                let elements = &rest.elements;
                rest.mockups.retain(|pin| {
                    !contract.elements.iter().any(|e| e.id == pin.screen_id)
                        || elements.iter().any(|e| e.id == pin.screen_id)
                });
                rest
            }),
        }
    }

    /// The rows that divide `parts` off `rest`, what the task still holds, after the `held`
    /// parts it already has; or every reason they cannot.
    pub(crate) fn divide(
        rest: &TaskContent,
        held: u32,
        parts: &[SplitPart],
    ) -> Result<Vec<SplitPart>, Vec<Problem>> {
        const MOST: usize = 20;
        let whole = TaskLabel(rest.number);
        let problems = std::cell::RefCell::new(Vec::<Problem>::new());
        let say = |m: String| problems.borrow_mut().push(Problem::new(m));
        if parts.is_empty() || parts.len() > MOST {
            say(format!(
                "a split has 1 to {MOST} parts, not {}",
                parts.len()
            ));
        }
        let files: Vec<&str> = (rest.contract.iter().flat_map(|c| &c.files))
            .filter(|file| file.action != FileAction::Read)
            .map(|file| file.path.as_str())
            .collect();
        let symbols = rest.contract.iter().flat_map(|c| &c.symbols);
        let checks: Vec<&str> = (rest.contract.iter().flat_map(|c| &c.checks))
            .map(|check| check.id.as_str())
            .collect();
        let items: Vec<String> = rest
            .acceptance
            .iter()
            .map(|a| a.number.to_string())
            .collect();
        let mut taken: BTreeSet<(&str, String)> = BTreeSet::new();
        for (at, part) in parts.iter().enumerate() {
            let name = format!("part {}", at + 1);
            if part.title.trim().is_empty() {
                say(format!("{name} has no title"));
            }
            let mut any = false;
            let mut take = |what: &'static str, id: String, known: bool| {
                any = true;
                if !known {
                    say(format!(
                        "{name} takes {what} `{id}`, which {whole} does not hold"
                    ));
                } else if !taken.insert((what, id.clone())) {
                    say(format!(
                        "{name} takes {what} `{id}`, which an earlier part took"
                    ));
                }
            };
            for item in &part.acceptance {
                let id = item.to_string();
                let known = items.contains(&id);
                take("acceptance item", id, known);
            }
            for path in &part.files {
                take("file", path.clone(), files.contains(&path.as_str()));
            }
            for id in &part.symbols {
                let known = symbols.clone().any(|s| &s.id == id);
                take("symbol", id.clone(), known);
            }
            for id in &part.checks {
                take("check", id.clone(), checks.contains(&id.as_str()));
            }
            if !any {
                say(format!(
                    "{name} takes nothing: give it acceptance items, files, symbols or checks"
                ));
            }
            for place in &part.needs {
                if *place == 0 || *place as usize > parts.len() || *place as usize == at + 1 {
                    say(format!(
                        "{name} needs part {place}, which is not another part of this split"
                    ));
                }
            }
        }
        let problems = problems.into_inner();
        if !problems.is_empty() {
            return Err(problems);
        }
        let mut divided = parts.to_vec();
        for symbol in symbols {
            // A symbol brings its file, unless a part already has it: then it comes after that one.
            let Some(at) = divided.iter().position(|p| p.symbols.contains(&symbol.id)) else {
                continue;
            };
            match divided.iter().position(|p| p.files.contains(&symbol.path)) {
                None if files.contains(&symbol.path.as_str()) => {
                    divided[at].files.push(symbol.path.clone());
                }
                Some(holder) if holder != at => {
                    let place = holder as u32 + 1;
                    if !divided[at].needs.contains(&place) {
                        divided[at].needs.push(place);
                    }
                }
                _ => {}
            }
        }
        if Self::circular(&divided) {
            return Err(vec![Problem::new(
                "the parts wait for each other in a circle: each symbol comes after the part \
                 that holds its file",
            )]);
        }
        for part in &mut divided {
            part.title = part.title.trim().to_string();
            part.needs.sort_unstable();
            part.needs.dedup();
            for place in &mut part.needs {
                *place += held;
            }
        }
        Ok(divided)
    }

    fn circular(parts: &[SplitPart]) -> bool {
        let mut open: BTreeSet<u32> = (1..=parts.len() as u32).collect();
        loop {
            let free: Vec<u32> = (open.iter().copied())
                .filter(|at| {
                    (parts[*at as usize - 1].needs.iter()).all(|need| !open.contains(need))
                })
                .collect();
            if free.is_empty() {
                return !open.is_empty();
            }
            for at in free {
                open.remove(&at);
            }
        }
    }
}

impl Plan {
    /// The content that was approved, whatever was divided since: what a next version is
    /// copied from, and where an output another task uses is found.
    pub fn approved_content(&self) -> PlanContent {
        match &self.approved {
            None => self.content(),
            Some(approved) => PlanContent {
                tasks: (approved.tasks.iter())
                    .map(|task| (task.content.number, task.content.clone()))
                    .collect(),
                links: approved.links.clone(),
                ..self.content()
            },
        }
    }

    /// The numbers of the parts of task `number`; empty when it was never divided.
    pub fn parts(&self, number: u32) -> &[u32] {
        (self.splits.iter().find(|split| split.task == number))
            .map(|split| split.parts.as_slice())
            .unwrap_or_default()
    }

    /// What task `number` still holds once its parts are done; none for an undivided task.
    pub fn closing(&self, number: u32) -> Option<Closing> {
        self.splits.iter().find(|split| split.task == number)?;
        let task = &self
            .tasks
            .iter()
            .find(|t| t.content.number == number)?
            .content;
        let checks = (task.contract.as_ref().map(|c| c.checks.clone())).unwrap_or_default();
        let builds = task.contract.iter().any(|contract| {
            !contract.symbols.is_empty()
                || (contract.files.iter()).any(|file| file.action != FileAction::Read)
        });
        let proven = |item: u32| checks.iter().any(|check| check.proves.contains(&item));
        Some(
            if builds || task.acceptance.iter().any(|item| !proven(item.number)) {
                Closing::Work
            } else if checks.is_empty() {
                Closing::Nothing
            } else {
                Closing::Checks(checks)
            },
        )
    }
}
