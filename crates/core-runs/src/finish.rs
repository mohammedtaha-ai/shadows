//! One job: a branch from its last task to the merge. `go_on` does the next step a branch can
//! take by itself and may be asked at any time: after a done mark, a recheck, a repair, the
//! person's word, or a restart. It never forces, and never touches uncommitted work.
use std::path::Path;

use core_db::CommandContext;
use core_plans::{Plan, TaskLabel, TaskParent, WorkflowId};

use crate::git::{Git, Merged};
use crate::model_branch::{BranchAct, Can, MergeHow, PlaceState, PlanBranch};
use crate::notify::NoticeIntent;
use crate::repair::Repair;
use crate::store::places::{Place, PlaceChange};
use crate::{Runs, RunsError};

/// Where the work of a place stands before its merge.
pub(crate) struct Standing {
    pub(crate) plan: Plan,
    /// The tasks of this place not marked done, and how many it has.
    pub(crate) left: Vec<u32>,
    pub(crate) tasks: usize,
    /// An attempt in it may still write.
    pub(crate) busy: bool,
    pub(crate) recheck: Recheck,
}

/// What the plan's last recheck says of the branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Recheck {
    Passed,
    Running,
    /// How many checks do not pass.
    Failed(u32),
}

impl Standing {
    pub(crate) fn finished(&self) -> bool {
        self.left.is_empty() && !self.busy && self.recheck != Recheck::Running
    }

    /// Whether the done tasks may be merged now by the person's word, the others left for a
    /// branch of their own later.
    pub(crate) fn may_go_in_part(&self, place: &Place) -> bool {
        place.anyway
            && !self.left.is_empty()
            && self.left.len() < self.tasks
            && !self.busy
            && self.recheck != Recheck::Running
    }
}

/// How one step ended.
pub(crate) enum Step {
    /// The branch holds this; the next step may be taken.
    Ready,
    /// Something runs, and `go_on` is asked again when it ends.
    Waits,
}

impl Runs {
    /// The newest version of the place's plan that may run, else the one that opened it.
    pub(crate) async fn place_plan(&self, place: &Place) -> Result<Plan, RunsError> {
        let versions = (self.inner.plans.plan(&place.plan()).await).map_err(RunsError::from_plans);
        let newest = (versions?.versions.into_iter())
            .rfind(|version| version.state == core_plans::WorkflowState::Frozen)
            .map(|version| version.workflow_id);
        let opened = || WorkflowId::from_recorded(place.workflow_id.clone());
        self.read_plan(&newest.unwrap_or_else(opened)).await
    }

    /// `place` with the base its branch has now: when the person renamed the base, that is the
    /// branch open in the project's folder, if it holds the commit this one started from.
    pub(crate) async fn with_base(&self, place: &Place) -> Result<Place, RunsError> {
        let git = Git::at(&self.folder(&place.project()).await?);
        if !place.is_open() || git.has_branch(&place.base).await {
            return Ok(place.clone());
        }
        if let Some(open) = git.branch().await
            && open != place.branch
            && (self
                .inner
                .store
                .branch_base(&place.project(), &open)
                .await?)
                .is_none()
            && git.reaches("HEAD", &place.base_sha).await
        {
            tracing::info!(branch = %place.branch, from = %place.base, to = %open, "runs.base_renamed");
            return self
                .inner
                .store
                .change_place(place, PlaceChange::Base(open))
                .await;
        }
        Ok(place.clone())
    }

    /// The commit of the base that brought the branch in, when somebody merged it outside
    /// Shadows; `None` while the branch holds work its base lacks, or none at all.
    pub(crate) async fn already_in(&self, place: &Place) -> Result<Option<String>, RunsError> {
        // A pull request says itself that it was merged.
        if self.inner.store.pull(&place.id).await?.is_some() {
            return Ok(None);
        }
        let git = Git::at(&self.folder(&place.project()).await?);
        let (Some(base), Some(tip)) = (
            git.commit(&self.base_of(place).await?).await,
            git.commit(&place.tip()).await,
        ) else {
            return Ok(None);
        };
        if tip == place.base_sha
            || !git.reaches(&base, &tip).await
            || self.inner.store.committed_in(&place.id).await?.is_empty()
        {
            return Ok(None);
        }
        Ok(Some(git.brought_in(&base, &tip).await.unwrap_or(base)))
    }

    pub(crate) async fn standing(&self, place: &Place) -> Result<Standing, RunsError> {
        let plan = self.place_plan(place).await?;
        let choices = self.inner.store.plan_choices(&plan.plan_id).await?;
        let mine: Vec<u32> = (plan.tasks.iter())
            .map(|task| task.content.number)
            .filter(|task| choices.own_task(*task) == place.task)
            .collect();
        let mut left = Vec::new();
        for progress in self.progress(&plan.id, plan.version).await? {
            if mine.contains(&progress.task) && !progress.done {
                left.push(progress.task);
            }
        }
        let recheck = match self.inner.store.plan_recheck(place).await? {
            None => Recheck::Passed,
            Some((false, _)) => Recheck::Running,
            Some((true, 0)) => Recheck::Passed,
            Some((true, failed)) => Recheck::Failed(failed),
        };
        Ok(Standing {
            tasks: mine.len(),
            left,
            busy: self.inner.store.place_busy(&place.id).await?,
            recheck,
            plan,
        })
    }

    /// Asks every open branch of `project` to take its next step, in the background.
    pub(crate) fn go_on_in(&self, plan: &core_plans::PlanId) {
        let (runs, plan) = (self.clone(), plan.clone());
        tokio::spawn(async move {
            match runs.inner.store.places_of(&plan).await {
                Ok(places) => {
                    for place in places.iter().filter(|place| place.is_open()) {
                        runs.go_on(&place.id).await;
                    }
                }
                Err(error) => tracing::warn!(%plan, %error, "runs.branches_unread"),
            }
        });
    }

    /// Takes the next step of one branch; what stops it is noted on it for the person.
    pub(crate) async fn go_on(&self, id: &str) {
        let lock = self.place_lock(id).await;
        let _one = lock.lock().await;
        let stepped = async {
            let place = self.inner.store.place(id).await?;
            let place = self.with_base(&place).await?;
            Box::pin(self.step(&place)).await
        };
        if let Err(error) = stepped.await {
            tracing::warn!(place = id, %error, "runs.branch_stopped");
            if let Ok(place) = self.inner.store.place(id).await
                && place.is_open()
            {
                let note = Some(error.to_string());
                if let Err(error) = (self.inner.store)
                    .change_place(&place, PlaceChange::Open(note))
                    .await
                {
                    tracing::warn!(place = id, %error, "runs.branch_note_lost");
                }
            }
        }
    }

    pub(crate) async fn place_lock(&self, id: &str) -> std::sync::Arc<tokio::sync::Mutex<()>> {
        (self.inner.stepping.lock().await)
            .entry(id.to_string())
            .or_default()
            .clone()
    }

    async fn step(&self, place: &Place) -> Result<(), RunsError> {
        if !place.is_open() {
            return Ok(());
        }
        let standing = self.standing(place).await?;
        let asked = place.state() == PlaceState::Merging;
        // Merged by hand, or on GitHub: nothing is left to check or to merge. With tasks left
        // the person says so first, since the next one opens a new branch.
        if !standing.busy
            && (standing.finished() || asked)
            && let Some(landed) = self.already_in(place).await?
        {
            return self.end_place(place, Some(landed), None).await;
        }
        if !standing.finished() && !(asked && standing.may_go_in_part(place)) {
            return Ok(());
        }
        if let Some(github) = self.goes_to_github(place).await? {
            return self.step_github(place, &standing, &github).await;
        }
        // What an executor mended, or a merge brought in, is checked before anything else.
        let git = Git::at(&self.folder(&place.project()).await?);
        let tip = git.commit(&place.tip()).await.unwrap_or_default();
        if !asked && !self.verified(place, &tip).await? && self.recheck_branch(place, &tip).await? {
            return Ok(());
        }
        // A note means the last try stopped and somebody must look first.
        let by_itself = place.note.is_none()
            && standing.recheck == Recheck::Passed
            && self.merges_itself(place).await?;
        if !asked && !by_itself {
            return Ok(());
        }
        // A restart while rechecking an automatic merge must not imply human consent.
        self.merge(place).await
    }

    pub(crate) async fn merges_itself(&self, place: &Place) -> Result<bool, RunsError> {
        let choices = self.inner.store.plan_choices(&place.plan()).await?;
        Ok(match choices.auto_merge {
            Some(chosen) => chosen,
            None => self.settings(&place.project()).await?.auto_merge,
        })
    }

    /// Merges the branch into its base on this machine: the base's new commits come in first
    /// and are checked, so what lands is what was checked.
    async fn merge(&self, place: &Place) -> Result<(), RunsError> {
        if let Step::Waits = self.take_in_base(place).await? {
            return Ok(());
        }
        let standing = self.standing(place).await?;
        // "Anyway" with tasks left means without them, never with checks that fail.
        if let Recheck::Failed(count) = standing.recheck
            && !(place.anyway && standing.left.is_empty())
        {
            return Err(RunsError::BranchRefused(format!(
                "Checks that do not pass on the branch: {count}. Have them fixed, or merge it \
                 anyway."
            )));
        }
        let git = Git::at(&self.folder(&place.project()).await?);
        let how = self.settings(&place.project()).await?.merge;
        let failed = RunsError::BranchRefused;
        // Held from here to the end, so the base read below is the one the merge lands on.
        let checking = self.checking_lock(&place.project()).await;
        let held = checking.lock().await;
        let claim = self.claim_all(&place.project()).await;
        // A task left over may have started since the person asked.
        if self.inner.store.place_busy(&place.id).await? {
            return Err(failed("An executor works on the branch.".into()));
        }
        let tip = (git.commit(&place.tip()).await)
            .ok_or_else(|| failed(format!("The branch {} is gone.", place.branch)))?;
        let base = (git.commit(&place.base_ref()).await)
            .ok_or_else(|| failed(format!("The branch {} is gone.", place.base)))?;
        // Another plan's merge or the person moved the base on since it was taken in: a merge now
        // would hold this branch's files alone and undo theirs.
        if !git.reaches(&tip, &base).await {
            drop((claim, held));
            return Box::pin(self.merge(place)).await;
        }
        if place.state() != PlaceState::Merging
            && tip != base
            && let Step::Waits = self
                .check_automatic(place, &git, &base, &tip, false)
                .await?
        {
            return Ok(());
        }
        let title = &standing.plan.title;
        let landed = if tip == base {
            base.clone()
        } else {
            let (message, parents) = match how {
                MergeHow::Merge => (
                    format!("Merge {}: {title}", place.branch),
                    vec![base.as_str(), tip.as_str()],
                ),
                MergeHow::Squash => (
                    format!("{title}\n\n{}", standing.plan.goal.trim()),
                    vec![base.as_str()],
                ),
            };
            git.commit_tree(&tip, &parents, message.trim())
                .await
                .map_err(failed)?
        };
        git.advance(&place.base, &base, &landed)
            .await
            .map_err(|error| {
                failed(format!(
                    "{} could not take the branch in: {error}",
                    place.base
                ))
            })?;
        tracing::info!(branch = %place.branch, base = %place.base, commit = %landed, "runs.merged");
        self.end_place(place, Some(landed), None).await
    }

    /// Brings the base's new commits into the branch and has the plan's checks run on the
    /// result. Conflicts go to an executor.
    pub(crate) async fn take_in_base(&self, place: &Place) -> Result<Step, RunsError> {
        self.on_branch(place).await?;
        let git = Git::at(Path::new(&place.folder));
        let failed = RunsError::BranchRefused;
        if let Some(github) = self.goes_to_github(place).await? {
            github.fetch(&place.base).await.map_err(failed)?;
        }
        let base = self.base_of(place).await?;
        let tip = (git.commit(&base).await)
            .ok_or_else(|| failed(format!("The branch {} is gone.", place.base)))?;
        if !git.reaches("HEAD", &tip).await {
            let checking = self.checking_lock(&place.project()).await;
            let _checking = checking.lock().await;
            let _claim = self.claim_all(&place.project()).await;
            if !git.untouched().await.map_err(failed)? {
                return Err(failed(format!(
                    "{} moved on, and the plan's folder holds uncommitted work, so its commits \
                     cannot come in: {}",
                    place.base, place.folder
                )));
            }
            let message = format!("Merge {} into {}", place.base, place.branch);
            if let Merged::Conflicts(files) = git.merge(&tip, &message).await.map_err(failed)? {
                self.repair(place, Repair::Conflict { files }).await?;
                return Ok(Step::Waits);
            }
        }
        // What the base brought was never checked with this plan's work.
        let head = git.head().await.unwrap_or_default();
        if self.verified(place, &head).await? {
            return Ok(Step::Ready);
        }
        Ok(match self.recheck_branch(place, &head).await? {
            true => Step::Waits,
            false => Step::Ready,
        })
    }

    /// Whether the plan's checks ran on `head` itself.
    async fn verified(&self, place: &Place, head: &str) -> Result<bool, RunsError> {
        let store = &self.inner.store;
        Ok(store.task_commit(place, head).await? || store.rechecked_at(place, head).await?)
    }

    /// The base branch the place merges with: GitHub's, where it goes there.
    pub(crate) async fn base_of(&self, place: &Place) -> Result<String, RunsError> {
        Ok(match self.goes_to_github(place).await? {
            Some(github) => github.base_ref(place),
            None => place.base_ref(),
        })
    }

    /// Does what the person asked of the plan's open branch, or of `task`'s own. The same
    /// command again answers the branch as it stands.
    pub async fn act_on_branch(
        &self,
        command: String,
        workflow: &WorkflowId,
        task: Option<u32>,
        act: BranchAct,
    ) -> Result<PlanBranch, RunsError> {
        let input = serde_json::json!({ "workflow": workflow, "task": task, "act": act });
        let command = CommandContext::user(command, "run.branch", input);
        if self.inner.store.branch_act_done(&command).await? {
            return self.plan_branch(workflow).await;
        }
        let place = self.asked_place(workflow, task).await?;
        {
            let lock = self.place_lock(&place.id).await;
            let _one = lock.lock().await;
            let place = self.inner.store.place(&place.id).await?;
            let place = self.with_base(&place).await?;
            let can = self.can(&place).await?;
            let merging = |anyway| PlaceChange::Merging { anyway };
            let store = &self.inner.store;
            match act {
                BranchAct::Merge => {
                    Self::allowed(can.merge)?;
                    store.change_place(&place, merging(false)).await?;
                }
                BranchAct::MergeAnyway => {
                    Self::allowed(can.merge_anyway)?;
                    store.change_place(&place, merging(true)).await?;
                }
                BranchAct::Update => {
                    Self::allowed(can.update)?;
                    self.take_in_base_soon(place.clone());
                }
                BranchAct::OpenPullRequest => {
                    Self::allowed(can.open_pull_request)?;
                    store.change_place(&place, PlaceChange::Note(None)).await?;
                }
                BranchAct::SendComments => {
                    Self::allowed(can.send_comments)?;
                    self.send_comments(&place).await?;
                }
                BranchAct::Close => {
                    Self::allowed(can.close)?;
                    let _claim = self.claim_all(&place.project()).await;
                    self.end_place(&place, None, None).await?;
                }
            }
            store.record_branch_act(command, &place).await?;
        }
        self.go_on_soon(&place.id);
        self.plan_branch(workflow).await
    }

    /// The plan's own folder, to run its commands in; none when it works in the project's.
    pub async fn plan_folder(
        &self,
        workflow: &WorkflowId,
    ) -> Result<Option<std::path::PathBuf>, RunsError> {
        let plan = self.read_plan(workflow).await?;
        let place = self.inner.store.open_place(&plan.plan_id, 0).await?;
        Ok(place
            .filter(|place| place.worktree.is_some())
            .map(|place| place.folder.into()))
    }

    pub(crate) fn allowed(can: Can) -> Result<(), RunsError> {
        match can.reason {
            Some(reason) if !can.allowed => Err(RunsError::BranchRefused(reason)),
            _ => Ok(()),
        }
    }

    pub(crate) fn go_on_soon(&self, place: &str) {
        let (runs, place) = (self.clone(), place.to_string());
        tokio::spawn(async move { runs.go_on(&place).await });
    }

    pub(crate) fn take_in_base_soon(&self, place: Place) {
        let runs = self.clone();
        tokio::spawn(async move {
            let lock = runs.place_lock(&place.id).await;
            let _one = lock.lock().await;
            let note = match runs.take_in_base(&place).await {
                Ok(_) => None,
                Err(error) => Some(error.to_string()),
            };
            let noted = runs
                .inner
                .store
                .change_place(&place, PlaceChange::Note(note));
            if let Err(error) = noted.await {
                tracing::warn!(place = %place.id, %error, "runs.branch_note_lost");
            }
        });
    }

    /// The open branch of the plan, or of `task` when it has its own.
    pub(crate) async fn asked_place(
        &self,
        workflow: &WorkflowId,
        task: Option<u32>,
    ) -> Result<Place, RunsError> {
        let plan = self.read_plan(workflow).await?;
        (self
            .inner
            .store
            .open_place(&plan.plan_id, task.unwrap_or(0))
            .await?)
            .ok_or_else(|| RunsError::BranchRefused("The plan has no open branch.".into()))
    }

    /// Ends the place: the project's folder goes back to the base branch, the worktree goes,
    /// and a merged branch with it. A folder with uncommitted work stays as it is, named.
    pub(crate) async fn end_place(
        &self,
        place: &Place,
        merged: Option<String>,
        note: Option<String>,
    ) -> Result<(), RunsError> {
        let own = Git::at(&self.folder(&place.project()).await?);
        let folder = Path::new(&place.folder);
        self.inner
            .environment
            .stop_in(&place.project(), folder)
            .await;
        let mut kept = None;
        let there = Git::at(folder);
        let clean = there.untouched().await.unwrap_or(false);
        let left = match &place.worktree {
            // Somebody took the folder away, or put another branch in it.
            Some(top) if !Path::new(top).exists() => own.prune_worktrees().await,
            None if there.branch().await.as_deref() != Some(&place.branch) => Ok(()),
            // The merged base holds the same files, so what is uncommitted here stays as it is;
            // Git refuses where it would not.
            None if merged.is_some() => there.switch(&place.base).await,
            _ if !clean => {
                kept = Some(place.folder.clone());
                Ok(())
            }
            Some(top) => own.remove_worktree(top, &place.branch).await,
            None => there.switch(&place.base).await,
        };
        if let Err(error) = left {
            tracing::warn!(place = %place.id, %error, "runs.folder_kept");
            kept = Some(place.folder.clone());
        }
        if merged.is_some() {
            // Its commits stay readable after a squash, when no branch holds them.
            if let Some(tip) = own.commit(&place.tip()).await {
                let name = format!("refs/shadows/merged/{}", place.id);
                if let Err(error) = own.run(&["update-ref", &name, &tip]).await {
                    tracing::warn!(place = %place.id, %error, "runs.merged_ref_lost");
                } else if kept.is_none()
                    && let Err(error) = own.run(&["branch", "-D", &place.branch]).await
                {
                    tracing::warn!(place = %place.id, %error, "runs.branch_kept");
                }
            }
        }
        let change = match merged {
            Some(sha) => PlaceChange::Merged {
                sha: Some(sha).filter(|sha| !sha.is_empty()),
                kept,
                note,
            },
            None => PlaceChange::Closed { kept },
        };
        let ended = self.inner.store.change_place(place, change).await?;
        if ended.state() == PlaceState::Merged
            && let Err(error) = self.tell_waiting(&ended).await
        {
            tracing::warn!(place = %place.id, %error, "runs.merge_untold");
        }
        Ok(())
    }

    /// Wakes the plan's Planner when tasks of other plans waited for this merge; nobody else
    /// would start them.
    async fn tell_waiting(&self, place: &Place) -> Result<(), RunsError> {
        let plan = self.place_plan(place).await?;
        let choices = self.inner.store.plan_choices(&plan.plan_id).await?;
        let mut waiting = Vec::new();
        for linked in &plan.linked_tasks {
            let needed = linked.incoming
                && linked.link.kind == core_plans::LinkKind::Needs
                && matches!(&linked.link.after, core_plans::TaskParent::Plan { task, .. }
                    if choices.own_task(*task) == place.task);
            if let (true, Some(title)) = (needed, &linked.plan_title) {
                waiting.push(format!("{} of \"{title}\"", TaskLabel(linked.link.task)));
            }
        }
        // A task of this plan with a branch of its own may hold up the rest of the plan too.
        if place.task > 0 && (plan.links.iter()).any(|l| l.after == TaskParent::Local(place.task)) {
            waiting.push(format!("the tasks of \"{}\" after it", plan.title));
        }
        if waiting.is_empty() {
            return Ok(());
        }
        let Some(to) = self.recipient_for(&plan.id).await? else {
            return Ok(());
        };
        let intent = NoticeIntent {
            planner: to.thread,
            body: format!(
                "[Shadows] The branch {} of the plan \"{}\" is merged into {}. These waited for \
                 it: {}. Ask task_ready of their plan and start what it gives.",
                place.branch,
                plan.title,
                place.base,
                waiting.join(", ")
            ),
            model: to.invocation.requested_model,
            mode: to.invocation.requested_mode,
            effort: to.invocation.requested_effort,
            card: serde_json::json!({
                "kind": "branch_merged", "plan_id": plan.plan_id, "workflow_id": plan.id,
                "plan_title": plan.title, "branch": place.branch, "base": place.base,
                "waiting": waiting,
            }),
        };
        let (thread, turn, notice) =
            intent.into_notice(format!("branch-merged-{}", place.id), None);
        (self.inner.turns.queue_notice(thread, turn, notice).await)
            .map(|_| ())
            .map_err(|error| RunsError::Unavailable(error.to_string()))
    }

    /// Takes up every open branch after a restart.
    pub(crate) async fn recover_places(&self) {
        match self.inner.store.open_places(None).await {
            Ok(places) => {
                for place in places {
                    self.go_on(&place.id).await;
                }
            }
            Err(error) => tracing::warn!(%error, "runs.recover_branches_failed"),
        }
    }
}

impl Place {
    /// The branch, by its whole name.
    pub(crate) fn tip(&self) -> String {
        format!("refs/heads/{}", self.branch)
    }

    pub(crate) fn base_ref(&self) -> String {
        format!("refs/heads/{}", self.base)
    }
}
