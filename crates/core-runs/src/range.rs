//! One job: reading every commit between an attempt's start and the commit it reports.
//!
//! The reported commit alone does not say what an attempt did: a commit before it stays on the
//! branch as well. In the project's shared folder the person and other attempts commit in
//! between, so a commit outside the task's writes is named to whoever judges, never refused. In
//! a folder of the attempt's own, one whose outside paths still stand in the result is refused.
use crate::RunsError;
use crate::git::Git;
use crate::model::{AttemptRange, ChangedTest, FileChange, RangeCommit};
use crate::scope::Scope;
use crate::test_file::TestFile;
use core_workspaces::DirectGrant;
use std::collections::BTreeSet;

/// How many commits an attempt names, and how many outside paths each of them.
const NAMED: usize = 20;

/// One commit and the paths it changes, relative to the repository's top. A merge changes what
/// differs from every one of its parents.
struct Logged {
    commit: String,
    paths: Vec<String>,
}

/// The commits after `start` up to `result`, the reported one.
pub(crate) struct Range<'a> {
    /// The commit HEAD named at the start; none on a branch that had no commit.
    pub(crate) start: Option<&'a str>,
    pub(crate) result: &'a str,
    /// The project folder's place in its repository.
    pub(crate) prefix: &'a str,
    pub(crate) writes: &'a Scope,
    /// The person's permission it wrote in their folder under, which may be less than `writes`.
    pub(crate) permission: Option<&'a DirectGrant>,
    /// The commits other work already answers for.
    pub(crate) reported: &'a [String],
    /// The outside paths the result may not hold, in a folder nobody else commits in: the
    /// commit that brought one is named and refused.
    pub(crate) refused: &'a [String],
}

impl Range<'_> {
    pub(crate) async fn read(&self, git: &Git) -> Result<AttemptRange, RunsError> {
        let start = match self.start {
            Some(start) => git.commit(start).await,
            None => None,
        };
        // A start the repository no longer holds leaves nothing to count from.
        let whole = start.is_some() || self.start.is_none();
        let mut range = AttemptRange {
            start: start.clone(),
            whole,
            commits: Vec::new(),
            more_commits: 0,
            changed_tests: Vec::new(),
        };
        let mut worked_on = BTreeSet::new();
        for logged in self.log(git, start.as_deref(), whole).await? {
            let (inside, mut outside): (Vec<_>, Vec<_>) = logged
                .paths
                .into_iter()
                .partition(|path| self.writes.admits_under(self.prefix, path));
            if logged.commit == self.result {
                worked_on.extend(inside);
                continue;
            }
            let refused: Vec<String> = (outside.iter())
                .filter(|path| self.refused.contains(path))
                .cloned()
                .collect();
            if !refused.is_empty() {
                return Err(RunsError::CommitOutsideWrites {
                    commit: logged.commit,
                    paths: refused,
                });
            }
            if self.reported.contains(&logged.commit) || inside.len() + outside.len() == 0 {
                continue;
            }
            let beyond = inside.iter().filter(|path| !self.permitted(path));
            outside.extend(beyond.cloned());
            worked_on.extend(inside);
            if range.commits.len() == NAMED {
                range.more_commits += 1;
                continue;
            }
            range.commits.push(RangeCommit {
                commit: logged.commit,
                more_outside: u32::try_from(outside.len().saturating_sub(NAMED))
                    .unwrap_or(u32::MAX),
                outside: outside.into_iter().take(NAMED).collect(),
            });
        }
        // The project's own layout decides, not a folder the project lies in.
        worked_on.retain(|path| TestFile::is(self.in_project(path)));
        if !worked_on.is_empty() {
            let before = match start {
                None if !whole => git.commit(&format!("{}^1", self.result)).await,
                start => start,
            };
            range.changed_tests = self.changed_tests(git, before, &worked_on).await?;
        }
        Ok(range)
    }

    /// The commits after `start`, or the result alone when the range is not `whole`, oldest
    /// first.
    async fn log(
        &self,
        git: &Git,
        start: Option<&str>,
        whole: bool,
    ) -> Result<Vec<Logged>, RunsError> {
        let after = start.map(|start| format!("^{start}"));
        let mut args = vec![
            // The person's configuration must not hide a first commit or add lines.
            "-c",
            "log.showRoot=true",
            "log",
            "--topo-order",
            "--reverse",
            "--no-show-signature",
            "--no-color",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "-c",
            "-z",
            "--name-status",
            "--format=%x01%H",
        ];
        if !whole {
            args.push("--max-count=1");
        }
        args.push(self.result);
        args.extend(after.as_deref());
        args.push("--");
        let out = git.run(&args).await.map_err(RunsError::Unavailable)?;
        let text = String::from_utf8_lossy(&out);
        let mut commits: Vec<Logged> = Vec::new();
        let mut fields = text.split('\0').map(|field| field.trim_start_matches('\n'));
        while let Some(field) = fields.next() {
            if let Some(commit) = field.strip_prefix('\u{1}') {
                commits.push(Logged {
                    commit: commit.to_string(),
                    paths: Vec::new(),
                });
            } else if !field.is_empty()
                && let (Some(path), Some(last)) = (fields.next(), commits.last_mut())
            {
                last.paths.push(path.to_string());
            }
        }
        Ok(commits)
    }

    /// Those of `paths` that `before` held and the result holds otherwise or no more.
    async fn changed_tests(
        &self,
        git: &Git,
        before: Option<String>,
        paths: &BTreeSet<String>,
    ) -> Result<Vec<ChangedTest>, RunsError> {
        let Some(before) = before else {
            return Ok(Vec::new());
        };
        let args = [
            "diff-tree",
            "-r",
            "-z",
            "--no-renames",
            "--name-status",
            before.as_str(),
            self.result,
        ];
        let out = git.run(&args).await.map_err(RunsError::Unavailable)?;
        let text = String::from_utf8_lossy(&out);
        let mut fields = text.split('\0');
        let mut changed = Vec::new();
        while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
            let change = match status {
                "A" => continue,
                "D" => FileChange::Deleted,
                _ => FileChange::Modified,
            };
            if paths.contains(path) {
                changed.push(ChangedTest {
                    path: self.in_project(path).to_string(),
                    change,
                });
            }
        }
        Ok(changed)
    }

    fn in_project<'p>(&self, path: &'p str) -> &'p str {
        path.strip_prefix(self.prefix).unwrap_or(path)
    }

    fn permitted(&self, path: &str) -> bool {
        (self.permission).is_none_or(|grant| grant.admits(self.in_project(path)))
    }
}

#[cfg(test)]
mod tests {
    use super::Range;
    use crate::git::Git;
    use crate::model::{AttemptRange, FileChange};
    use crate::scope::Scope;
    use crate::{AttemptId, RunsError};
    use std::path::PathBuf;
    use std::process::Command;

    /// A repository of its own, removed with the test.
    struct Repo(PathBuf);

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Repo {
        fn new() -> Self {
            let root =
                std::env::temp_dir().join(format!("shadows-range-{}", AttemptId::generate()));
            std::fs::create_dir_all(&root).unwrap();
            let repo = Self(root);
            repo.git(&["init", "-q", "-b", "main"]);
            repo
        }

        fn git(&self, args: &[&str]) -> String {
            let out = Command::new("git")
                .args(["-c", "user.name=Test", "-c", "user.email=test@localhost"])
                .args(["-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&self.0)
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}: {out:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        }

        fn commit(&self, files: &[(&str, &str)]) -> String {
            for (path, text) in files {
                let full = self.0.join(path);
                std::fs::create_dir_all(full.parent().unwrap()).unwrap();
                std::fs::write(full, text).unwrap();
            }
            self.git(&["add", "-A"]);
            self.git(&["commit", "-qm", "change"]);
            self.git(&["rev-parse", "HEAD"])
        }

        async fn read(
            &self,
            start: Option<&str>,
            result: &str,
            reported: &[String],
            refused: &[String],
        ) -> Result<AttemptRange, RunsError> {
            let writes = Scope::new(&["app/**".to_string()]).unwrap();
            let range = Range {
                start,
                result,
                prefix: "",
                writes: &writes,
                permission: None,
                reported,
                refused,
            };
            range.read(&Git::at(&self.0)).await
        }
    }

    #[tokio::test]
    async fn in_a_folder_of_its_own_a_commit_outside_the_writes_is_refused_by_name() {
        let repo = Repo::new();
        let start = repo.commit(&[("app/a.rs", "1")]);
        let outside = repo.commit(&[("app/a.rs", "2"), ("other/b.rs", "1")]);
        let result = repo.commit(&[("app/a.rs", "3")]);

        let standing = ["other/b.rs".to_string()];
        let refused = repo.read(Some(&start), &result, &[], &standing).await;
        let error = refused.unwrap_err();
        assert_eq!(error.code(), "outside_writes");
        let text = error.to_string();
        assert!(
            text.contains(&outside) && text.contains("other/b.rs"),
            "{text}"
        );
        assert!(!text.contains("app/a.rs"), "{text}");

        let shared = repo.read(Some(&start), &result, &[], &[]).await.unwrap();
        assert_eq!(shared.commits.len(), 1);
        assert_eq!(shared.commits[0].commit, outside);
        assert_eq!(shared.commits[0].outside, ["other/b.rs"]);
    }

    #[tokio::test]
    async fn a_merge_names_the_commits_it_brings_and_not_itself() {
        let repo = Repo::new();
        let start = repo.commit(&[("app/a.rs", "1")]);
        repo.git(&["checkout", "-qb", "side"]);
        let side = repo.commit(&[("other/side.rs", "1")]);
        repo.git(&["checkout", "-q", "main"]);
        repo.commit(&[("app/b.rs", "1")]);
        repo.git(&["merge", "-q", "--no-ff", "side", "-m", "merge"]);
        let result = repo.commit(&[("app/a.rs", "2")]);

        let range = repo.read(Some(&start), &result, &[], &[]).await.unwrap();
        let outside: Vec<_> = (range.commits.iter())
            .filter(|commit| !commit.outside.is_empty())
            .map(|commit| commit.commit.clone())
            .collect();
        assert_eq!(outside, [side]);
        assert_eq!(range.commits.len(), 2, "the merge changed nothing itself");
    }

    #[tokio::test]
    async fn a_branch_that_began_empty_counts_from_its_first_commit() {
        let repo = Repo::new();
        let first = repo.commit(&[("README.md", "1"), ("app/tests/a.rs", "1")]);
        let result = repo.commit(&[("app/tests/a.rs", "2")]);

        let range = repo.read(None, &result, &[], &[]).await.unwrap();
        assert!(range.whole && range.start.is_none());
        assert_eq!(range.commits.len(), 1);
        assert_eq!(range.commits[0].commit, first);
        assert!(range.changed_tests.is_empty(), "no test stood before");
    }

    #[tokio::test]
    async fn a_start_the_repository_lost_leaves_the_reported_commit_alone() {
        let repo = Repo::new();
        repo.commit(&[("app/tests/a.rs", "1"), ("other/b.rs", "1")]);
        repo.commit(&[("other/b.rs", "2")]);
        let result = repo.commit(&[("app/tests/a.rs", "2")]);

        let lost = "0123456789012345678901234567890123456789";
        let range = repo.read(Some(lost), &result, &[], &[]).await.unwrap();
        assert!(!range.whole && range.commits.is_empty());
        assert_eq!(range.changed_tests.len(), 1);
    }

    #[tokio::test]
    async fn only_tests_that_stood_before_are_named_as_changed() {
        let repo = Repo::new();
        let start = repo.commit(&[
            ("app/tests/kept.rs", "1"),
            ("app/tests/gone.rs", "1"),
            ("app/tests/back.rs", "1"),
            ("app/a.rs", "1"),
        ]);
        repo.commit(&[("app/tests/new.rs", "1"), ("app/tests/back.rs", "2")]);
        std::fs::remove_file(repo.0.join("app/tests/gone.rs")).unwrap();
        let result = repo.commit(&[
            ("app/tests/new.rs", "2"),
            ("app/tests/back.rs", "1"),
            ("app/tests/kept.rs", "2"),
            ("app/a.rs", "2"),
        ]);

        let range = repo.read(Some(&start), &result, &[], &[]).await.unwrap();
        let named: Vec<_> = (range.changed_tests.iter())
            .map(|test| (test.path.as_str(), test.change))
            .collect();
        assert_eq!(
            named,
            [
                ("app/tests/gone.rs", FileChange::Deleted),
                ("app/tests/kept.rs", FileChange::Modified),
            ]
        );
    }
}
