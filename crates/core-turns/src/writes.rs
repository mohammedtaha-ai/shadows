//! One job: which files a turn's own tool calls wrote, the project's and others apart.
//!
//! A completed edit that names a file is the only proof that the agent wrote
//! it. A command names none, so once the agent ran one, a file that changed may
//! be its work or anybody's: `more` says so, and nobody is told that it is.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use codebase::Codebase;
use core_grants::{GrantKind, Grants};
use shadows_agent::events::{CallKind, ToolFacts};

#[derive(Default)]
pub(crate) struct Writes {
    /// The project's folder, which a call's relative path starts from.
    root: Option<PathBuf>,
    /// The calls that write what they name and have not ended, with the files
    /// named so far.
    open: HashMap<String, Wrote>,
    /// The calls that ended: a later report of one, its lines or its patch, says
    /// nothing new.
    ended: HashSet<String>,
    /// The project's files written, and not yet taken.
    wrote: Vec<String>,
    unnamed: bool,
}

/// The files one call wrote.
#[derive(Default)]
pub(crate) struct Wrote {
    /// The project's, relative to its folder.
    pub(crate) files: Vec<String>,
    /// Those outside that folder, as whole paths.
    pub(crate) outside: Vec<String>,
}

impl Writes {
    pub(crate) fn new(root: Option<PathBuf>) -> Self {
        Self {
            root,
            ..Self::default()
        }
    }

    /// One update of the call `id`. Answers the files it wrote when this is the
    /// update that completes it.
    pub(crate) fn update(
        &mut self,
        id: &str,
        status: Option<&str>,
        tool: Option<&str>,
        facts: &ToolFacts,
    ) -> Wrote {
        if self.ended.contains(id) {
            return Wrote::default();
        }
        match facts.kind {
            Some(CallKind::Edit | CallKind::Delete | CallKind::Move) => {
                self.open.entry(id.to_owned()).or_default();
            }
            Some(CallKind::Execute) => self.unnamed = true,
            Some(CallKind::Other) if !writes_nothing(tool) => self.unnamed = true,
            _ => {}
        }
        let Some(wrote) = self.open.get_mut(id) else {
            return Wrote::default();
        };
        if let Some(root) = &self.root {
            for named in named(facts) {
                let (list, path) = match Codebase::named_inside(root, named) {
                    Some(path) => (&mut wrote.files, Some(path)),
                    None => (&mut wrote.outside, Codebase::named_outside(root, named)),
                };
                if let Some(path) = path.filter(|path| !list.contains(path)) {
                    list.push(path);
                }
            }
        }
        if !matches!(status, Some("completed" | "failed")) {
            return Wrote::default();
        }
        let wrote = self.open.remove(id).unwrap_or_default();
        self.ended.insert(id.to_owned());
        if status == Some("failed") {
            return Wrote::default();
        }
        self.wrote.extend(wrote.files.iter().cloned());
        wrote
    }

    /// The files written since the last call.
    pub(crate) fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wrote)
    }

    /// Whether the agent may have written files that `take` does not answer: it
    /// ran a command, or an edit of its never came to an end.
    pub(crate) fn more(&self) -> bool {
        self.unnamed || !self.open.is_empty()
    }
}

/// The paths a call's facts name.
fn named(facts: &ToolFacts) -> impl Iterator<Item = &str> {
    let input = ["file_path", "notebook_path", "path"]
        .into_iter()
        .filter_map(|key| facts.input.as_ref()?.get(key)?.as_str());
    let locations = facts.locations.iter().flatten().map(|at| at.path.as_str());
    let diffs = facts.diffs.iter().flatten().map(|diff| diff.path.as_str());
    locations.chain(diffs).chain(input)
}

/// Whether a tool of no known kind writes no file: the question to the person,
/// and Shadows' own but for the one that runs the project's commands. Another
/// server's tool may do anything.
fn writes_nothing(tool: Option<&str>) -> bool {
    let Some(tool) = tool else {
        return false;
    };
    // Codex names a tool without its server.
    let ours = tool.strip_prefix("mcp__shadows__").or_else(|| {
        let kinds = [GrantKind::Thread, GrantKind::Designer];
        let known = kinds.map(Grants::tools_for).concat();
        known.contains(&tool).then_some(tool)
    });
    tool == "AskUserQuestion" || ours.is_some_and(|tool| tool != "environment_run")
}
