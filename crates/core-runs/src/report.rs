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
use crate::{Runs, RunsError};
use core_grants::{Grant, GrantKind};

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
    /// the record's write decides which of the two came first.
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
        let not_verified = (not_verified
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
        let records = expected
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
        let git = Git::at(&self.folder(&attempt.project_id).await?);
        let (sha, range) = self.verify(&git, &attempt, commit.trim()).await?;
        let reported = Reported {
            commit: sha.clone(),
            report: report.trim().to_string(),
            not_verified,
            range,
            checks: records,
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
        let repeated = attempt.origin == crate::AttemptOrigin::Checks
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
        let binary: Vec<String> = changes
            .into_iter()
            .filter(|c| c.binary)
            .map(|c| c.path)
            .collect();
        if !binary.is_empty() {
            let plan = self.read_plan(&attempt.workflow_id).await?;
            let refused: Vec<String> = (binary.into_iter())
                .filter(|path| !Self::brings_binary(&plan, attempt.task, &prefix, path))
                .collect();
            if !refused.is_empty() {
                return Err(RunsError::BinaryFiles { paths: refused });
            }
        }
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
            reported: &reported,
            // The person and other attempts commit in the project folder too.
            alone: false,
        }
        .read(git)
        .await?;
        Ok((sha, range))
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
