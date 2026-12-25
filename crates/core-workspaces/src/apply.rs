//! One job: moving the person's branch to a commit made aside, whole or not at all.
//!
//! What would stop Git is looked for first, while nothing has changed. The row then says
//! applying, Git moves the branch, and only what the repository holds afterwards says whether
//! it did: never Git's exit, and never what was meant to happen.
use std::collections::BTreeSet;
use std::path::Path;

use core_db::{CommandContext, Storage};
use serde::Serialize;

use crate::Workspaces;
use crate::checkout::Passage;
use crate::error::WorkspacesError;
use crate::git::Git;
use crate::model::{AcceptedOver, ApplyOutcome, Held, PreparedId, WorkspaceId};
use crate::prepare::{CLEANED, kept_name};
use crate::seam::Step;
use crate::store::{Move, MoveKind, MoveState};

/// What Git names when the person has a merge, or a picked commit, of their own unfinished.
const MERGING: [&str; 2] = ["MERGE_HEAD", "CHERRY_PICK_HEAD"];

/// What stops the move is told as this when nothing better is known after a restart.
const STOPPED: &str = "Shadows stopped before this was finished, so nothing was applied";

const UNSIGNED: &str = "your Git settings let only signed commits into a branch \
    (merge.verifySignatures), and the commit of a result is not signed, so nothing was changed";

/// The person's word over checks that did not pass on a prepared result.
#[derive(Debug, Clone, Serialize)]
pub struct Despite {
    /// Why it is taken all the same, in one line.
    pub reason: String,
    /// The checks that did not pass, by the work they judge.
    pub checks: Vec<(WorkspaceId, Vec<String>)>,
}

/// The longest reason that fits a line of a commit's record.
const REASON: usize = 300;

impl Despite {
    /// Refused without a reason, or without a check it is over.
    fn checked(mut self) -> Result<Self, WorkspacesError> {
        let invalid = |why: &str| Err(WorkspacesError::Invalid(why.into()));
        self.reason = self.reason.trim().to_string();
        if self.reason.is_empty() {
            return invalid("say why it is accepted over its checks");
        }
        if self.reason.chars().any(char::is_control) || self.reason.chars().count() > REASON {
            return invalid("the reason is one line of at most 300 characters");
        }
        if self.checks.iter().all(|(_, checks)| checks.is_empty()) {
            return invalid("no check stands against it");
        }
        Ok(self)
    }
}

impl Workspaces {
    /// Moves the person's branch to a prepared result. Refused when the branch is not where it
    /// was then. Held, with nothing changed, when the person's uncommitted work or another
    /// program is in the way; the same prepared result can then be applied again.
    pub async fn apply(
        &self,
        command: String,
        id: &PreparedId,
    ) -> Result<ApplyOutcome, WorkspacesError> {
        let params = serde_json::json!({ "prepared": id });
        let ctx = CommandContext::user(command, "workspace.apply", params);
        self.apply_as(ctx, id, None).await
    }

    /// `apply` over checks that did not pass on this very result, by the person's own word. The
    /// word goes into the commit's message and stays on each work, also once it is undone.
    pub async fn apply_despite(
        &self,
        command: String,
        id: &PreparedId,
        despite: Despite,
    ) -> Result<ApplyOutcome, WorkspacesError> {
        let despite = despite.checked()?;
        let params = serde_json::json!({ "prepared": id, "despite": despite });
        let ctx = CommandContext::user(command, "workspace.apply", params);
        self.apply_as(ctx, id, Some(despite)).await
    }

    async fn apply_as(
        &self,
        ctx: CommandContext,
        id: &PreparedId,
        despite: Option<Despite>,
    ) -> Result<ApplyOutcome, WorkspacesError> {
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let store = &this.inner.store;
            let project = store.get_move(&id).await?.project_id;
            let _lock = this.lock(&store.get_move(&id).await?.repository).await;
            // A step of this very command that a crash cut short is finished here.
            this.settle(&store.get_move(&id).await?.repository).await?;
            let mut moving = match store.replay(&ctx, &project).await? {
                Some(done) => store.get_move(&PreparedId::from_recorded(done)).await?,
                None => store.get_move(&id).await?,
            };
            match moving.state {
                MoveState::Applied => {}
                MoveState::Prepared if moving.kind == MoveKind::Apply => {
                    if let Some(despite) = &despite {
                        moving = this.sign(moving, despite).await?;
                    }
                    if let Some(reason) = this.move_branch(&moving, &ctx).await? {
                        return Ok(ApplyOutcome::Held { reason });
                    }
                }
                _ => {
                    let why = "it is not waiting any more".to_string();
                    return Err(WorkspacesError::PrepareAgain(why));
                }
            }
            Ok(ApplyOutcome::Applied {
                works: moving.works(),
                commit: moving.commit,
            })
        })
        .await
    }

    /// The prepared result with the person's word in the message of its last commit: the same
    /// files and parents, so what was checked is what is applied.
    async fn sign(&self, mut moving: Move, despite: &Despite) -> Result<Move, WorkspacesError> {
        let at = Storage::now();
        let mut names = BTreeSet::new();
        for (work, checks) in &despite.checks {
            let taken = moving.steps.iter_mut().find(|step| step.work == *work);
            let step = taken.ok_or_else(|| {
                WorkspacesError::Invalid("a check is of a work this does not take".into())
            })?;
            names.extend(checks.iter().map(String::as_str));
            step.over = (!checks.is_empty()).then(|| AcceptedOver {
                checks: checks.clone(),
                reason: despite.reason.clone(),
                at: at.clone(),
            });
        }
        let last = moving.steps.iter().rposition(|step| step.commit.is_some());
        // None when the branch has every file already: then there is no commit to write it in.
        if let Some(last) = last {
            let git = self.git(&moving.project_id, &moving.project_top);
            let before = moving.steps[..last].iter().rev();
            let before = before.filter_map(|step| step.commit.as_ref()).next();
            let parents = [
                before.unwrap_or(&moving.head).as_str(),
                moving.steps[last].result.as_str(),
            ];
            let subject = git.subject(&moving.commit).await?;
            let names = Vec::from_iter(names).join(", ");
            let message = format!(
                "{subject}\n\nAccepted over checks that did not pass: {names}\nReason: {}",
                despite.reason
            );
            let commit = git.record(&moving.tree, &parents, &message, None).await?;
            moving.steps[last].commit = Some(commit.clone());
            moving.commit = commit;
        }
        self.inner.store.sign_move(&moving).await?;
        Ok(moving)
    }

    /// Moves the branch, or answers what is in the way. The caller has the repository's lock.
    pub(crate) async fn move_branch(
        &self,
        moving: &Move,
        ctx: &CommandContext,
    ) -> Result<Option<Held>, WorkspacesError> {
        let git = self.git(&moving.project_id, &moving.project_top);
        if let Some(moved) = Self::moved(&git, moving).await? {
            self.let_go(moving).await?;
            return Err(WorkspacesError::PrepareAgain(moved.into()));
        }
        let passage = Self::passage(&git, moving);
        let changes = passage.changes().await?;
        if let Some(reason) = passage.in_the_way(&changes).await? {
            if moving.kind == MoveKind::Apply {
                for work in moving.works() {
                    self.hold(&work, reason.clone()).await?;
                }
            }
            return Ok(Some(reason));
        }
        let new_folders = passage.new_folders(&changes);
        let store = &self.inner.store;
        let mut line_ends = passage.line_ends(&changes).await?;
        if let (MoveKind::Undo, [step]) = (moving.kind, &moving.steps[..]) {
            let applied = store.ends_at_apply(&step.work).await?;
            line_ends.extend(passage.ends_before(&changes, applied).await?);
        }
        store
            .begin_move(moving, ctx, &new_folders, &line_ends)
            .await?;
        self.inner.seam.reached(Step::MoveRecorded).await;
        let said = Self::forward(&git, moving.id.as_str(), &moving.commit).await;
        if said.is_none() {
            self.inner.seam.reached(Step::BranchMoved).await;
        }
        let moving = store.get_move(&moving.id).await?;
        self.conclude(&moving, said).await
    }

    /// Moves a checkout to `commit` for the step `id`, whose row is written. The commit has a
    /// name meanwhile: after a stop it is needed to finish, or to put every file back. Answers
    /// what Git said when it did not move.
    pub(crate) async fn forward(git: &Git, id: &str, commit: &str) -> Option<String> {
        let moved = match git.set_ref(&kept_name(id), commit, None).await {
            Ok(()) => git.fast_forward(commit).await,
            Err(error) => Err(error),
        };
        let said = moved.err()?.to_string();
        // With `merge.verifySignatures` Git takes no commit nobody signed, and no result is.
        if said.contains("GPG signature") {
            return Some(UNSIGNED.into());
        }
        Some(said)
    }

    fn passage<'a>(git: &'a Git, moving: &'a Move) -> Passage<'a> {
        Passage {
            git,
            top: Path::new(&moving.project_top),
            from: &moving.head,
            to: &moving.commit,
        }
    }

    /// The move is over: its commit is in the branch, or nobody goes back to it. A name that
    /// stays does no harm but to show in the person's Git.
    pub(crate) async fn unnamed(git: &Git, name: &str) {
        if let Err(error) = git.forget_ref(name).await {
            tracing::warn!(name, %error, "workspaces.prepared_left");
        }
    }

    /// How the person's branch is not where it was when this was made, or this is gone.
    async fn moved(git: &Git, moving: &Move) -> Result<Option<&'static str>, WorkspacesError> {
        let (branch, head, commit) =
            tokio::join!(git.branch(), git.commit("HEAD"), git.commit(&moving.commit));
        if branch?.as_ref() != Some(&moving.branch) {
            return Ok(Some("another branch is checked out"));
        }
        if head?.as_ref() != Some(&moving.head) {
            return Ok(Some("it does not end at the same commit"));
        }
        Ok(commit?.is_none().then_some(CLEANED))
    }

    /// Settles a move whose row says applying by what the branch holds: done when it holds the
    /// commit, else every file put back and the works waiting again, with the reason.
    pub(crate) async fn conclude(
        &self,
        moving: &Move,
        said: Option<String>,
    ) -> Result<Option<Held>, WorkspacesError> {
        let git = self.git(&moving.project_id, &moving.project_top);
        let holds = match git.commit(&moving.branch).await? {
            Some(tip) => git.reaches(&tip, &moving.commit).await?,
            // The person gave the branch another name, or removed it.
            None => git.reaches("HEAD", &moving.commit).await?,
        };
        if holds {
            let command = moving.command.as_ref().ok_or_else(|| {
                WorkspacesError::Git("a move that began has no command on its row".into())
            })?;
            let store = &self.inner.store;
            if !moving.line_ends.is_empty() {
                let passage = Self::passage(&git, moving);
                let changes = passage.changes().await?;
                passage.end_as_before(&changes, &moving.line_ends).await;
            }
            Self::unnamed(&git, &kept_name(moving.id.as_str())).await;
            store.finish_move(moving, &command.context()).await?;
            // The branch holds the commit now: what was made to prepare it can go, or later.
            let moved = store.get_move(&moving.id).await?;
            if let Err(error) = self.let_go(&moved).await {
                tracing::warn!(prepared = %moving.id, %error, "workspaces.prepared_left");
            }
            return Ok(None);
        }
        let passage = Self::passage(&git, moving);
        let files = passage
            .put_back(&moving.new_folders, &moving.line_ends)
            .await?;
        if !files.is_empty() {
            return Err(WorkspacesError::Unfinished { files });
        }
        let changes = passage.changes().await?;
        let reason = match passage.in_the_way(&changes).await? {
            Some(reason) => reason,
            // Git's own words, always in English here.
            None => match said {
                Some(said) if MERGING.iter().any(|name| said.contains(name)) => Held::MergeUnderWay,
                said => Held::Failed {
                    message: said.unwrap_or_else(|| STOPPED.into()),
                },
            },
        };
        Self::unnamed(&git, &kept_name(moving.id.as_str())).await;
        self.inner.store.take_back_move(moving, &reason).await?;
        if moving.kind == MoveKind::Undo {
            self.let_go(&self.inner.store.get_move(&moving.id).await?)
                .await?;
        }
        Ok(Some(reason))
    }
}
