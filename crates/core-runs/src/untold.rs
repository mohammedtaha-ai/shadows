//! One job: the functions a commit changed that no text describes, for the Planner to read before
//! it marks the task done. What they do stays unknown to the next task that touches them.
//!
//! Told from the commits alone, so it is the same whenever it is asked. It never refuses anything.
use std::collections::{BTreeMap, HashSet};

use codebase::{Codebase, Definition};
use core_plans::TaskContract;

use crate::git::Git;
use crate::model::{Attempt, AttemptOrigin};
use crate::scope::Scope;
use crate::{FileChange, Runs, RunsError};

/// The most functions of each kind that are named; the rest are counted.
const NAMED: usize = 20;

/// Functions as `name (path:line)`, by path then line.
#[derive(Debug, Default, PartialEq, Eq)]
struct Untold {
    /// Other files may use them, and the contract does not name them.
    shared: Vec<String>,
    /// Of their own file only, with no comment above them.
    helpers: Vec<String>,
}

impl Runs {
    /// The notice's lines on what `attempt`'s commit left undescribed; empty when nothing is, or
    /// when its commits cannot be read.
    pub(crate) async fn untold(
        &self,
        attempt: &Attempt,
        contract: Option<&TaskContract>,
    ) -> String {
        match self.find_untold(attempt, contract).await {
            Ok(untold) => untold.lines(),
            Err(error) => {
                tracing::warn!(attempt = %attempt.id, %error, "runs.untold_unread");
                String::new()
            }
        }
    }

    async fn find_untold(
        &self,
        attempt: &Attempt,
        contract: Option<&TaskContract>,
    ) -> Result<Untold, RunsError> {
        let mut untold = Untold::default();
        let Some(commit) = attempt.commit.as_deref() else {
            return Ok(untold);
        };
        let git = Git::at(&self.attempt_folder(attempt).await?);
        let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
        // The Planner heard nothing of an attempt Shadows returned for its checks: what that one
        // changed is told with the one that followed it.
        let all = (self.inner.store)
            .attempts(&attempt.workflow_id, attempt.version, attempt.task)
            .await?;
        let mut reported = vec![commit];
        let mut first = attempt;
        while first.origin == AttemptOrigin::Checks
            && let Some(previous) = all.iter().find(|a| a.number + 1 == first.number)
            && let Some(sha) = previous.commit.as_deref()
        {
            reported.push(sha);
            first = previous;
        }
        // An executor may commit more than once and report the last. Another one may commit
        // meanwhile, so a commit nobody reported here counts only when all of it is in this
        // task's writes: no two running tasks share those.
        let commits = match self.inner.store.start_head(&first.id).await? {
            Some(start) => (git.own_line(&start, commit).await).map_err(RunsError::Unavailable)?,
            None => reported.iter().rev().map(|sha| sha.to_string()).collect(),
        };
        let writes = self.inner.store.writes(&attempt.id).await?;
        let writes = Scope::new(&writes).map_err(RunsError::BadScope)?;
        let mut files = BTreeMap::<String, (Vec<Definition>, Vec<Definition>)>::new();
        for sha in &commits {
            let changes = git.changes(sha).await.map_err(RunsError::Unavailable)?;
            let inside = |change: &crate::git::Change| writes.admits_under(&prefix, &change.path);
            if !reported.contains(&sha.as_str()) && !changes.iter().all(inside) {
                continue;
            }
            for change in changes {
                let full = &change.path;
                let Some(path) = full.strip_prefix(prefix.as_str()) else {
                    continue;
                };
                if !Codebase::reads_symbols(path) {
                    continue;
                }
                if change.action == FileChange::Deleted {
                    files.remove(path);
                    continue;
                }
                let Some(text) = Self::text_at(&git, sha, full).await? else {
                    continue;
                };
                let before = if change.action == FileChange::Modified {
                    Self::text_at(&git, &format!("{sha}^1"), full).await?
                } else {
                    None
                };
                let before =
                    before.map_or(Vec::new(), |text| Codebase::definitions_of(path, &text));
                // Keep a previous round's changes only while they survive in the new file.
                let (ignored, latest) = files.entry(path.to_owned()).or_default();
                let unchanged: HashSet<_> = ignored.iter().map(identity).collect();
                let owned: HashSet<_> = latest
                    .iter()
                    .map(identity)
                    .filter(|id| !unchanged.contains(id))
                    .collect();
                *ignored = before
                    .into_iter()
                    .filter(|d| !owned.contains(&identity(d)))
                    .collect();
                *latest = Codebase::definitions_of(path, &text);
            }
        }
        for (path, (before, now)) in files {
            untold.add(&path, &before, &now, contract);
        }
        Ok(untold)
    }

    async fn text_at(git: &Git, commit: &str, path: &str) -> Result<Option<String>, RunsError> {
        let bytes = (git.blob(commit, path).await).map_err(RunsError::Unavailable)?;
        Ok(bytes.and_then(|bytes| String::from_utf8(bytes).ok()))
    }
}

fn identity(d: &Definition) -> (&str, Option<&str>, &str) {
    (&d.symbol.name, d.symbol.parent.as_deref(), &d.fingerprint)
}

impl Untold {
    /// The functions of `now` that `before` did not have as they are, and that nothing describes.
    fn add(
        &mut self,
        path: &str,
        before: &[Definition],
        now: &[Definition],
        contract: Option<&TaskContract>,
    ) {
        let known: HashSet<_> = before.iter().map(identity).collect();
        let function = |d: &&Definition| matches!(d.symbol.kind.as_str(), "function" | "method");
        // One written inside another function is part of what that one does.
        let within = |d: &Definition| {
            now.iter().filter(function).any(|outer| {
                outer.symbol.line < d.symbol.line && d.symbol.end_line <= outer.symbol.end_line
            })
        };
        for found in now.iter().filter(function) {
            let symbol = &found.symbol;
            let parent = symbol.parent.as_deref();
            let same = known.contains(&identity(found));
            if same || symbol.test || within(found) {
                continue;
            }
            let class = parent.map(|parent| parent.rsplit('.').next().unwrap_or(parent));
            let promised = contract.is_some_and(|contract| {
                contract.symbols.iter().any(|promised| {
                    promised.path == path
                        && match promised.name.rsplit_once('.') {
                            Some((of, name)) => name == symbol.name && class == Some(of),
                            None => promised.name == symbol.name,
                        }
                })
            });
            let name = match class {
                Some(class) => format!("{class}.{}", symbol.name),
                None => symbol.name.clone(),
            };
            let line = format!("{name} ({path}:{})", symbol.line);
            match symbol.public {
                _ if promised => {}
                true => self.shared.push(line),
                false if symbol.doc.is_none() => self.helpers.push(line),
                false => {}
            }
        }
    }

    fn lines(&self) -> String {
        let named = |all: &[String]| {
            let more = all.len().saturating_sub(NAMED);
            let named = all.iter().take(NAMED).cloned().collect::<Vec<_>>();
            match more {
                0 => named.join(", "),
                more => format!("{}, and {more} more", named.join(", ")),
            }
        };
        let mut lines = String::new();
        if !self.shared.is_empty() {
            lines.push_str(&format!(
                "Changed, and the contract says nothing of them: {}.\n",
                named(&self.shared)
            ));
        }
        if !self.helpers.is_empty() {
            lines.push_str(&format!(
                "Changed, with no comment that says what they do: {}.\n",
                named(&self.helpers)
            ));
        }
        if !lines.is_empty() {
            lines.push_str(
                "The next task that touches them will not know what they do. Describe those that \
                 matter in the contract of the next task that uses them; if you send this one back \
                 anyway, ask for the missing comments too.\n",
            );
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::Untold;
    use codebase::Codebase;
    use core_plans::TaskContract;

    #[test]
    fn only_a_changed_function_without_a_text_is_named() {
        let before = "def _kept(a):\n    return a\n\n\ndef told(a):\n    return a\n";
        let now = "def _kept(a):\n    return a\n\n\ndef told(a):\n    return a + 1\n\n\n\
                   def shared(a):\n    def inner(b):\n        return b\n    return inner(a)\n\n\n\
                   def _bare(a):\n    return a\n\n\n\
                   def _said(a):\n    \"\"\"Answers a.\"\"\"\n    return a\n";
        let contract: TaskContract = serde_json::from_value(serde_json::json!({
            "files": [{"path": "a.py", "action": "modify", "purpose": "p"}],
            "symbols": [{"id": "s1", "path": "a.py", "kind": "function", "name": "told",
                "returns": {"name": "", "type_name": "int", "meaning": "m"}, "behavior": ["b"]}],
        }))
        .unwrap();
        let mut untold = Untold::default();
        let read = |text| Codebase::definitions_of("a.py", text);
        untold.add("a.py", &read(before), &read(now), Some(&contract));
        assert_eq!(untold.shared, ["shared (a.py:9)"]);
        assert_eq!(untold.helpers, ["_bare (a.py:15)"]);
        assert!(untold.lines().contains("shared (a.py:9)"));
        assert_eq!(Untold::default().lines(), "");
    }
}
