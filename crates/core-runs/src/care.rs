//! One job: how much care a task asks for, with what its work really changed beside what its
//! plan named.
//!
//! A plan is weighed by the paths it names. The work can go further: words that turn into a
//! migration, or lines that give somebody a right. What is found raises the task's care by
//! itself and never lowers it.
use std::path::Path;

use core_plans::{ChangedFile, TaskTier, Tier, TierReason, TierRule, WorkflowId};
use core_workspaces::WorkspaceState;

use crate::changed_lines::ChangedLines;
use crate::git::Git;
use crate::scope::Scope;
use crate::{Attempt, Runs, RunsError};

/// How much care a task asks for now that work was done on it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct WorkCare {
    /// The one that holds.
    pub tier: Tier,
    /// What held before the work, when the work raised it.
    #[schema(required)]
    pub raised_from: Option<Tier>,
    /// What in the work raised it; empty when nothing did. The path is the project's, one
    /// outside the project's part of the repository begun with `/`.
    pub reasons: Vec<TierReason>,
}

impl WorkCare {
    fn of<'a>(planned: &TaskTier, files: impl IntoIterator<Item = ChangedFile<'a>>) -> Self {
        let (found, reasons) = Tier::of_change(files);
        // The person may give a plan less care than its paths mean, and never less than what was
        // really changed.
        match found > planned.tier {
            true => Self {
                tier: found,
                raised_from: Some(planned.tier),
                reasons,
            },
            false => Self {
                tier: planned.tier,
                raised_from: None,
                reasons: Vec::new(),
            },
        }
    }
}

impl Runs {
    /// The care of a task, weighed by all that its work changed so far: committed, or as it
    /// stands in the folder while an attempt goes on.
    pub async fn care(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<WorkCare, RunsError> {
        let plan = self.plan(workflow, version).await?;
        let planned = plan.tiers.iter().find(|tier| tier.task == task);
        let planned = planned.ok_or(RunsError::NotFound)?;
        let attempts = self.attempts(workflow, version, task).await?;
        let mut files = Vec::new();
        for (at, attempt) in attempts.iter().enumerate() {
            // In a folder of its own a later attempt goes on from the earlier one.
            let earlier = attempts[..at].iter();
            if attempt.workspace_id.is_some()
                && (earlier.clone()).any(|later| later.workspace_id == attempt.workspace_id)
            {
                continue;
            }
            files.extend(self.changed_by(attempt).await?);
        }
        Ok(WorkCare::of(
            planned,
            files.iter().map(ChangedLines::weighed),
        ))
    }

    /// The one tier that what is asked of `attempt` goes by. A change that cannot be read counts
    /// as the most care: nobody knows that it asks for less.
    pub(crate) async fn tier_of(&self, attempt: &Attempt) -> Tier {
        let task = (&attempt.workflow_id, attempt.version, attempt.task);
        match self.care(task.0, task.1, task.2).await {
            Ok(care) => care.tier,
            Err(error) => {
                tracing::warn!(attempt = %attempt.id, %error, "runs.care_unread");
                Tier::Guarded
            }
        }
    }

    /// The files by which the work of `attempt` came to need the most care, more than its task
    /// had; none when they could not be read.
    pub(crate) async fn risk_grew(&self, attempt: &Attempt) -> Option<Vec<String>> {
        let task = (&attempt.workflow_id, attempt.version, attempt.task);
        let care = match self.care(task.0, task.1, task.2).await {
            Ok(care) => care,
            Err(error) => {
                tracing::warn!(attempt = %attempt.id, %error, "runs.care_unread");
                return None;
            }
        };
        if care.tier != Tier::Guarded {
            return Some(Vec::new());
        }
        let mut paths: Vec<String> = (care.reasons.into_iter())
            .filter_map(|reason| reason.path)
            .collect();
        paths.dedup();
        Some(paths)
    }

    /// What the judge of `attempt` is told when its work asks for more care than its plan did;
    /// empty when it does not.
    pub(crate) async fn raised_line(&self, attempt: &Attempt) -> String {
        let task = (&attempt.workflow_id, attempt.version, attempt.task);
        let care = match self.care(task.0, task.1, task.2).await {
            Ok(care) => care,
            Err(error) => {
                tracing::warn!(attempt = %attempt.id, %error, "runs.notify_care_unread");
                return "Shadows could not read whether this work asks for more care than the plan \
                        said.\n"
                    .into();
            }
        };
        let Some(from) = care.raised_from else {
            return String::new();
        };
        let why: Vec<String> = (care.reasons.iter())
            .map(|reason| {
                let path = reason.path.as_deref().unwrap_or_default();
                format!("{path} ({})", Self::said(reason.rule))
            })
            .collect();
        format!(
            "This work asks for more care than its plan did, `{}` and no longer `{}`: {}\n",
            Self::tier_name(care.tier),
            Self::tier_name(from),
            why.join(", ")
        )
    }

    fn tier_name(tier: Tier) -> &'static str {
        match tier {
            Tier::Words => "words",
            Tier::Ordinary => "ordinary",
            Tier::Shared => "shared",
            Tier::Guarded => "guarded",
        }
    }

    fn said(rule: TierRule) -> &'static str {
        match rule {
            TierRule::OnlyWords => "text people read",
            TierRule::Sensitive => "a secret, or what runs by itself",
            TierRule::AgentInstructions => "what agents are told",
            TierRule::StoredData => "stored data",
            TierRule::Access => "who may do what",
            TierRule::Money => "money",
            TierRule::Dependencies => "dependencies",
            TierRule::ApiContract => "an API's description",
            TierRule::WholeProject => "the whole project",
            TierRule::UsedByTask => "another task's input",
            TierRule::Asked => "the plan asked",
            TierRule::Removed => "a file taken away",
        }
    }

    /// What `attempt` changed that is still there to be judged, each path as the project names it.
    async fn changed_by(&self, attempt: &Attempt) -> Result<Vec<ChangedLines>, RunsError> {
        let project = self.folder(&attempt.project_id).await?;
        let git = Git::at(&project);
        let Some(prefix) = git.prefix().await else {
            return Err(RunsError::NotGit);
        };
        let read = match (&attempt.workspace_id, &attempt.commit) {
            (Some(id), commit) => {
                let work = self.inner.workspaces.get(id).await?;
                let thrown = [WorkspaceState::Rejected, WorkspaceState::Deleted];
                let folder = Path::new(&work.folder);
                match commit {
                    _ if thrown.contains(&work.state) => Ok(Vec::new()),
                    Some(commit) => ChangedLines::committed(&git, Some(&work.base), commit).await,
                    None if folder.is_dir() => {
                        let own = self.git_on(&attempt.project_id, folder).await?;
                        ChangedLines::standing(&own, folder, &work.prefix, Some(&work.base)).await
                    }
                    None => Ok(Vec::new()),
                }
            }
            (None, Some(commit)) => ChangedLines::committed(&git, None, commit).await,
            (None, None) if self.inner.store.holds_scope(&attempt.id).await? => {
                let writes = self.inner.store.writes(&attempt.id).await?;
                let scope = Scope::new(&writes).map_err(RunsError::BadScope)?;
                let begun = self.inner.store.start_head(&attempt.id).await?;
                let git = self.git_on(&attempt.project_id, &project).await?;
                let read = ChangedLines::standing(&git, &project, &prefix, begun.as_deref()).await;
                read.map(|mut files| {
                    // The folder is the person's too: outside the task's writes it is not its work.
                    files.retain(|file| scope.admits_under(&prefix, &file.path));
                    files
                })
            }
            (None, None) => Ok(Vec::new()),
        };
        let mut files = read.map_err(RunsError::Unavailable)?;
        for file in &mut files {
            file.path = match file.path.strip_prefix(&prefix) {
                Some(inside) => inside.to_string(),
                None => format!("/{}", file.path),
            };
        }
        Ok(files)
    }
}

#[cfg(test)]
mod tests {
    use super::WorkCare;
    use core_plans::{ChangedFile, TaskTier, Tier, TierRule};

    fn care(computed: Tier, chosen: Option<Tier>, path: &str) -> WorkCare {
        let tier = chosen.unwrap_or(computed);
        let planned = TaskTier {
            task: 1,
            tier,
            computed,
            chosen,
            reasons: Vec::new(),
        };
        let (gone, lines) = (false, None);
        WorkCare::of(&planned, [ChangedFile { path, gone, lines }])
    }

    #[test]
    fn work_raises_care_and_never_lowers_it() {
        const MIGRATION: &str = "db/migrations/0002_users.sql";
        let raised = care(Tier::Words, None, MIGRATION);
        assert_eq!(
            (raised.tier, raised.raised_from, raised.reasons[0].rule),
            (Tier::Guarded, Some(Tier::Words), TierRule::StoredData)
        );
        // The person chose less for what the plan named, and it was changed after all.
        let outgrown = care(Tier::Guarded, Some(Tier::Ordinary), MIGRATION);
        assert_eq!(outgrown.tier, Tier::Guarded);
        assert_eq!(outgrown.raised_from, Some(Tier::Ordinary));
        for (computed, chosen, path) in [
            (Tier::Guarded, None, "README.md"),
            (Tier::Ordinary, Some(Tier::Guarded), MIGRATION),
        ] {
            let same = care(computed, chosen, path);
            assert_eq!(same.raised_from, None);
            assert_eq!(same.tier, chosen.unwrap_or(computed));
            assert!(same.reasons.is_empty());
        }
    }
}
