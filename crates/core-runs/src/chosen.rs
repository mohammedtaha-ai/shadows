//! One job: which checks run after a task. Its own always do. One of an earlier task whose output
//! it uses runs again only when something that check is about changed since it last passed;
//! everything runs together when the plan's last task is done, and before a merge.
//!
//! The choice is made once and kept with the attempt: a done mark and a restart read it.
use core_plans::{TaskCheck, TaskContext, TaskLabel, WritePaths};

use crate::git::Git;
use crate::model::{Attempt, CheckChoice, SkippedCheck};
use crate::place::Site;
use crate::{Runs, RunsError};

impl Runs {
    /// Keeps the attempt's choice, unless it has one. Whatever cannot be read leaves its check in.
    pub(crate) async fn choose_checks(
        &self,
        attempt: &Attempt,
        site: &Site,
    ) -> Result<(), RunsError> {
        let store = &self.inner.store;
        let Some(commit) = attempt.commit.as_deref() else {
            return Ok(());
        };
        if store.check_choice(&attempt.id).await?.is_some() {
            return Ok(());
        }
        let git = Git::at(&site.folder);
        let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
        let mut choice = CheckChoice::default();
        for (task, _, check) in store.check_specs(&attempt.id).await? {
            if task == attempt.task {
                continue;
            }
            let Some(passed_at) = self.last_pass(&git, attempt, task, &check, commit).await? else {
                continue;
            };
            let Ok(changes) = git.changes_since(Some(&passed_at), commit).await else {
                continue;
            };
            let Some(owner) =
                (store.committed_context(&attempt.workflow_id, attempt.version, task)).await?
            else {
                continue;
            };
            let about = (changes.iter())
                .filter_map(|(path, _)| path.strip_prefix(prefix.as_str()))
                .any(|path| is_about(&check, &owner, path));
            if !about {
                choice.skipped.push(SkippedCheck {
                    task,
                    id: check.id,
                    passed_at,
                });
            }
        }
        if !choice.skipped.is_empty() {
            let start = store.start_head(&attempt.id).await?;
            let changes = git.changes_since(start.as_deref(), commit).await;
            choice.reaches_all = (changes.unwrap_or_default().into_iter())
                .filter_map(|(path, _)| path.strip_prefix(prefix.as_str()).map(str::to_string))
                .filter(|path| reaches_all(path))
                .collect();
        }
        store.keep_check_choice(&attempt.id, &choice).await
    }

    /// The newest commit before `commit`, on its own line, where the same command passed.
    async fn last_pass(
        &self,
        git: &Git,
        attempt: &Attempt,
        task: u32,
        check: &TaskCheck,
        commit: &str,
    ) -> Result<Option<String>, RunsError> {
        for head in (self.inner.store.passes(attempt, task, check)).await? {
            if git.reaches(commit, &head).await {
                return Ok(Some(head));
            }
        }
        Ok(None)
    }

    /// The notice's lines on the checks left out; empty when none was.
    pub(crate) async fn skipped_lines(&self, attempt: &Attempt) -> Result<String, RunsError> {
        let choice = self.inner.store.check_choice(&attempt.id).await?;
        let Some(choice) = choice.filter(|choice| !choice.skipped.is_empty()) else {
            return Ok(String::new());
        };
        let skipped: Vec<_> = (choice.skipped.iter())
            .map(|check| format!("{} {}", TaskLabel(check.task), check.id))
            .collect();
        let mut lines = format!(
            "Not run again, since nothing they are about changed after they passed: {}. All of \
             them run when the plan's last task is done.\n",
            skipped.join(", ")
        );
        if !choice.reaches_all.is_empty() {
            lines.push_str(&format!(
                "But this commit changed what can break any of them: {}. Ask for a project \
                 recheck if that worries you now.\n",
                choice.reaches_all.join(", ")
            ));
        }
        Ok(lines)
    }
}

/// Whether a change of `path` may turn `check`, one of the task `owner` describes, from passing to
/// failing: the files the check names, else its task's; and what its own command names. A document
/// counts only when it is named.
fn is_about(check: &TaskCheck, owner: &TaskContext, path: &str) -> bool {
    let holds = |patterns: &[String]| match WritePaths::new(patterns) {
        Ok(patterns) => patterns.admits(path),
        Err(_) => true,
    };
    let folder = check
        .folder
        .as_deref()
        .unwrap_or_default()
        .trim_matches('/');
    let named = check.run.iter().any(|argument| {
        let argument = argument.replace('\\', "/");
        if argument.is_empty() {
            return false;
        }
        // Resolve from the check's working directory, including the program itself.
        // A Go package pattern such as ./... covers the directory, not an empty path.
        let argument = argument.strip_suffix("/...").unwrap_or(&argument);
        let mut parts = Vec::new();
        for part in folder.split('/').chain(argument.split('/')) {
            match part {
                "" | "." => {}
                ".." => {
                    if parts.pop().is_none() {
                        return true;
                    }
                }
                _ => parts.push(part),
            }
        }
        let full = parts.join("/");
        path == full
            || (!is_document(path)
                && (full.is_empty()
                    || path
                        .strip_prefix(&full)
                        .is_some_and(|rest| rest.starts_with('/'))))
    });
    if named {
        return true;
    }
    if !check.files.is_empty() {
        return holds(&check.files);
    }
    let contract = owner
        .task
        .contract
        .iter()
        .flat_map(|contract| &contract.files);
    !is_document(path)
        && (holds(&owner.task.writes) || contract.into_iter().any(|file| file.path == path))
}

fn is_document(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let ending = path.rsplit_once('.').map(|(_, ending)| ending);
    path.starts_with("docs/") || matches!(ending, Some("md" | "mdx" | "rst" | "adoc"))
}

/// What is installed, how all is built, the database's shape, and what every test starts from.
fn reaches_all(path: &str) -> bool {
    crate::risk::decides_all(path)
        || (path.to_ascii_lowercase().rsplit('/').next()).is_some_and(|name| {
            name == "conftest.py"
                || [
                    "jest.setup.",
                    "jest.config.",
                    "vitest.setup.",
                    "vitest.config.",
                    "testmain.",
                ]
                .iter()
                .any(|start| name.starts_with(start))
        })
}

#[cfg(test)]
mod tests {
    use super::{is_about, reaches_all};
    use core_plans::{TaskCheck, TaskContext};
    use serde_json::json;

    fn check(run: &[&str], folder: Option<&str>, files: &[&str]) -> TaskCheck {
        serde_json::from_value(json!({"id": "c1", "run": run, "folder": folder, "files": files}))
            .unwrap()
    }

    #[test]
    fn a_check_is_about_its_files_its_tasks_files_and_what_its_command_names() {
        let owner: TaskContext = serde_json::from_value(json!({
            "plan": {"plan_id": "p", "workflow_id": "w", "version": 1, "title": "P"},
            "task": {"number": 1, "title": "T", "goal": "g", "reads": [],
                "writes": ["api/users/**"], "acceptance": []},
            "parts": [], "unowned_paths": [], "standards": {"base": 1, "additions": null},
            "map_revision": 1,
        }))
        .unwrap();
        let about = |check: &TaskCheck, path: &str| is_about(check, &owner, path);
        let plain = check(&["go", "test", "./internal/api/..."], None, &[]);
        assert!(about(&plain, "api/users/get.go"));
        assert!(about(&plain, "internal/api/users_test.go"));
        assert!(!about(&plain, "internal/apis/other.go"));
        assert!(!about(&plain, "api/users/README.md"));
        assert!(!about(&plain, "web/app.ts"));
        let recursive = check(&["go", "test", "./..."], Some("backend"), &["other/**"]);
        assert!(about(&recursive, "backend/new/pkg_test.go"));
        assert!(!about(&recursive, "backend/README.md"));
        assert!(!about(&recursive, "backend2/pkg.go"));
        assert!(about(
            &check(&["go", "vet", "./..."], None, &[]),
            "new/pkg.go"
        ));
        let script = check(&["./ci/check.sh", "../config/test.yml"], Some("web"), &[]);
        assert!(about(&script, "web/ci/check.sh"));
        assert!(about(&script, "config/test.yml"));
        let inside = check(&["pytest", "tests/test_users.py"], Some("backend"), &[]);
        assert!(about(&inside, "backend/tests/test_users.py"));
        let named = check(&["npm", "test"], None, &["web/**", "docs/api.md"]);
        assert!(about(&named, "web/app.ts"));
        assert!(about(&named, "docs/api.md"));
        assert!(!about(&named, "api/users/get.go"));
    }

    #[test]
    fn what_can_break_any_check_is_told() {
        for path in [
            "go.sum",
            "web/package.json",
            "db/migrations/0007_users.sql",
            "tests/conftest.py",
        ] {
            assert!(reaches_all(path), "{path}");
        }
        assert!(!reaches_all("api/users/get.go"));
    }
}
