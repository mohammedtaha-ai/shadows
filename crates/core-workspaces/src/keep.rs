//! One job: keeping what a work holds under the name of whoever wrote it, up to its result.
//!
//! One writer works in a workspace at a time, so what appeared since the last look is the work of
//! whoever just stopped: the agent's commits carry the person's Git name and cannot say it.
use std::path::Path;

use core_db::CommandContext;

use crate::Workspaces;
use crate::error::WorkspacesError;
use crate::git::{AGENT_MAIL, Git, Logged, Who, made_here};
use crate::model::{Held, Workspace, WorkspaceId, WorkspaceState, Writer};

/// What keeping a work's folder came to.
pub(crate) struct Kept {
    /// The commit made of what was uncommitted, if anything was.
    pub(crate) made: Option<String>,
    /// The last commit of the work's branch now.
    pub(crate) tip: String,
}

/// The states a work can still be written in.
pub(crate) const WORKING: &[WorkspaceState] = &[WorkspaceState::Open, WorkspaceState::Ready];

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
    /// next turn. A work they had taken over is the agent's again.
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
            let taken = work.taken_over_at.is_some();
            if taken && matches!(writer, Writer::Agent { .. }) {
                // It had stopped before the person took over: all that is new here is theirs.
                return Ok(None);
            }
            let made = this.keep_locked(&work, writer).await?.made;
            if taken {
                this.inner.store.hand_on(&id).await?;
            }
            Ok(made)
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
    ) -> Result<Kept, WorkspacesError> {
        if !Path::new(&work.top).is_dir() {
            return Err(WorkspacesError::FolderGone(work.top.clone()));
        }
        self.must_be_ours(work)?;
        self.whole_again(work).await?;
        let git = self.git(&work.project_id, &work.top);
        let branch = format!("refs/heads/{}", work.branch);
        // Asked at once: starting Git is most of their time, and mostly nothing is unsaved.
        let (on, unsaved, commits) = tokio::join!(
            git.branch(),
            git.unsaved(false),
            git.log(&work.base, "HEAD")
        );
        if on?.as_deref() != Some(branch.as_str()) {
            return Err(WorkspacesError::OffBranch(work.branch.clone()));
        }
        let (message, by) = match &writer {
            Writer::Agent { name } => (
                format!("Left uncommitted by {name}"),
                Some(Who {
                    name: name.clone(),
                    mail: AGENT_MAIL.into(),
                }),
            ),
            _ => ("Edits made by hand".to_string(), None),
        };
        let made = git.commit_all(&unsaved?, &message, by).await?;
        let commits = match made {
            Some(_) => git.log(&work.base, "HEAD").await?,
            None => commits?,
        };
        let known = self.inner.store.writers(&work.id).await?;
        let tip = match commits.last() {
            Some(last) => last.commit.clone(),
            None => Self::branch_tip(&git, work).await?,
        };
        let new: Vec<_> = (commits.iter())
            .filter(|commit| !known.contains_key(&commit.commit) && !made_here(commit))
            .map(|commit| {
                let writer = signed_by_agent(commit).unwrap_or_else(|| writer.clone());
                (commit.commit.clone(), writer)
            })
            .collect();
        if !new.is_empty() {
            self.inner.store.wrote(&work.id, new).await?;
        }
        Ok(Kept { made, tip })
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
        let git = self.git(&work.project_id, &work.project_top);
        let commit = git.commit(result).await?.ok_or_else(unknown)?;
        let branch = format!("refs/heads/{}", work.branch);
        if !git.reaches(&branch, &commit).await? {
            return Err(unknown());
        }
        if git.reaches(&work.base, &commit).await? {
            return Err(WorkspacesError::EmptyResult);
        }
        self.must_be_settled(&git, &work, &commit).await?;
        let tree = git.tree(&commit).await?;
        self.set_result(id, commit, tree).await?;
        self.inner.store.get(id).await
    }

    async fn set_result(
        &self,
        id: &WorkspaceId,
        commit: String,
        tree: String,
    ) -> Result<(), WorkspacesError> {
        let (store, result) = (&self.inner.store, Some((commit, tree)));
        let to = WorkspaceState::Ready;
        store.shift(id, WORKING, to, result, None).await
    }

    /// More is wanted of it: it has no result until the next one. When it changes the same lines
    /// as the person's branch, its folder holds both versions then (`Workspace::brought_in`).
    pub async fn send_back(
        &self,
        command: String,
        id: &WorkspaceId,
    ) -> Result<Workspace, WorkspacesError> {
        self.open_again(command, id, true).await
    }

    /// Its result waits no more, and nobody goes on in its folder yet: that stays as it is.
    pub async fn take_back(
        &self,
        command: String,
        id: &WorkspaceId,
    ) -> Result<Workspace, WorkspacesError> {
        self.open_again(command, id, false).await
    }

    async fn open_again(
        &self,
        command: String,
        id: &WorkspaceId,
        goes_on: bool,
    ) -> Result<Workspace, WorkspacesError> {
        let params = serde_json::json!({ "workspace": id });
        let ctx = CommandContext::user(command, "workspace.send_back", params);
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let store = &this.inner.store;
            let work = store.get(&id).await?;
            let _lock = this.lock(&work.repository).await;
            this.settle_or_warn(&work.repository).await;
            if store.replay(&ctx, &work.project_id).await?.is_none() {
                if goes_on {
                    this.bring_in(&store.get(&id).await?).await?;
                }
                store.send_back(&ctx, &work).await?;
            }
            store.get(&id).await
        })
        .await
    }

    /// Writes on a waiting result why it waits, as the policy or its checks answered.
    pub async fn hold(&self, id: &WorkspaceId, reason: Held) -> Result<(), WorkspacesError> {
        let from = &[WorkspaceState::Ready];
        let (to, reason) = (WorkspaceState::Ready, Some(reason));
        self.inner.store.shift(id, from, to, None, reason).await
    }

    /// Writes on an open work why its result could not be sent on.
    pub async fn not_sent(&self, id: &WorkspaceId, message: String) -> Result<(), WorkspacesError> {
        let (from, to) = (&[WorkspaceState::Open], WorkspaceState::Open);
        let reason = Some(Held::Failed { message });
        self.inner.store.shift(id, from, to, None, reason).await
    }

    /// Takes up what the person did in a waiting work since its result: their uncommitted edits
    /// become a commit of theirs, and the result is what they last made.
    pub(crate) async fn take_up(&self, work: &Workspace) -> Result<Workspace, WorkspacesError> {
        let git = self.git(&work.project_id, &work.project_top);
        let tip = match Path::new(&work.top).is_dir() {
            true => self.keep_locked(work, Writer::Person).await?.tip,
            // A folder the person removed holds nothing more; its commits are on the branch.
            false => Self::branch_tip(&git, work).await?,
        };
        let result = self.result_now(&git, work, tip).await?;
        if work.result.as_deref() == Some(result.as_str()) {
            return Ok(work.clone());
        }
        self.must_be_settled(&git, work, &result).await?;
        let tree = git.tree(&result).await?;
        self.set_result(&work.id, result, tree).await?;
        self.inner.store.get(&work.id).await
    }

    /// The last commit of a branch that must still be there: the work goes on or waits.
    pub(crate) async fn branch_tip(git: &Git, work: &Workspace) -> Result<String, WorkspacesError> {
        let branch = format!("refs/heads/{}", work.branch);
        let gone = || WorkspacesError::Git(format!("the branch `{}` is gone", work.branch));
        git.commit(&branch).await?.ok_or_else(gone)
    }

    /// What a waiting work's result is with its branch at `tip`: the last commit the person made
    /// after the recorded one, with whatever they made it on, else the recorded one. What only an
    /// agent wrote after its result is not in it: no report named it, and no check saw it.
    pub(crate) async fn result_now(
        &self,
        git: &Git,
        work: &Workspace,
        tip: String,
    ) -> Result<String, WorkspacesError> {
        let Some(result) = work.result.as_ref().filter(|result| **result != tip) else {
            return Ok(tip);
        };
        let after = git.log(result, &tip).await?;
        if after.is_empty() {
            // A branch somebody took back to an earlier commit.
            return Ok(tip);
        }
        let known = self.inner.store.writers(&work.id).await?;
        let by_hand = after.into_iter().rev().find(|commit| {
            let writer = known.get(&commit.commit).cloned();
            let writer = writer.or_else(|| signed_by_agent(commit));
            !matches!(writer, Some(Writer::Agent { .. }))
        });
        Ok(by_hand.map_or_else(|| result.clone(), |commit| commit.commit))
    }
}

/// The agent a commit was signed for by `keep_agent_work`, should a crash have come before its
/// writer was recorded.
pub(crate) fn signed_by_agent(commit: &Logged) -> Option<Writer> {
    (commit.mail == AGENT_MAIL).then(|| Writer::Agent {
        name: commit.name.clone(),
    })
}
