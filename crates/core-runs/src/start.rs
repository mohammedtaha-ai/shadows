//! One job: starting an attempt — checks, the record, the session and its
//! first turn.
use crate::git::Git;
use crate::model::{AttemptOrigin, AttemptState};
use crate::place::Ground;
use crate::scope::Scope;
use crate::store::NewAttempt;
use crate::{Attempt, Runs, RunsError};
use core_db::CommandContext;
use core_grants::TaskScope;
use core_plans::{FileAction, Plan, TaskContent, WorkflowId};
use core_turns::{BegunBy, SendTurn};

pub(crate) struct Checked {
    pub(crate) plan: Plan,
    pub(crate) content: TaskContent,
    /// Uncommitted files in the task's writes that no save holds.
    pub(crate) left: Vec<String>,
    /// The number of the ended attempt `left` is carried on from.
    pub(crate) left_by: Option<u32>,
    /// The place its attempts are held under; "new" for one still to be opened.
    pub(crate) place: Option<String>,
}

impl Runs {
    pub(crate) fn executor_mode(harness: &str) -> String {
        shadows_agent::policy::executor_mode(harness)
            .expect("the executor harness has a mode")
            .into()
    }

    /// Starts an attempt at `task` of a frozen version, or answers the one a
    /// replay of `command` started, whatever the plan has become since. An
    /// attempt whose session or turn could not start is recorded, so it is
    /// answered `Failed` with its reason, not refused. The attempt's write
    /// saves the task context it receives, its brief; a replay saves none.
    /// Files an earlier attempt of the task left are put back first; when they
    /// cannot be, the Start is refused with `SavedClash`.
    pub async fn start(
        &self,
        command: String,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Attempt, RunsError> {
        self.start_with(command, workflow, version, task, false, BegunBy::Person)
            .await
    }

    /// `start` on the folder as it is, by the person's choice: the files an
    /// earlier attempt left stay in their copy, and no later start asks about
    /// them again.
    pub async fn start_without_saved(
        &self,
        command: String,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Attempt, RunsError> {
        self.start_with(command, workflow, version, task, true, BegunBy::Person)
            .await
    }

    /// `begun_by` is the person for their own Start, and whom the Planner's turn acts for when
    /// the Planner starts the task.
    pub(crate) async fn start_with(
        &self,
        command: String,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        without_saved: bool,
        begun_by: BegunBy,
    ) -> Result<Attempt, RunsError> {
        let mut input = serde_json::json!({
            "workflow": workflow, "version": version, "task": task,
        });
        // Absent from an ordinary Start, so one recorded before the choice existed replays.
        if without_saved {
            input["without_saved"] = serde_json::json!(true);
        }
        let fingerprint = CommandContext::fingerprint("run.start", &input);
        if let Some(first) = self
            .inner
            .store
            .replay(&command, &fingerprint, workflow, version, task)
            .await?
        {
            return Ok(first);
        }
        let Checked {
            plan,
            content,
            left,
            left_by,
            ..
        } = self.checks(workflow, version, task, without_saved).await?;
        let place = self.take_place(&plan, task).await?;
        let folder = match &place {
            Some(place) => place.folder.clone().into(),
            None => self.folder(&plan.project_id).await?,
        };
        // A reported commit already reachable from here is not this attempt's work.
        let start_head = Git::at(&folder).head().await;
        let begun = self
            .inner
            .store
            .begin_attempt(NewAttempt {
                command_id: command,
                fingerprint,
                project: plan.project_id.clone(),
                workflow: workflow.clone(),
                version,
                task,
                writes: content.writes.clone(),
                start_head,
                place: place.as_ref().map(|place| place.id.clone()),
                folder: (place.as_ref())
                    .filter(|place| place.worktree.is_some())
                    .map(|place| place.folder.clone()),
            })
            .await?;
        if begun.replayed {
            return Ok(begun.attempt);
        }
        let attempt = begun.attempt;
        let Some(earlier) = self.restore_saved(&attempt, without_saved).await? else {
            let failed = self.inner.store.get(&attempt.id).await?;
            self.after_abandon(&failed).await;
            return Ok(failed);
        };
        let prompt = self.first_prompt(task, &earlier, &left, left_by, place.as_ref());
        self.run_turn(attempt, prompt, begun_by).await
    }

    /// Opens the attempt's executor session, live, closed or gone after a
    /// restart, sends it `prompt` as one turn and watches the turn. Start and
    /// an addition both end here: one way to run an attempt's turn.
    pub(crate) async fn run_turn(
        &self,
        attempt: Attempt,
        prompt: String,
        begun_by: BegunBy,
    ) -> Result<Attempt, RunsError> {
        // Its project is prepared before an executor spends a token in it.
        if let Err(error) = self.prepare(&attempt).await {
            return self.abandon(attempt, error.to_string()).await;
        }
        let scope = TaskScope {
            workflow: attempt.workflow_id.as_str().to_string(),
            version: attempt.version,
            task: attempt.task,
        };
        if let Err(error) = self
            .inner
            .harness
            .open_executor(
                &attempt.thread_id,
                scope,
                attempt.model.clone(),
                attempt.effort.clone(),
            )
            .await
        {
            return self
                .abandon(attempt, format!("session did not open: {error}"))
                .await;
        }
        // A Stop while the session opened found no turn to stop: send none,
        // and close the session it may have closed before it existed.
        let now = self.inner.store.get(&attempt.id).await?;
        if now.state != AttemptState::Running {
            let (id, thread) = (&attempt.id, &attempt.thread_id);
            let freed = self.release_logged(id, thread).await;
            self.once_free(freed, id, thread, async {}).await;
            return Ok(now);
        }
        let sent = self
            .inner
            .turns
            .send_with_default_effort(
                attempt.thread_id.clone(),
                Self::executor_turn(&attempt, format!("run-{}", attempt.id), prompt),
                begun_by,
            )
            .await;
        let operation = match sent {
            Ok(operation) => operation,
            Err(error) => {
                return self
                    .abandon(attempt, format!("the first turn did not start: {error}"))
                    .await;
            }
        };
        self.inner
            .store
            .set_operation(&attempt.id, &operation)
            .await?;
        // A Stop between that check and this record saw no turn: stop it here.
        if self.inner.store.get(&attempt.id).await?.state != AttemptState::Running
            && let Err(error) = self.inner.turns.stop(&operation).await
        {
            tracing::warn!(attempt = %attempt.id, %error, "runs.late_stop_failed");
        }
        let hold = self.hold(&attempt).await;
        self.watch(
            attempt.id.clone(),
            attempt.thread_id.clone(),
            operation,
            hold,
        );
        self.inner.store.get(&attempt.id).await
    }

    /// One turn of the attempt's executor, with the attempt's own settings.
    pub(crate) fn executor_turn(attempt: &Attempt, command_id: String, prompt: String) -> SendTurn {
        SendTurn {
            command_id,
            prompt,
            attachments: vec![],
            model: attempt.model.clone(),
            mode: Self::executor_mode(&attempt.harness),
            effort: attempt.effort.clone(),
            focus: None,
            plan: None,
            client_tab: None,
        }
    }

    /// The attempt's hold on its project, claiming the paths its `writes`
    /// admit: they are its own work, not changes for the project's Planner.
    /// A path it writes outside them still reaches every hold. Writes that
    /// cannot be read or compiled claim nothing.
    async fn hold(&self, attempt: &Attempt) -> codebase::ActiveHold {
        let code = &self.inner.code;
        // What it writes in a worktree is not in the folder this watches.
        if (self.site_of(attempt).await).is_ok_and(|site| site.separate) {
            return code.hold(&attempt.project_id).await;
        }
        let writes = self.inner.store.writes(&attempt.id).await;
        match writes.ok().and_then(|writes| Scope::new(&writes).ok()) {
            Some(scope) => {
                code.hold_claiming(&attempt.project_id, move |path| scope.admits(path))
                    .await
            }
            None => code.hold(&attempt.project_id).await,
        }
    }

    /// What Start checks before it writes anything, in order: admission's
    /// durable checks in one snapshot (the version, the task and its patterns,
    /// its `needs` marks), then no attempt holding a scope its writes may
    /// meet, then the folder: a git repository with nothing
    /// uncommitted inside the task's `writes`, holding every file the task
    /// requires. Files an earlier attempt left must be free to go back, unless
    /// the start goes on without them. This only reads: a task's page asks it
    /// too. Changes elsewhere in the folder are other tasks' business.
    /// The folder is observed now and not locked; the attempt's write checks
    /// the durable part again.
    pub(crate) async fn checks(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        without_saved: bool,
    ) -> Result<Checked, RunsError> {
        let (plan, content) = self.inner.store.admission(workflow, version, task).await?;
        let matcher = Scope::new(&content.writes).map_err(RunsError::BadScope)?;
        let ground = self.ground(&plan, task).await?;
        let folder = match &ground {
            Ground::Open(folder, _) => folder.clone(),
            Ground::Place(place) => place.folder.clone().into(),
            // The new worktree holds the base branch as it is: nothing uncommitted.
            Ground::New(_) => self.folder(&plan.project_id).await?,
        };
        let git = Git::at(&folder);
        let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
        if let Ground::Place(place) = &ground {
            let now = git.branch().await;
            if now.as_deref() != Some(&place.branch)
                && !git.untouched().await.map_err(RunsError::Unavailable)?
            {
                return Err(RunsError::OffBranch {
                    branch: place.branch.clone(),
                    now: now.unwrap_or_else(|| "no branch".into()),
                });
            }
        }
        // Nothing of the project's own folder is in a worktree still to be made.
        let new_folder = matches!(&ground, Ground::New(planned) if planned.worktree.is_some());
        // Before the folder: files of an attempt that still holds the scope, or whose save
        // waits for a check, are not leftovers of an ended one.
        self.inner
            .store
            .check_held(&NewAttempt {
                command_id: String::new(),
                fingerprint: String::new(),
                project: plan.project_id.clone(),
                workflow: workflow.clone(),
                version,
                task,
                writes: content.writes.clone(),
                start_head: None,
                place: ground.place(),
                folder: None,
            })
            .await?;
        let saved = self.inner.store.newest_save(workflow, task).await?;
        if let Some(save) = saved.as_ref().filter(|_| !without_saved && !new_folder) {
            let (_, files) = self.look_at(&git, save, &matcher).await?;
            if !files.is_empty() {
                return Err(RunsError::SavedClash { files });
            }
        }
        let mut dirty = match new_folder {
            true => Vec::new(),
            false => self.dirty(&git, &prefix, &matcher).await?,
        };
        // A saved path still in the folder is told with its save.
        if let Some(save) = &saved {
            dirty.retain(|path| !save.files.iter().any(|file| file.path == *path));
        }
        let mut left_by = None;
        if !dirty.is_empty() {
            match self.inner.store.last_ended(workflow, task).await? {
                Some(attempt) => left_by = Some(attempt.number),
                None => return Err(RunsError::DirtyScope { paths: dirty }),
            }
        }
        let required = Self::required_inputs(&content);
        if !required.is_empty() {
            let unread = |error: String| RunsError::InputUnavailable(error);
            let missing = if let Ground::New(planned) = &ground {
                let held = git.entries_at(Some(&planned.base_sha), &required).await;
                let held = held.map_err(unread)?;
                (required.iter())
                    .filter(|path| !held.contains_key(*path))
                    .cloned()
                    .collect()
            } else {
                (self.inner.code)
                    .missing_inputs_in(&folder, &required)
                    .await
                    .map_err(|error| unread(error.to_string()))?
            };
            if !missing.is_empty() {
                return Err(RunsError::MissingInput { paths: missing });
            }
        }
        Ok(Checked {
            plan,
            content,
            left: dirty,
            left_by,
            place: ground.place(),
        })
    }

    /// The exact files a task's contract says already exist: those it reads,
    /// modifies or deletes, and the existing code it uses. A file it creates
    /// need not exist, and `reads` patterns are where it may look, not files it
    /// requires. A task without a contract requires none.
    fn required_inputs(content: &TaskContent) -> Vec<String> {
        let Some(contract) = &content.contract else {
            return Vec::new();
        };
        let files = contract
            .files
            .iter()
            .filter(|file| file.action != FileAction::Create)
            .map(|file| file.path.clone());
        let existing = contract.uses.iter().filter_map(|used| match &used.source {
            core_plans::ContractSource::Existing { path, .. } => Some(path.clone()),
            core_plans::ContractSource::Task { .. } => None,
        });
        files.chain(existing).collect()
    }

    /// Holds the next Start after its preflight and before its admission
    /// write: the receiver hears it arrive, the sender lets it go on.
    #[cfg(feature = "test-support")]
    pub fn gate_admission_for_tests(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        self.inner.store.gate()
    }

    /// Every uncommitted path inside the folder that `matcher` admits: the
    /// one read Start's and a report's dirty checks both make.
    pub(crate) async fn dirty(
        &self,
        git: &Git,
        prefix: &str,
        matcher: &Scope,
    ) -> Result<Vec<String>, RunsError> {
        Ok(git
            .changed(prefix)
            .await
            .map_err(RunsError::Unavailable)?
            .into_iter()
            .filter(|path| matcher.admits(path))
            .collect())
    }

    /// The attempt cannot go on: it fails with `reason` and frees its scope.
    /// A follow-up's end is reported through `notify`, as a turn's end is: a
    /// returned check has no caller to hear the answer. A Start's caller is
    /// answered `Failed` itself, so its notice is settled with nothing to send,
    /// or an author's wait would count it pending.
    pub(crate) async fn abandon(
        &self,
        attempt: Attempt,
        reason: String,
    ) -> Result<Attempt, RunsError> {
        self.inner
            .store
            .finish(&attempt.id, AttemptState::Failed, Some(reason))
            .await?;
        let (id, thread) = (&attempt.id, &attempt.thread_id);
        let freed = self.release_logged(id, thread).await;
        let failed = self.inner.store.get(id).await?;
        let (runs, ended) = (self.clone(), failed.clone());
        let then = Box::pin(async move { runs.after_abandon(&ended).await });
        self.once_free(freed, id, thread, then).await;
        Ok(failed)
    }

    async fn after_abandon(&self, failed: &Attempt) {
        if self.is_repair(failed).await.unwrap_or(false) {
            return self.after_repair_logged(failed).await;
        }
        let told = if failed.origin == AttemptOrigin::Start {
            self.inner.store.mark_notice_sent(&failed.id).await
        } else {
            self.notify(failed).await
        };
        if let Err(error) = told {
            tracing::warn!(attempt = %failed.id, %error, "runs.notify_failed");
        }
        self.pump(&failed.thread_id).await;
    }
}
