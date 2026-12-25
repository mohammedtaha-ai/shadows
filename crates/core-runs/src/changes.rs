//! One attempt's file list, from its captured contract and the evidence of its changes.
use crate::git::Git;
use crate::scope::Scope;
use crate::store::saved::SavedEntry;
use crate::{Attempt, AttemptId, FileChange, Runs, RunsError, SavedState};
use core_plans::{FileAction, FileWork};
use core_workspaces::{WorkspaceId, Writer};
use std::collections::{BTreeMap, HashSet};

const MAX_FILES: usize = 500;

#[derive(Debug, Clone, Copy, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChangeSource {
    Folder,
    Commit,
    Saved,
    Left,
    None,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ChangedPath {
    pub path: String,
    pub change: FileChange,
    pub declared: bool,
    pub state: Option<SavedState>,
    /// Only reported for leftovers when both the folder and the index can be read.
    pub changed_since: Option<bool>,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct AttemptChanges {
    pub writes: Vec<String>,
    /// The files its contract creates, modifies or deletes; one it only reads is not listed.
    pub declared: Vec<FileWork>,
    pub files: Vec<ChangedPath>,
    pub source: ChangeSource,
    pub more: usize,
}

impl Runs {
    /// The folder is evidence of scope only. A copy remains readable after its ref is gone.
    pub async fn changes(&self, id: &AttemptId) -> Result<AttemptChanges, RunsError> {
        let store = &self.inner.store;
        let attempt = store.get(id).await?;
        let writes = store.writes(id).await?;
        let declared: Vec<FileWork> = store
            .context(id)
            .await?
            .and_then(|(context, _)| context.task.contract)
            .map(|contract| contract.files)
            .unwrap_or_default()
            .into_iter()
            .filter(|file| file.action != FileAction::Read)
            .collect();
        let names: HashSet<_> = declared.iter().map(|file| file.path.as_str()).collect();
        let mut files = Vec::new();
        let mut push = |path: String, change, state, changed_since| {
            files.push(ChangedPath {
                declared: names.contains(path.as_str()),
                path,
                change,
                state,
                changed_since,
            });
        };
        let source;
        let mut more = 0;
        if let Some(commit) = &attempt.commit {
            let git = Git::at(&self.folder(&attempt.project_id).await?);
            let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
            let base = self.result_base(attempt.workspace_id.as_ref()).await?;
            let changes = match &base {
                Some(base) => git.between(Some(base), commit).await,
                None => git.changes(commit).await,
            };
            for item in changes.map_err(RunsError::Unavailable)? {
                if let Some(path) = item.path.strip_prefix(&prefix) {
                    push(path.to_string(), item.action, None, None);
                }
            }
            source = ChangeSource::Commit;
        } else if let Some(work) = &attempt.workspace_id {
            let mut written = self.written_apart(&attempt, work).await?;
            if store.holds_scope(id).await? {
                let folder = self.folder_of(&attempt).await?;
                let git = self.git_on(&attempt.project_id, &folder).await?;
                let (uncommitted, cut) = self.uncommitted(&git, &writes).await?;
                more = cut;
                for (path, change) in uncommitted {
                    Self::then(&mut written, path, change);
                }
            }
            for (path, change) in written {
                push(path, change, None, None);
            }
            source = ChangeSource::Folder;
        } else if let Some(row) = store.recorded_save(id).await? {
            let mut entries: Vec<SavedEntry> = serde_json::from_str(&row.files_json)?;
            let uncopied = entries.iter().any(|f| f.state == SavedState::Left);
            entries.sort_by(|a, b| a.path.cmp(&b.path));
            more = entries.len().saturating_sub(MAX_FILES);
            entries.truncate(MAX_FILES);
            let pending: Vec<_> = entries
                .iter()
                .filter(|f| f.state != SavedState::Cleaned)
                .map(|f| f.path.clone())
                .collect();
            let current = if pending.is_empty() {
                None
            } else if let Ok(folder) = self.folder(&attempt.project_id).await {
                Git::at(&folder).standing(&pending).await.ok()
            } else {
                None
            };
            let mut current = current.into_iter().flatten();
            for entry in entries {
                let since = if entry.state == SavedState::Cleaned {
                    None
                } else {
                    current.next().map(|now| now != entry.standing)
                };
                push(entry.path, entry.change, Some(entry.state), since);
            }
            source = if row.commit_sha.is_some() {
                ChangeSource::Saved
            } else if uncopied {
                ChangeSource::Left
            } else {
                ChangeSource::Folder
            };
        } else if store.holds_scope(id).await? {
            let folder = self.folder(&attempt.project_id).await?;
            let git = self.git_on(&attempt.project_id, &folder).await?;
            let (uncommitted, cut) = self.uncommitted(&git, &writes).await?;
            more = cut;
            for (path, change) in uncommitted {
                push(path, change, None, None);
            }
            source = ChangeSource::Folder;
        } else {
            source = ChangeSource::None;
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        more += files.len().saturating_sub(MAX_FILES);
        files.truncate(MAX_FILES);
        Ok(AttemptChanges {
            writes,
            declared,
            files,
            source,
            more,
        })
    }

    /// The first uncommitted files of the folder of `git` inside `writes`, in path order, and how
    /// many more there are.
    async fn uncommitted(
        &self,
        git: &Git,
        writes: &[String],
    ) -> Result<(Vec<(String, FileChange)>, usize), RunsError> {
        let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
        let scope = Scope::new(writes).map_err(RunsError::BadScope)?;
        let mut paths = self.dirty(git, &prefix, &scope).await?;
        paths.retain(|p| !p.ends_with('/'));
        paths.sort();
        let more = paths.len().saturating_sub(MAX_FILES);
        paths.truncate(MAX_FILES);
        let head = git.head().await;
        let base = git.entries_at(head.as_deref(), &paths).await;
        let base = base.map_err(RunsError::Unavailable)?;
        let now = git.standing(&paths).await.map_err(RunsError::Unavailable)?;
        let changes = paths.into_iter().zip(now).map(|(path, file)| {
            let change = match (base.contains_key(&path), file.in_folder()) {
                (false, _) => FileChange::Added,
                (true, false) => FileChange::Deleted,
                (true, true) => FileChange::Modified,
            };
            (path, change)
        });
        Ok((changes.collect(), more))
    }

    /// What the agent of an attempt without an accepted commit has committed in its own folder,
    /// itself or when it stopped: from where it began to where the task's next attempt did,
    /// without what the person wrote there in between.
    async fn written_apart(
        &self,
        attempt: &Attempt,
        work: &WorkspaceId,
    ) -> Result<BTreeMap<String, FileChange>, RunsError> {
        let store = &self.inner.store;
        let git = Git::at(&self.folder(&attempt.project_id).await?);
        let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
        let begun = store.start_head(&attempt.id).await?;
        let task = (&attempt.workflow_id, attempt.version, attempt.task);
        let next = (self.attempts(task.0, task.1, task.2).await?.into_iter())
            .find(|next| next.number == attempt.number + 1)
            .filter(|next| next.workspace_id.as_ref() == Some(work));
        let ended = match next {
            Some(next) => store.start_head(&next.id).await?,
            None => None,
        };
        let mut written = BTreeMap::new();
        for commit in self.inner.workspaces.changes(work).await?.commits {
            let before = match &begun {
                Some(begun) => git.reaches(begun, &commit.commit).await,
                None => false,
            };
            let after = match &ended {
                Some(ended) => !git.reaches(ended, &commit.commit).await,
                None => false,
            };
            if before || after || commit.writer == Writer::Person {
                continue;
            }
            let changes = git.changes(&commit.commit).await;
            for change in changes.map_err(RunsError::Unavailable)? {
                if let Some(path) = change.path.strip_prefix(&prefix) {
                    Self::then(&mut written, path.to_string(), change.action);
                }
            }
        }
        Ok(written)
    }

    /// Adds a later change of `path` to what was changed before it.
    fn then(written: &mut BTreeMap<String, FileChange>, path: String, change: FileChange) {
        let change = match (written.get(&path), change) {
            (Some(FileChange::Added), FileChange::Deleted) => {
                written.remove(&path);
                return;
            }
            (Some(FileChange::Added), _) => FileChange::Added,
            (Some(FileChange::Deleted), FileChange::Added) => FileChange::Modified,
            (_, change) => change,
        };
        written.insert(path, change);
    }
}
