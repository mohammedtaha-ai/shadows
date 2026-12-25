//! One job: the person's hold on a work: taking it into their own hands, and saying that it is
//! ready. The caller stops its agent first.
use std::path::Path;

use core_db::CommandContext;

use crate::Workspaces;
use crate::error::WorkspacesError;
use crate::model::{Readied, Workspace, WorkspaceId, WorkspaceState, Writer};

/// The longest line on what the person did.
const WORDS: usize = 300;

impl Workspaces {
    fn taking(command: String, id: &WorkspaceId) -> CommandContext {
        let params = serde_json::json!({ "workspace": id });
        CommandContext::user(command, "workspace.take_over", params)
    }

    /// Whether this very command took the work over before: then a newer agent in it stays.
    pub async fn taken_over(
        &self,
        command: String,
        id: &WorkspaceId,
    ) -> Result<bool, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        let ctx = Self::taking(command, id);
        let done = self.inner.store.replay(&ctx, &work.project_id).await?;
        Ok(done.is_some())
    }

    /// Writes that a work that still goes on is in the person's hands. One that was ready is
    /// open again: its commits stay on its branch, and it has no result until the next one. One
    /// that changes the same lines as their branch holds both versions then.
    pub async fn take_over(
        &self,
        command: String,
        id: &WorkspaceId,
    ) -> Result<Workspace, WorkspacesError> {
        let ctx = Self::taking(command, id);
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let store = &this.inner.store;
            let work = store.get(&id).await?;
            let _lock = this.lock(&work.repository).await;
            this.settle_or_warn(&work.repository).await;
            if store.replay(&ctx, &work.project_id).await?.is_none() {
                this.whole_again(&work).await?;
                this.bring_in(&store.get(&id).await?).await?;
                store.take_over(&ctx, &work).await?;
            }
            store.get(&id).await
        })
        .await
    }

    /// `words` as they are kept: one line, or none.
    fn making(
        command: String,
        id: &WorkspaceId,
        words: &str,
    ) -> Result<(CommandContext, String), WorkspacesError> {
        let words = words.trim().to_string();
        if words.chars().any(char::is_control) || words.chars().count() > WORDS {
            let why = "what you did is one line of at most 300 characters";
            return Err(WorkspacesError::Invalid(why.into()));
        }
        let params = serde_json::json!({ "workspace": id, "words": words });
        let ctx = CommandContext::user(command, "workspace.make_ready", params);
        Ok((ctx, words))
    }

    /// What this very command made ready before; none the first time.
    pub async fn made_ready(
        &self,
        command: String,
        id: &WorkspaceId,
        words: &str,
    ) -> Result<Option<Readied>, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        let (ctx, _) = Self::making(command, id, words)?;
        let Some(answer) = self.inner.store.replay(&ctx, &work.project_id).await? else {
            return Ok(None);
        };
        let not_taken = serde_json::from_str(&answer)?;
        Ok(Some(Readied { work, not_taken }))
    }

    /// The person says that a work they took over is ready. Its result is the last commit of its
    /// branch, with what they had not committed in it under their name. What Git ignores there
    /// is named and not taken.
    pub async fn make_ready(
        &self,
        command: String,
        id: &WorkspaceId,
        words: &str,
    ) -> Result<Readied, WorkspacesError> {
        let (ctx, words) = Self::making(command.clone(), id, words)?;
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let store = &this.inner.store;
            let work = store.get(&id).await?;
            let _lock = this.lock(&work.repository).await;
            this.settle_or_warn(&work.repository).await;
            if let Some(done) = this.made_ready(command, &id, &words).await? {
                return Ok(done);
            }
            let work = store.get(&id).await?;
            if work.state != WorkspaceState::Open || work.deleting {
                return Err(WorkspacesError::WrongState {
                    found: work.state,
                    wanted: "made ready",
                });
            }
            if work.taken_over_at.is_none() {
                return Err(WorkspacesError::NotTakenOver);
            }
            let git = this.git(&work.project_id, &work.project_top);
            let (tip, not_taken) = match Path::new(&work.top).is_dir() {
                true => {
                    let tip = this.keep_locked(&work, Writer::Person).await?.tip;
                    (tip, this.uncommitted(&work).await?.1)
                }
                // A folder the person removed holds nothing more; its commits are on the branch.
                false => (Self::branch_tip(&git, &work).await?, Vec::new()),
            };
            let tree = git.tree(&tip).await?;
            // Commits that take each other back change nothing either.
            if git.reaches(&work.base, &tip).await? || tree == git.tree(&work.base).await? {
                return Err(WorkspacesError::EmptyResult);
            }
            this.must_be_settled(&git, &work, &tip).await?;
            let result = (tip, tree);
            store
                .make_ready(&ctx, &work, result, words, &not_taken)
                .await?;
            let work = store.get(&id).await?;
            Ok(Readied { work, not_taken })
        })
        .await
    }
}
