//! One job: proposing how a task divides, by rule and with no model asked.
//!
//! Its phases first. Else its files, each with its tests and the symbols, acceptance items
//! and checks that name it. Else its symbols in one file, else its acceptance items. A piece
//! that belongs to several parts stays with the closing step.
use std::collections::{BTreeMap, BTreeSet};

use crate::model::TaskContent;
use crate::split::SplitPart;
use crate::task_contract::{FileAction, TaskCheck, TaskContract};

/// What the parts of a proposal follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SplitBy {
    Phases,
    Files,
    Symbols,
    Acceptance,
}

/// A task divided by rule, for a person to adjust before it is saved.
#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct SplitProposal {
    pub by: SplitBy,
    pub parts: Vec<SplitPart>,
    /// What stays with the task's closing step.
    pub left: SplitPart,
    /// The most parts this rule can make of the task.
    pub most: u32,
}

impl SplitProposal {
    /// Parts proposed when no count is asked.
    const USUAL: usize = 6;

    /// `task`, what is still undivided of it, in `count` parts or fewer; none when it holds
    /// nothing to divide.
    pub(crate) fn of(task: &TaskContent, count: Option<u32>) -> Option<Self> {
        let empty = TaskContract::default();
        let contract = task.contract.as_ref().unwrap_or(&empty);
        let files = Self::file_groups(contract);
        let (by, mut parts) = if task.phases.len() > 1 {
            (SplitBy::Phases, Self::by_phases(task, contract, files))
        } else if files.len() > 1 {
            let parts = Self::attach(task, contract, files);
            (SplitBy::Files, Self::with_purpose(parts))
        } else if contract.symbols.len() > 1 {
            let symbols = (contract.symbols.iter())
                .map(|symbol| SplitPart {
                    symbols: vec![symbol.id.clone()],
                    ..SplitPart::default()
                })
                .collect();
            let mut parts = Self::attach(task, contract, symbols);
            parts[0].files = Self::worked(contract).map(str::to_string).collect();
            (SplitBy::Symbols, parts)
        } else if task.acceptance.len() > 1 {
            let mut parts: Vec<SplitPart> = (task.acceptance.iter())
                .map(|item| SplitPart {
                    title: Self::short(&item.text),
                    acceptance: vec![item.number],
                    ..SplitPart::default()
                })
                .collect();
            Self::attach_checks(contract, &mut parts);
            parts[0].files = Self::worked(contract).map(str::to_string).collect();
            parts[0].symbols = contract.symbols.iter().map(|s| s.id.clone()).collect();
            // One file or none named: the parts may write the same place, so one follows another.
            Self::chain(&mut parts);
            (SplitBy::Acceptance, parts)
        } else {
            return None;
        };
        if parts.is_empty() {
            return None;
        }
        let most = parts.len();
        let count = count.map_or(Self::USUAL, |n| n as usize).clamp(1, most);
        while parts.len() > count {
            Self::join_smallest(&mut parts);
        }
        for part in &mut parts {
            if part.title.is_empty() {
                part.title = Self::title(task, contract, part);
            }
        }
        Some(Self {
            by,
            left: Self::left(task, contract, &parts),
            parts,
            most: most as u32,
        })
    }

    /// The paths the task creates, modifies or deletes.
    fn worked(contract: &TaskContract) -> impl Iterator<Item = &str> {
        (contract.files.iter())
            .filter(|file| file.action != FileAction::Read)
            .map(|file| file.path.as_str())
    }

    /// A file and its tests share a name up to the test marker and a folder up to the tests'.
    fn family(path: &str) -> (String, String) {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let folder = folder
            .split('/')
            .filter(|part| !matches!(*part, "test" | "tests" | "__tests__" | "spec"))
            .collect::<Vec<_>>()
            .join("/");
        let stem = name.split('.').next().unwrap_or(name);
        let stem = stem.strip_prefix("test_").unwrap_or(stem);
        let stem = ["_test", "-test", "Test", "_spec"]
            .iter()
            .find_map(|marker| stem.strip_suffix(marker))
            .filter(|rest| !rest.is_empty())
            .unwrap_or(stem);
        (folder, stem.to_string())
    }

    fn file_groups(contract: &TaskContract) -> Vec<SplitPart> {
        let mut order = Vec::new();
        let mut groups: BTreeMap<(String, String), SplitPart> = BTreeMap::new();
        for path in Self::worked(contract) {
            let family = Self::family(path);
            if !groups.contains_key(&family) {
                order.push(family.clone());
            }
            let group = groups.entry(family).or_default();
            group.files.push(path.to_string());
            (group.symbols).extend(
                (contract.symbols.iter())
                    .filter(|symbol| symbol.path == path)
                    .map(|symbol| symbol.id.clone()),
            );
        }
        (order.iter())
            .filter_map(|family| groups.remove(family))
            .collect()
    }

    /// Whether `text` names `word` whole: `slug` in "slug() trims", never in "sluggish".
    fn names(text: &str, word: &str) -> bool {
        let part = |c: char| c.is_alphanumeric() || c == '_';
        !word.is_empty()
            && text.match_indices(word).any(|(at, _)| {
                !text[..at].chars().next_back().is_some_and(part)
                    && !text[at + word.len()..].chars().next().is_some_and(part)
            })
    }

    /// Whether `text` names a symbol or a file of `part`.
    fn mentions(contract: &TaskContract, part: &SplitPart, text: &str) -> bool {
        (contract.symbols.iter())
            .filter(|symbol| part.symbols.contains(&symbol.id))
            .any(|symbol| {
                let bare = symbol.name.rsplit('.').next().unwrap_or(&symbol.name);
                Self::names(text, bare)
            })
            || (part.files.iter()).any(|path| {
                let name = path.rsplit('/').next().unwrap_or(path);
                text.contains(path.as_str()) || Self::names(text, name)
            })
    }

    /// Whether `check` runs a file of `part`, or a folder only its files are in.
    fn runs(contract: &TaskContract, part: &SplitPart, check: &TaskCheck) -> bool {
        check.run.iter().skip(1).any(|arg| {
            if (part.files.iter()).any(|path| arg.contains(path.as_str())) {
                return true;
            }
            let folder = arg.trim_start_matches("./").trim_end_matches("...");
            let folder = folder.trim_end_matches('/');
            let under = |path: &str| {
                path.strip_prefix(folder)
                    .is_some_and(|rest| rest.starts_with('/'))
            };
            !folder.is_empty()
                && part.files.iter().any(|path| under(path))
                && Self::worked(contract)
                    .filter(|path| under(path))
                    .all(|path| part.files.iter().any(|own| own == path))
        })
    }

    /// The only place `found` holds.
    fn one(found: impl Iterator<Item = usize>) -> Option<usize> {
        let found: BTreeSet<usize> = found.collect();
        (found.len() == 1).then(|| found.into_iter().next()).flatten()
    }

    /// Gives each acceptance item, then each check, to the one part it belongs to.
    fn attach(
        task: &TaskContent,
        contract: &TaskContract,
        mut parts: Vec<SplitPart>,
    ) -> Vec<SplitPart> {
        for item in &task.acceptance {
            let proving = |part: &SplitPart| {
                (contract.checks.iter())
                    .any(|c| c.proves.contains(&item.number) && Self::runs(contract, part, c))
            };
            let made = |part: &SplitPart| {
                (contract.produces.iter()).any(|output| {
                    output.acceptance.contains(&item.number)
                        && (output.symbol_id.as_ref()).is_some_and(|id| part.symbols.contains(id))
                })
            };
            let holds = |of: &dyn Fn(&SplitPart) -> bool| {
                (parts.iter().enumerate())
                    .filter(|(_, part)| of(part))
                    .map(|(at, _)| at)
                    .collect::<Vec<_>>()
            };
            // What it says and what proves it must agree; an output it proves settles a tie.
            let named = holds(&|part| {
                Self::mentions(contract, part, &item.text) || proving(part)
            });
            let home = Self::one(named.iter().copied())
                .or_else(|| Self::one(holds(&made).into_iter()).filter(|_| named.is_empty()));
            if let Some(at) = home {
                parts[at].acceptance.push(item.number);
            }
        }
        Self::attach_checks(contract, &mut parts);
        parts
    }

    /// A check goes to the part that holds every item it proves, and what it runs.
    fn attach_checks(contract: &TaskContract, parts: &mut [SplitPart]) {
        for check in &contract.checks {
            let holder = |k: &u32| parts.iter().position(|part| part.acceptance.contains(k));
            let proves: Vec<Option<usize>> = check.proves.iter().map(holder).collect();
            if proves.contains(&None) {
                continue;
            }
            let runs = (parts.iter().enumerate())
                .filter(|(_, part)| Self::runs(contract, part, check))
                .map(|(at, _)| at);
            if let Some(at) = Self::one(proves.into_iter().flatten().chain(runs)) {
                parts[at].checks.push(check.id.clone());
            }
        }
    }

    /// Files nothing speaks for stay with the closing step while others have a purpose: an
    /// index of the parts is made after them.
    fn with_purpose(parts: Vec<SplitPart>) -> Vec<SplitPart> {
        let bare = |part: &SplitPart| part.acceptance.is_empty() && part.checks.is_empty();
        if parts.iter().filter(|part| !bare(part)).count() < 2 {
            return parts;
        }
        parts
            .into_iter()
            .filter(|part| !bare(part) || !part.symbols.is_empty())
            .collect()
    }

    fn by_phases(
        task: &TaskContent,
        contract: &TaskContract,
        files: Vec<SplitPart>,
    ) -> Vec<SplitPart> {
        let mut seen = BTreeSet::new();
        let mut parts: Vec<SplitPart> = (task.phases.iter())
            .map(|phase| SplitPart {
                title: phase.title.clone(),
                goal: phase.goal.clone(),
                acceptance: (phase.acceptance.iter().copied())
                    .filter(|item| task.acceptance.iter().any(|a| a.number == *item))
                    .filter(|item| seen.insert(*item))
                    .collect(),
                ..SplitPart::default()
            })
            .collect();
        for group in Self::attach(task, contract, files) {
            let by_item = Self::one(
                (group.acceptance.iter())
                    .filter_map(|k| parts.iter().position(|part| part.acceptance.contains(k))),
            );
            let said = || {
                Self::one((task.phases.iter().enumerate()).filter_map(|(at, phase)| {
                    let text = format!("{} {}", phase.title, phase.goal);
                    Self::mentions(contract, &group, &text).then_some(at)
                }))
            };
            if let Some(at) = by_item.or_else(said) {
                parts[at].files.extend(group.files);
                parts[at].symbols.extend(group.symbols);
            }
        }
        // A phase with nothing of its own adds its words to the one before it.
        let bare = |p: &SplitPart| p.acceptance.is_empty() && p.files.is_empty();
        let mut kept: Vec<SplitPart> = Vec::new();
        for part in parts {
            match kept.last_mut() {
                Some(last) if bare(&part) => {
                    last.goal = format!("{} Then {}: {}", last.goal, part.title, part.goal);
                }
                _ => kept.push(part),
            }
        }
        kept.retain(|part| !bare(part));
        Self::attach_checks(contract, &mut kept);
        // Phases are an order of work.
        Self::chain(&mut kept);
        kept
    }

    fn chain(parts: &mut [SplitPart]) {
        for (at, part) in parts.iter_mut().enumerate().skip(1) {
            part.needs = vec![at as u32];
        }
    }

    /// Joins the two neighbours that together hold the least.
    fn join_smallest(parts: &mut Vec<SplitPart>) {
        let size = |p: &SplitPart| p.acceptance.len() + p.files.len() + p.symbols.len();
        let Some(at) = (0..parts.len().saturating_sub(1))
            .min_by_key(|at| size(&parts[*at]) + size(&parts[at + 1]))
        else {
            return;
        };
        let next = parts.remove(at + 1);
        let part = &mut parts[at];
        if !part.title.is_empty() && !next.title.is_empty() {
            part.title = Self::short(&format!("{}; {}", part.title, next.title));
        }
        if !next.goal.is_empty() {
            part.goal = format!("{} {}", part.goal, next.goal).trim().to_string();
        }
        part.acceptance.extend(next.acceptance);
        part.files.extend(next.files);
        part.symbols.extend(next.symbols);
        part.checks.extend(next.checks);
        part.needs.extend(next.needs);
        // Places after the joined one move up by one.
        let gone = at as u32 + 2;
        for (index, part) in parts.iter_mut().enumerate() {
            for place in &mut part.needs {
                if *place >= gone {
                    *place -= 1;
                }
            }
            part.needs.retain(|place| *place != index as u32 + 1);
            part.needs.sort_unstable();
            part.needs.dedup();
        }
    }

    /// The symbols a part builds, else its files, else its first acceptance item.
    fn title(task: &TaskContent, contract: &TaskContract, part: &SplitPart) -> String {
        let symbols: Vec<&str> = (contract.symbols.iter())
            .filter(|symbol| part.symbols.contains(&symbol.id))
            .map(|symbol| symbol.name.as_str())
            .collect();
        let files: Vec<&str> = (part.files.iter())
            .filter_map(|path| path.rsplit('/').next())
            .collect();
        let named = if symbols.is_empty() { files } else { symbols };
        let text = if named.is_empty() {
            (task.acceptance.iter())
                .find(|item| part.acceptance.contains(&item.number))
                .map(|item| item.text.clone())
                .unwrap_or_else(|| task.title.clone())
        } else {
            named.join(", ")
        };
        Self::short(&text)
    }

    fn short(text: &str) -> String {
        const MOST: usize = 70;
        let text = text.trim();
        if text.chars().count() <= MOST {
            return text.to_string();
        }
        let cut: String = text.chars().take(MOST - 3).collect();
        format!("{}...", cut.trim_end())
    }

    fn left(task: &TaskContent, contract: &TaskContract, parts: &[SplitPart]) -> SplitPart {
        let free = |held: &dyn Fn(&SplitPart) -> bool| !parts.iter().any(held);
        SplitPart {
            title: "Closing step".into(),
            acceptance: (task.acceptance.iter().map(|a| a.number))
                .filter(|k| free(&|p| p.acceptance.contains(k)))
                .collect(),
            files: Self::worked(contract)
                .filter(|path| free(&|p| p.files.iter().any(|own| own == path)))
                .map(str::to_string)
                .collect(),
            symbols: (contract.symbols.iter().map(|s| s.id.clone()))
                .filter(|id| free(&|p| p.symbols.contains(id)))
                .collect(),
            checks: (contract.checks.iter().map(|c| c.id.clone()))
                .filter(|id| free(&|p| p.checks.contains(id)))
                .collect(),
            ..SplitPart::default()
        }
    }
}
