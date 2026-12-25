//! One job: what a work holds and who wrote it, from its uncommitted files to its result.
//!
//! One writer works in a workspace at a time, so what appeared since the last look is the work of
//! whoever just stopped: the agent's commits carry the person's Git name and cannot say it.
use std::path::Path;

use crate::Workspaces;
use crate::error::WorkspacesError;
use crate::folder;
use crate::git::{AGENT_MAIL, Git, Logged, Who};
use crate::model::{Held, Workspace, WorkspaceChanges, WorkspaceCommit, WorkspaceId};
use crate::model::{WorkspaceState, Writer};

const WORKING: &[WorkspaceState] = &[WorkspaceState::Open, WorkspaceState::Ready];

impl Workspaces {
    /// The agent stopped: what it left uncommitted is committed under its name, and every
    /// commit since the last look is recorded as its own. Answers the commit made, if any.
    pub async fn keep_agent_work(
        &self,
        id: &WorkspaceId,
        agent: &str,
    ) -> Result<Option<String>, WorkspacesError> {
        let name: String = agent
            .chars()
            .filter(|c| !c.is_control() && !matches!(c, '<' | '>'))
            .collect();
        let name = match name.trim() {
            "" => "Agent".to_string(),
            name => name.to_string(),
        };
        self.keep(id, Writer::Agent { name }).await
    }

    /// What is uncommitted now is the person's: committed under their name, before an agent's
    /// next turn.
    pub async fn keep_person_work(
        &self,
        id: &WorkspaceId,
    ) -> Result<Option<String>, WorkspacesError> {
        self.keep(id, Writer::Person).await
    }

    async fn keep(
        &self,
        id: &WorkspaceId,
        writer: Writer,
    ) -> Result<Option<String>, WorkspacesError> {
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let work = this.inner.store.get(&id).await?;
            let _lock = this.lock(&work.repository).await;
            this.settle_or_warn(&work.repository).await;
            let work = this.working(&id, "kept").await?;
            this.keep_locked(&work, writer).await
        })
        .await
    }

    /// The work, still going on; refused in any other state.
    async fn working(
        &self,
        id: &WorkspaceId,
        wanted: &'static str,
    ) -> Result<Workspace, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        if !WORKING.contains(&work.state) || work.deleting {
            let found = work.state;
            return Err(WorkspacesError::WrongState { found, wanted });
        }
        Ok(work)
    }

    /// Commits what is uncommitted in the work's folder and records who wrote what is new.
    pub(crate) async fn keep_locked(
        &self,
        work: &Workspace,
        writer: Writer,
    ) -> Result<Option<String>, WorkspacesError> {
        if !Path::new(&work.top).is_dir() {
            return Err(WorkspacesError::FolderGone(work.top.clone()));
        }
        self.must_be_ours(work)?;
        let git = self.git(&work.top);
        let branch = format!("refs/heads/{}", work.branch);
        if git.branch().await?.as_deref() != Some(branch.as_str()) {
            return Err(WorkspacesError::OffBranch(work.branch.clone()));
        }
        let (message, by) = match &writer {
            Writer::Agent { name } => (
                format!("Left uncommitted by {name}"),
                Who {
                    name: name.clone(),
                    mail: AGENT_MAIL.into(),
                },
            ),
            _ => ("Edits made by hand".to_string(), git.person().await),
        };
        let made = git.commit_all(&message, &by).await?;
        let known = self.inner.store.writers(&work.id).await?;
        let new: Vec<_> = (git.log(&work.base, "HEAD").await?.iter())
            .filter(|commit| !known.contains_key(&commit.commit))
            .map(|commit| {
                let writer = signed_by_agent(commit).unwrap_or_else(|| writer.clone());
                (commit.commit.clone(), writer)
            })
            .collect();
        if !new.is_empty() {
            self.inner.store.wrote(&work.id, new).await?;
        }
        Ok(made)
    }

    /// The work has a result: a commit of its branch, ahead of its base.
    pub async fn send_ready(
        &self,
        id: &WorkspaceId,
        result: &str,
    ) -> Result<Workspace, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        let _lock = self.lock(&work.repository).await;
        self.settle_or_warn(&work.repository).await;
        let work = self.working(id, "ready").await?;
        let unknown = || WorkspacesError::UnknownResult(result.chars().take(64).collect());
        if result.len() < 7 || !result.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(unknown());
        }
        let git = self.git(&work.project_top);
        let commit = git.commit(result).await?.ok_or_else(unknown)?;
        let branch = format!("refs/heads/{}", work.branch);
        if !git.reaches(&branch, &commit).await? {
            return Err(unknown());
        }
        if git.reaches(&work.base, &commit).await? {
            return Err(WorkspacesError::EmptyResult);
        }
        let tree = git.tree(&commit).await?;
        self.set_result(id, Some((commit, tree))).await?;
        self.inner.store.get(id).await
    }

    async fn set_result(
        &self,
        id: &WorkspaceId,
        result: Option<(String, String)>,
    ) -> Result<(), WorkspacesError> {
        let to = match result {
            Some(_) => WorkspaceState::Ready,
            None => WorkspaceState::Open,
        };
        let store = &self.inner.store;
        store.shift(id, WORKING, to, Some(result), None).await
    }

    /// The person wants more of it: it has no result until the next one.
    pub async fn send_back(&self, id: &WorkspaceId) -> Result<Workspace, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        let _lock = self.lock(&work.repository).await;
        self.settle_or_warn(&work.repository).await;
        self.working(id, "open").await?;
        self.set_result(id, None).await?;
        self.inner.store.get(id).await
    }

    /// Writes on a waiting result why it waits, as the policy or its checks answered.
    pub async fn hold(&self, id: &WorkspaceId, reason: Held) -> Result<(), WorkspacesError> {
        let from = &[WorkspaceState::Ready];
        let (to, reason) = (WorkspaceState::Ready, Some(reason));
        self.inner.store.shift(id, from, to, None, reason).await
    }

    /// Takes up what the person did in a waiting work since its result: their uncommitted edits
    /// become a commit of theirs, and the result is the branch as it is now.
    pub(crate) async fn take_up(&self, work: &Workspace) -> Result<Workspace, WorkspacesError> {
        // A folder the person removed holds nothing more; its commits are on the branch.
        if Path::new(&work.top).is_dir() {
            self.keep_locked(work, Writer::Person).await?;
        }
        let git = self.git(&work.project_top);
        let branch = format!("refs/heads/{}", work.branch);
        let gone = || WorkspacesError::Git(format!("the branch `{}` is gone", work.branch));
        let tip = git.commit(&branch).await?.ok_or_else(gone)?;
        if work.result.as_deref() == Some(tip.as_str()) {
            return Ok(work.clone());
        }
        let tree = git.tree(&tip).await?;
        self.set_result(&work.id, Some((tip, tree))).await?;
        self.inner.store.get(&work.id).await
    }

    /// What the work changed since its base, who wrote each commit, and what is not committed.
    pub async fn changes(&self, id: &WorkspaceId) -> Result<WorkspaceChanges, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        let git = self.git(&work.project_top);
        let kept = work.deleted.as_ref().and_then(|kept| kept.kept_ref.clone());
        let branch = format!("refs/heads/{}", work.branch);
        let mut tip = None;
        for name in [Some(branch), kept, work.result.clone()]
            .into_iter()
            .flatten()
        {
            tip = tip.or(git.commit(&name).await?);
        }
        let tip = tip.unwrap_or_else(|| work.base.clone());
        let known = self.inner.store.writers(id).await?;
        let commits = (git.log(&work.base, &tip).await?.into_iter())
            .map(|commit| WorkspaceCommit {
                writer: (known.get(&commit.commit).cloned())
                    .or_else(|| signed_by_agent(&commit))
                    .unwrap_or(Writer::Unknown),
                commit: commit.commit,
                subject: commit.subject,
                at: commit.at,
            })
            .collect();
        let (uncommitted, not_kept) = match Git::is_worktree(Path::new(&work.top), &work.repository)
        {
            true => self.uncommitted(&work).await?,
            false => Default::default(),
        };
        Ok(WorkspaceChanges {
            files: git.changed(&work.base, &tip).await?,
            commits,
            uncommitted,
            not_kept,
        })
    }

    /// The work's uncommitted files, and what deleting its folder would lose: ignored files
    /// that are not a plain copy of the project's own, and repositories made inside.
    pub(crate) async fn uncommitted(
        &self,
        work: &Workspace,
    ) -> Result<(Vec<String>, Vec<String>), WorkspacesError> {
        let (mut files, mut lost) = (Vec::new(), Vec::new());
        for one in self.git(&work.top).unsaved(true).await? {
            match one.ignored() || one.nested() {
                true => lost.push(one.path),
                false => files.push(one.path),
            }
        }
        let (top, project) = (work.top.clone(), work.project_top.clone());
        let lost = folder::blocking(move || {
            let (top, project) = (Path::new(&top), Path::new(&project));
            lost.retain(|path| !folder::same(&top.join(path), &project.join(path)));
            lost
        });
        Ok((files, lost.await.map_err(WorkspacesError::Git)?))
    }
}

/// The agent a commit was signed for by `keep_agent_work`, should a crash have come before its
/// writer was recorded.
fn signed_by_agent(commit: &Logged) -> Option<Writer> {
    (commit.mail == AGENT_MAIL).then(|| Writer::Agent {
        name: commit.name.clone(),
    })
}
