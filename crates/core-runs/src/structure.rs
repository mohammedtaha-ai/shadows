//! One job: holding a report to the project's structure. An import the attempt
//! added that goes where its layer may not is refused with what would be allowed,
//! so the executor fixes it in the same turn. What the project broke before is not
//! the attempt's, and a check that cannot run refuses nothing.
use std::collections::HashMap;

use code_record::{Rewritten, Violation};
use codebase::Codebase;
use core_grants::{Grant, GrantKind};
use core_standards::{Enforce, ExceptionInput, StandardsError, StructureException};

use crate::git::Git;
use crate::model::Attempt;
use crate::scope::Scope;
use crate::{FileChange, Runs, RunsError};

/// After this many refusals in a row of one import the person is asked instead.
const REFUSALS_MAX: u32 = 3;
/// The most files of one attempt that are judged, and the largest of them.
const FILES_MAX: usize = 500;
const BYTES_MAX: usize = 1_048_576;

/// How often one attempt's report was refused in a row, by file and imported file.
pub(crate) type Refused = HashMap<(String, String), u32>;

impl Runs {
    /// An agent's request that a file or folder may use a layer its own may not: an
    /// executor's is named by its running task. The person answers it.
    pub async fn ask_exception(
        &self,
        grant: &Grant,
        input: ExceptionInput,
    ) -> Result<StructureException, RunsError> {
        let asked_by = match grant.kind {
            GrantKind::Executor => {
                let attempt = self.running_attempt(grant).await?;
                format!("{}'s executor", core_plans::TaskLabel(attempt.task))
            }
            GrantKind::Thread => "the Planner".to_string(),
            _ => "an external agent".to_string(),
        };
        Ok((self.inner.code_record)
            .ask_exception(&grant.project_id, &asked_by, input)
            .await?)
    }

    /// Refuses the report of `sha` while it brings an import its layer may not have,
    /// that no one asked the person about.
    pub(crate) async fn keeps_structure(
        &self,
        git: &Git,
        attempt: &Attempt,
        sha: &str,
        prefix: &str,
        writes: &Scope,
    ) -> Result<(), RunsError> {
        let mut added = match self.added(git, attempt, sha, prefix, writes).await {
            Ok(added) => added,
            Err(error) => {
                tracing::warn!(attempt = %attempt.id, %error, "runs.structure_unchecked");
                return Ok(());
            }
        };
        added.retain(|v| !v.waits);
        let key = |v: &Violation| (v.path.clone(), v.target.clone());
        let asked: Vec<&Violation> = {
            let mut all = self.inner.refused.lock().expect("refused reports");
            if added.is_empty() {
                all.remove(&attempt.id);
                return Ok(());
            }
            let counts = all.entry(attempt.id.clone()).or_default();
            // In a row: what this report no longer brings starts again.
            counts.retain(|held, _| added.iter().any(|v| key(v) == *held));
            (added.iter())
                .filter(|v| {
                    let count = counts.entry(key(v)).or_default();
                    *count += 1;
                    *count >= REFUSALS_MAX
                })
                .collect()
        };
        let task = core_plans::TaskLabel(attempt.task);
        let mut asked_about = Vec::new();
        for violation in asked {
            let reason = format!(
                "{task}'s executor brought this import back {REFUSALS_MAX} times: {}",
                violation.told()
            );
            let by = format!("Shadows, for {task}");
            let input = ExceptionInput {
                path: violation.path.clone(),
                to_layer: violation.to.to_string(),
                reason,
            };
            match (self.inner.code_record)
                .ask_exception(&attempt.project_id, &by, input)
                .await
            {
                Ok(_) => asked_about.push(format!("{}:{}", violation.path, violation.line)),
                Err(error) => {
                    tracing::warn!(attempt = %attempt.id, %error, "runs.structure_not_asked");
                }
            }
        }
        Err(RunsError::BreaksStructure {
            imports: added.iter().map(Violation::told).collect(),
            asked: asked_about,
        })
    }

    /// The violations between the attempt's start and `sha`, in the files it may
    /// write; none where the project only warns.
    async fn added(
        &self,
        git: &Git,
        attempt: &Attempt,
        sha: &str,
        prefix: &str,
        writes: &Scope,
    ) -> Result<Vec<Violation>, String> {
        let record = &self.inner.code_record;
        let project = &attempt.project_id;
        if record.enforce(project).await.map_err(said)? == Enforce::Warn {
            return Ok(Vec::new());
        }
        let start = self.inner.store.start_head(&attempt.id).await;
        let start = start.map_err(said)?;
        let changes = git.changes_since(start.as_deref(), sha).await?;
        let mut files = Vec::new();
        for (path, change) in changes {
            let Some(inside) = path.strip_prefix(prefix) else {
                continue;
            };
            if !writes.admits(inside)
                || !Codebase::reads_symbols(inside)
                || Codebase::is_test(inside)
                || files.len() >= FILES_MAX
            {
                continue;
            }
            let before = match (&start, change) {
                (None, _) | (_, FileChange::Added) => None,
                (Some(start), _) => text(git, start, &path).await?,
            };
            let after = match change {
                FileChange::Deleted => None,
                _ => text(git, sha, &path).await?,
            };
            files.push(Rewritten {
                path: inside.to_string(),
                before,
                after,
            });
        }
        let site = self.site_of(attempt).await.map_err(said)?;
        let worktree = match site.separate {
            true => Some(self.differing(project, site.folder).await.map_err(said)?),
            false => None,
        };
        let added = record.added_violations(project, files, worktree.as_ref());
        added.await.map_err(said)
    }
}

async fn text(git: &Git, commit: &str, path: &str) -> Result<Option<String>, String> {
    let bytes = git.blob(commit, path).await?;
    Ok(bytes
        .filter(|b| b.len() <= BYTES_MAX)
        .and_then(|b| String::from_utf8(b).ok()))
}

impl From<StandardsError> for RunsError {
    fn from(error: StandardsError) -> Self {
        match error {
            StandardsError::Storage(error) => Self::Storage(error),
            other => Self::InvalidException(other.to_string()),
        }
    }
}

fn said(error: impl std::fmt::Display) -> String {
    error.to_string()
}
