//! One job: accepting the commit an executor made and its report of what it
//! did.
//!
//! The executor knows what it did, so it stages its own files and commits
//! them with git itself; Runs checks the commit it reports against the
//! folder's repository and the task's `writes`, and records it. A refusal
//! leaves the attempt `Running`, so the executor can fix its commit and
//! report again.
use crate::git::Git;
use crate::model::{Attempt, AttemptRange, AttemptState, ReportedCheck};
use crate::range::Range;
use crate::scope::Scope;
use crate::store::Reported;
use crate::{AttemptOrigin, Runs, RunsError};
use core_grants::{Grant, GrantKind};
use core_workspaces::{Workspace, Writer};

impl Runs {
    /// Accepts the commit `commit` as the work of the attempt `grant` belongs
    /// to, with `report`, the executor's account of it, and `not_verified`,
    /// what it says it did not verify, which it must say even when that is
    /// nothing. The commit must be
    /// on the checked-out branch, new since Start, change only paths inside
    /// `writes`, change at least one file, bring no binary file (unless its
    /// plan is the setup plan), and leave nothing uncommitted inside `writes`.
    /// What else was committed since the start is kept with it (`Range`).
    /// One accepted report per attempt, and none after its contract conflict:
    /// the record's write decides which of the two came first. The executor's
    /// words are stored without secrets, or not at all.
    pub async fn report(
        &self,
        grant: &Grant,
        commit: &str,
        report: String,
        checks: Vec<ReportedCheck>,
        not_verified: Option<Vec<String>>,
    ) -> Result<Attempt, RunsError> {
        let (Some(thread), Some(scope), GrantKind::Executor) =
            (&grant.thread_id, &grant.scope, grant.kind)
        else {
            return Err(RunsError::NotFound);
        };
        let attempt = self.inner.store.executor_attempt(thread, scope).await?;
        Self::still_running(&attempt)?;
        let not_verified: Vec<String> = (not_verified
            .ok_or(RunsError::NotVerifiedMissing)?
            .into_iter())
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
        let context = self.inner.store.context(&attempt.id).await?;
        let expected = context
            .as_ref()
            .and_then(|(c, _)| c.task.contract.as_ref())
            .map(|c| c.checks.as_slice())
            .unwrap_or_default();
        let mut reported = std::collections::BTreeMap::new();
        if context.is_some() {
            for check in &checks {
                if !expected.iter().any(|e| e.id == check.id)
                    || reported.insert(check.id.as_str(), check).is_some()
                {
                    return Err(RunsError::ReportedChecks(format!(
                        "unknown or repeated check {}",
                        check.id
                    )));
                }
            }
            if reported.len() != expected.len() {
                return Err(RunsError::ReportedChecks(
                    "give every check exactly once".into(),
                ));
            }
        }
        let records: Vec<_> = expected
            .iter()
            .enumerate()
            .map(|(ordinal, check)| {
                (
                    attempt.task,
                    ordinal,
                    check.clone(),
                    reported[check.id.as_str()].clone(),
                )
            })
            .collect();
        let folder = self.folder_of(&attempt).await?;
        let git = self.git_on(&attempt.project_id, &folder).await?;
        let saved;
        let commit =
            if let Some(id) = &attempt.workspace_id
                && Self::hosted_commit(&attempt)
                && commit.trim() == "workspace"
            {
                let writes = self.inner.store.writes(&attempt.id).await?;
                let matcher = Scope::new(&writes).map_err(RunsError::BadScope)?;
                let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
                let works = &self.inner.workspaces;
                let paths: Vec<_> = works
                    .changes(id)
                    .await?
                    .uncommitted
                    .into_iter()
                    .filter(|path| !matcher.admits_under(&prefix, path))
                    .collect();
                if !paths.is_empty() {
                    return Err(RunsError::OutsideWrites { paths });
                }
                let agent = core_harness::Harness::label(&attempt.harness);
                saved = works.keep_agent_work(id, agent).await?.ok_or_else(|| {
                    RunsError::EmptyCommit {
                        commit: "workspace".into(),
                    }
                })?;
                &saved
            } else {
                commit.trim()
            };
        let (sha, range) = self.verify(&git, &attempt, commit).await?;
        // After what refuses, so that a refusal names what the executor wrote.
        let hide = self.redactor(&attempt.project_id).await?;
        let reported = Reported {
            commit: sha.clone(),
            report: hide.text(report.trim()),
            not_verified: (not_verified.iter()).map(|line| hide.text(line)).collect(),
            range,
            checks: (records.into_iter())
                .map(|(task, ordinal, check, mut said)| {
                    said.note = hide.text(&said.note);
                    (task, ordinal, check, said)
                })
                .collect(),
        };
        if !self
            .inner
            .store
            .record_report(&attempt.id, reported)
            .await?
        {
            // A conflict, a Stop or another report moved it first.
            let now = self.inner.store.get(&attempt.id).await?;
            self.no_conflict(&now).await?;
            return Self::still_running(&now).and(Err(RunsError::NotFound));
        }
        tracing::info!(attempt = %attempt.id, commit = %sha, "runs.reported");
        self.inner.store.get(&attempt.id).await
    }

    /// An attempt that accepted a contract conflict takes no report.
    async fn no_conflict(&self, attempt: &Attempt) -> Result<(), RunsError> {
        match self.inner.store.conflict(&attempt.id).await? {
            Some(_) => Err(RunsError::ContractConflict),
            None => Ok(()),
        }
    }

    /// Only a `Running` attempt takes a report; a `Committed` one already did.
    fn still_running(attempt: &Attempt) -> Result<(), RunsError> {
        match attempt.state {
            AttemptState::Running => Ok(()),
            AttemptState::Committed => Err(RunsError::AlreadyCommitted),
            _ => Err(RunsError::NotFound),
        }
    }

    /// The full SHA of `commit` once it passes every check, in the order an
    /// executor fixes them: that it exists, is on the branch, is new, and
    /// what it changes; with it, what else was committed since the start.
    async fn verify(
        &self,
        git: &Git,
        attempt: &Attempt,
        commit: &str,
    ) -> Result<(String, AttemptRange), RunsError> {
        let unknown = || RunsError::UnknownCommit {
            commit: commit.to_string(),
        };
        // Only a SHA is taken: anything else could be read by git as an option or a ref.
        if commit.len() < 4 || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(unknown());
        }
        let sha = git.commit(commit).await.ok_or_else(unknown)?;
        if let Some(id) = &attempt.workspace_id {
            let work = self.inner.workspaces.get(id).await?;
            let range = self.verify_apart(git, attempt, &work, &sha).await?;
            return Ok((sha, range));
        }
        let permission = self.grant_of(attempt).await?;
        // A report may arrive before the permission watcher wakes. Its commit
        // alone cannot tell us about an edit the agent left out of that commit.
        if permission.is_some() {
            let paths = self.look_outside(&attempt.id).await?;
            if !paths.is_empty() {
                return Err(RunsError::OutsidePermission { paths });
            }
        }
        let repeated = attempt.origin == AttemptOrigin::Checks
            && self
                .inner
                .store
                .previous_commit(&attempt.id)
                .await?
                .as_deref()
                == Some(&sha);
        if !git.reaches("HEAD", &sha).await {
            return Err(RunsError::NotOnBranch { commit: sha });
        }
        if !repeated
            && let Some(start) = self.inner.store.start_head(&attempt.id).await?
            && git.reaches(&start, &sha).await
        {
            return Err(RunsError::NotNew { commit: sha });
        }
        let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
        let writes = self.inner.store.writes(&attempt.id).await?;
        let matcher = Scope::new(&writes).map_err(RunsError::BadScope)?;
        let changes = git.changes(&sha).await.map_err(RunsError::Unavailable)?;
        if changes.is_empty() && !repeated {
            return Err(RunsError::EmptyCommit { commit: sha });
        }
        // A path outside the project folder is outside every pattern.
        let outside: Vec<String> = changes
            .iter()
            .filter(|c| !matcher.admits_under(&prefix, &c.path))
            .map(|c| c.path.clone())
            .collect();
        if !outside.is_empty() {
            return Err(RunsError::OutsideWrites { paths: outside });
        }
        if let Some(grant) = &permission {
            let refused: Vec<String> = (changes.iter())
                .map(|c| c.path.strip_prefix(&prefix).unwrap_or(&c.path))
                .filter(|path| !grant.admits(path))
                .map(str::to_string)
                .collect();
            if !refused.is_empty() {
                return Err(RunsError::OutsidePermission { paths: refused });
            }
        }
        let binary = changes.into_iter().filter(|c| c.binary).map(|c| c.path);
        self.no_binary(attempt, &prefix, binary.collect()).await?;
        // Left over, such a change would refuse the next Start of a task
        // with these writes.
        let dirty = self.dirty(git, &prefix, &matcher).await?;
        if !dirty.is_empty() {
            return Err(RunsError::DirtyScope { paths: dirty });
        }
        let start = self.inner.store.work_start(&attempt.id).await?;
        let reported = self.inner.store.reported_elsewhere(attempt).await?;
        let range = Range {
            start: start.as_deref(),
            result: &sha,
            prefix: &prefix,
            writes: &matcher,
            permission: permission.as_ref(),
            reported: &reported,
            // The person and other attempts commit in the project folder too.
            refused: &[],
        }
        .read(git)
        .await?;
        Ok((sha, range))
    }

    /// What `verify` asks of a commit in a folder of its own. It must be the last one of the
    /// work's branch, since that is what the checks run on and what is accepted. What enters the
    /// person's branch is the difference from the commit the work began at, so that is judged,
    /// and a commit an earlier attempt left counts with it; what only the person wrote there is
    /// theirs to answer for.
    async fn verify_apart(
        &self,
        git: &Git,
        attempt: &Attempt,
        work: &Workspace,
        sha: &str,
    ) -> Result<AttemptRange, RunsError> {
        let commit = || sha.to_string();
        if git.branch().await.as_deref() != Some(work.branch.as_str()) {
            return Err(RunsError::OffBranch {
                branch: work.branch.clone(),
            });
        }
        if !git.reaches("HEAD", sha).await {
            return Err(RunsError::NotOnBranch { commit: commit() });
        }
        // A new attempt may find its task finished by the one before it; one that was asked for
        // more, by the Planner or the person, has to bring something.
        let asked = match (attempt.origin, &attempt.addition) {
            (AttemptOrigin::Checks, _) | (_, None) => None,
            (_, Some(_)) => self.inner.store.start_head(&attempt.id).await?,
        };
        for start in std::iter::once(work.base.clone()).chain(asked) {
            if git.reaches(&start, sha).await {
                return Err(RunsError::NotNew { commit: commit() });
            }
        }
        if let Some(tip) = git.head().await.filter(|tip| tip != sha) {
            return Err(RunsError::NotTip {
                commit: commit(),
                tip,
            });
        }
        self.inner.workspaces.settled(&work.id, sha).await?;
        let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
        let writes = self.inner.store.writes(&attempt.id).await?;
        let matcher = Scope::new(&writes).map_err(RunsError::BadScope)?;
        let changes = self.inner.workspaces.changes(&work.id).await?;
        if changes.files.is_empty() {
            return Err(RunsError::EmptyCommit { commit: commit() });
        }
        let agents: Vec<_> = (changes.files.into_iter())
            .filter(|file| file.writers != [Writer::Person])
            .map(|written| written.file)
            .collect();
        let outside: Vec<String> = (agents.iter())
            .filter(|file| !matcher.admits_under(&prefix, &file.path))
            .map(|file| file.path.clone())
            .collect();
        let mut reported = self.inner.store.reported_elsewhere(attempt).await?;
        reported.extend(changes.brought_in);
        let range = Range {
            start: Some(&work.base),
            result: sha,
            prefix: &prefix,
            writes: &matcher,
            permission: None,
            reported: &reported,
            refused: &outside,
        }
        .read(git)
        .await?;
        if !outside.is_empty() {
            return Err(RunsError::OutsideWrites { paths: outside });
        }
        let binary = agents.into_iter().filter(|file| file.added.is_none());
        self.no_binary(attempt, &prefix, binary.map(|file| file.path).collect())
            .await?;
        let (dirty, left): (Vec<_>, Vec<_>) =
            (changes.uncommitted.into_iter()).partition(|path| matcher.admits_under(&prefix, path));
        let in_project = |path: String| match path.strip_prefix(&prefix) {
            Some(path) => path.to_string(),
            None => path,
        };
        if !dirty.is_empty() {
            let paths = dirty.into_iter().map(in_project).collect();
            return Err(RunsError::DirtyScope { paths });
        }
        if !left.is_empty() {
            let paths = left.into_iter().map(in_project).collect();
            return Err(RunsError::LeftOutside { paths });
        }
        Ok(range)
    }

    /// Refuses the binary files among `paths` that the task has no business bringing.
    async fn no_binary(
        &self,
        attempt: &Attempt,
        prefix: &str,
        mut paths: Vec<String>,
    ) -> Result<(), RunsError> {
        if paths.is_empty() {
            return Ok(());
        }
        let plan = self.read_plan(&attempt.workflow_id).await?;
        paths.retain(|path| !Self::brings_binary(&plan, attempt.task, prefix, path));
        match paths.is_empty() {
            true => Ok(()),
            false => Err(RunsError::BinaryFiles { paths }),
        }
    }

    /// Whether `task` may commit the binary file `path`: a setup brings a scaffold, whose
    /// icons and images are binary, and a contract may name one, such as a font. A setup is a
    /// task titled "Setup" or "Setup: ...", or any task of a plan titled "Setup".
    fn brings_binary(plan: &core_plans::Plan, task: u32, prefix: &str, path: &str) -> bool {
        let setup = |title: &str| {
            let title = title.trim();
            let word = title.split(':').next().unwrap_or(title).trim();
            word.eq_ignore_ascii_case("Setup")
        };
        let whole = core_plans::TaskLabel(task).whole();
        plan.title.trim().eq_ignore_ascii_case("Setup")
            || (plan.tasks.iter().map(|t| &t.content)).any(|content| {
                (content.number == whole && setup(&content.title))
                    || (content.number == task
                        && (content.contract.iter().flat_map(|c| &c.files))
                            .any(|file| path.strip_prefix(prefix) == Some(file.path.as_str())))
            })
    }
}
