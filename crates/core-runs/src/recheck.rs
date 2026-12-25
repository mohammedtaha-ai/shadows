//! Rechecking the recorded checks of the project's done tasks: after the done mark that
//! completes a plan, or when the person or a Planner asks.
use crate::checks::{CONTRACT_CHECK, CheckFor, Holder};
use crate::git::Git;
use crate::notify::NoticeIntent;
use crate::place::Ground;
use crate::store::author::AuthorRow;
use crate::store::checks::Finished;
use crate::store::rechecks::{Batch, DoneTasks, ResultRow};
use crate::{
    Attempt, AttemptId, CheckOutcome, CheckResult, LastRecheck, ProjectRecheck, RecheckBegan,
    RecheckFailure, RecheckNotice, Runs, RunsError,
};
use core_db::CommandContext;
use core_grants::GrantId;
use core_plans::{TaskCheck, WorkflowId, WrittenBy};
use core_projects::ProjectId;
use core_threads::ThreadId;
use std::collections::{BTreeMap, HashMap};

/// A check command as a recheck batch runs it: program and arguments, folder, timeout.
type RunKey = (Vec<String>, Option<String>, Option<u32>);

/// Who hears a recheck batch.
enum RecheckTo {
    /// A Planner's thread, through a notice.
    Planner(Box<crate::notify::Recipient>),
    /// An external agent, through a `recheck` report row.
    Author(GrantId),
}

impl Runs {
    /// Starts a recheck of the project of plan version `workflow`, asked for by the person
    /// (`asker` none: its notice goes to that plan's Planner) or by a Planner (its thread hears
    /// the notice). The batch runs in the background as a done mark's does; the same command
    /// answers the same batch.
    pub async fn recheck_project(
        &self,
        command: String,
        workflow: &WorkflowId,
        asker: Option<ThreadId>,
    ) -> Result<ProjectRecheck, RunsError> {
        self.ask_project_recheck(command, workflow, asker, None)
            .await
    }

    /// The one way a recheck is asked for: by the person (both none), a Planner's thread or
    /// an external agent's grant, which the batch keeps as its asker.
    pub(crate) async fn ask_project_recheck(
        &self,
        command: String,
        workflow: &WorkflowId,
        asker: Option<ThreadId>,
        asker_grant: Option<GrantId>,
    ) -> Result<ProjectRecheck, RunsError> {
        let plan = self.read_plan(workflow).await?;
        let plans = self
            .inner
            .plans
            .list(&plan.project_id, true)
            .await
            .map_err(|e| RunsError::Unavailable(e.to_string()))?
            .into_iter()
            .map(|listing| listing.plan_id)
            .collect();
        let input = serde_json::json!({
            "workflow": workflow,
            "asker": asker.as_ref().map(|thread| thread.as_str().to_string()),
            "asker_grant": asker_grant.as_ref().map(|grant| grant.as_str().to_string()),
        });
        let command = CommandContext::user(command, "run.recheck", input);
        let done = DoneTasks {
            plans,
            outside: self.not_in_project(&plan.project_id).await?,
        };
        let (id, fresh) = self
            .inner
            .store
            .ask_recheck(command, plan, done, asker, asker_grant)
            .await?;
        if let Some(batch) = id.clone().filter(|_| fresh) {
            let runs = self.clone();
            tokio::spawn(async move {
                runs.recheck_done(batch).await;
            });
        }
        Ok(ProjectRecheck { recheck_id: id })
    }

    /// The newest recheck batch of the project of plan version `workflow`, with its rows
    /// counted by outcome; none when the project has had no recheck.
    pub async fn last_recheck(
        &self,
        workflow: &WorkflowId,
    ) -> Result<Option<LastRecheck>, RunsError> {
        let plan = self.read_plan(workflow).await?;
        let Some((batch, counts)) = self
            .inner
            .store
            .last_recheck(plan.project_id.as_str())
            .await?
        else {
            return Ok(None);
        };
        let began = match (batch.asked, batch.asker_thread_id) {
            (true, Some(thread_id)) => RecheckBegan::Planner { thread_id },
            (true, None) => RecheckBegan::Person,
            (false, _) => {
                let cause = WorkflowId::from_recorded(batch.cause_workflow_id);
                let plan_title = if &cause == workflow {
                    plan.title
                } else {
                    self.read_plan(&cause).await?.title
                };
                RecheckBegan::Mark {
                    plan_title,
                    version: batch.cause_version,
                    task: batch.cause_task,
                }
            }
        };
        Ok(Some(LastRecheck {
            recheck_id: batch.id,
            began,
            created_at: batch.created_at,
            finished_at: batch.finished_at,
            counts,
        }))
    }

    pub(crate) async fn recheck_done(&self, id: String) {
        if let Err(error) = self.run_recheck(&id).await {
            tracing::warn!(%id, %error, "runs.recheck_failed");
            self.abandon_recheck(&id, &error).await;
        }
    }

    /// A worker that failed still ends its batch, so the plan page and a watcher stop
    /// waiting: its unfinished rows read `not_run` with the error. When even that write
    /// fails the batch stays unfinished for startup recovery, and watchers are released.
    async fn abandon_recheck(&self, id: &str, error: &RunsError) {
        let reason = format!("The recheck stopped: {error}");
        if let Err(error) = self.inner.store.abandon_batch(id, reason).await {
            tracing::warn!(%id, %error, "runs.recheck_abandon_failed");
        }
        self.live_ended(id);
        self.inner.author_reports.notify_waiters();
    }

    async fn run_recheck(&self, id: &str) -> Result<(), RunsError> {
        let batch = self.inner.store.recheck_batch(id).await?;
        if batch.finished_at.is_none() {
            let rows = self.inner.store.recheck_rows(id).await?;
            if let Some(first) = rows.first() {
                let attempt = self
                    .inner
                    .store
                    .get(&AttemptId::from_recorded(first.attempt_id.clone()))
                    .await?;
                let work = CheckFor::Recheck {
                    batch: id,
                    attempt: &attempt,
                };
                let ground = self.ground_of_project(&attempt.project_id).await?;
                self.wait_for_quiet(&work, &ground).await?;
                let lock = self.checking_lock(&attempt.project_id).await;
                let held = lock.lock().await;
                let holding = self.hold_checks(&attempt.project_id, Holder::Recheck);
                self.wait_for_quiet(&work, &ground).await?;
                // A command several tasks share (`go vet ./...`, `npm test`) runs once per
                // batch: its passed or failed result stands for each row that names the
                // same program, folder and timeout while HEAD has not moved. Rerunning a
                // stateful suite back to back can trip the project's own limits.
                let mut ran = HashMap::<RunKey, Finished>::new();
                for row in rows.iter().filter(|row| row.finished_at.is_none()) {
                    let attempt = self
                        .inner
                        .store
                        .get(&AttemptId::from_recorded(row.attempt_id.clone()))
                        .await?;
                    let check: TaskCheck = serde_json::from_str(&row.run_json)?;
                    let key = (check.run.clone(), check.folder.clone(), check.timeout_secs);
                    let head = Git::at(&ground.folder).head().await;
                    let reused = ran.get(&key).filter(|done| done.head == head).cloned();
                    let result = if check.id == CONTRACT_CHECK {
                        self.live_started(id, row.task, &attempt.id, &check.id);
                        self.recheck_contract(id, &attempt, &ground, row.task, &check)
                            .await?
                    } else if let Some(done) = reused {
                        self.inner
                            .store
                            .start_recheck(id, &attempt.id, &check)
                            .await?;
                        self.live_started(id, row.task, &attempt.id, &check.id);
                        done
                    } else {
                        let work = CheckFor::Recheck {
                            batch: id,
                            attempt: &attempt,
                        };
                        let done = self.run_check(&work, &ground, row.task, 0, &check).await?;
                        if matches!(done.outcome, CheckOutcome::Passed | CheckOutcome::Failed) {
                            ran.insert(key, done.clone());
                        }
                        done
                    };
                    let outcome = result.outcome;
                    self.inner
                        .store
                        .finish_recheck(id, &attempt.id, &check.id, result)
                        .await?;
                    self.live_finished(id, outcome);
                }
                drop(holding);
                drop(held);
            }
            self.end_recheck(&batch).await?;
            self.live_ended(id);
        }
        self.deliver_recheck(id).await
    }

    /// The judged attempt's contract, verified again as the folder stands now, under the
    /// recheck's own verdict key.
    async fn recheck_contract(
        &self,
        id: &str,
        attempt: &Attempt,
        ground: &Ground,
        task: u32,
        check: &TaskCheck,
    ) -> Result<Finished, RunsError> {
        self.inner
            .store
            .start_recheck(id, &attempt.id, check)
            .await?;
        let contract = self
            .inner
            .store
            .context(&attempt.id)
            .await?
            .and_then(|(context, _)| context.task.contract)
            .ok_or_else(|| RunsError::Unavailable("the attempt has no contract".into()))?;
        let key = format!("recheck:{}", attempt.id.as_str());
        self.verify_contract(&key, attempt, task, ground, &contract)
            .await
    }

    /// The folders whose results the project's own folder does not hold, so a recheck there
    /// says nothing of the tasks done in them.
    pub(crate) async fn not_in_project(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<String>, RunsError> {
        let works = self.inner.workspaces.list(project).await?.into_iter();
        let outside = works.filter(|work| !Self::applied(work));
        Ok(outside.map(|work| work.id.to_string()).collect())
    }

    async fn end_recheck(&self, batch: &Batch) -> Result<(), RunsError> {
        let rows = self.inner.store.recheck_rows(&batch.id).await?;
        // Rows come in plan version, task and check order; each attempt's failures stay together.
        let mut failed = Vec::<RecheckFailure>::new();
        let mut plans = BTreeMap::<String, core_plans::Plan>::new();
        let mut lines = Vec::new();
        // A `contract` row that could not run is recorded and never told.
        let failing: Vec<_> = rows
            .iter()
            .filter(|row| {
                row.outcome.as_deref() != Some("passed")
                    && !(row.check_id == CONTRACT_CHECK
                        && row.outcome.as_deref() == Some("not_run"))
            })
            .collect();
        for row in failing.iter().copied() {
            // Every check runs and is recorded; a failure already told stays untold until
            // the check has passed in between.
            if self.inner.store.failed_before(&batch.id, row).await? {
                continue;
            }
            if !plans.contains_key(&row.workflow_id) {
                let plan = self
                    .read_plan(&WorkflowId::from_recorded(row.workflow_id.clone()))
                    .await?;
                plans.insert(row.workflow_id.clone(), plan);
            }
            let plan = &plans[&row.workflow_id];
            let check = Self::recheck_result(row)?;
            let output = check.output.as_deref().unwrap_or_default();
            lines.push(format!(
                "Plan \"{}\" version {}: {}\n{}",
                plan.title,
                row.version,
                Self::check_line(&check, 0, "the executor"),
                Self::output_excerpt(&row.check_id, output)
            ));
            let check = Self::card_check(check);
            if failed
                .last()
                .is_none_or(|last| last.attempt_id.as_str() != row.attempt_id)
            {
                let title = plan
                    .tasks
                    .iter()
                    .find(|task| task.content.number == row.task)
                    .map(|task| task.content.title.clone())
                    .unwrap_or_else(|| format!("{}", core_plans::TaskLabel(row.task)));
                failed.push(RecheckFailure {
                    workflow_id: plan.id.clone(),
                    version: row.version,
                    task: row.task,
                    title,
                    attempt_id: AttemptId::from_recorded(row.attempt_id.clone()),
                    checks: Vec::new(),
                });
            }
            failed.last_mut().unwrap().checks.push(check);
        }
        // A batch tells a new failure; an asked one also tells its asker that every check
        // passed, since nothing else would answer it.
        let all_passed = batch.asked && failing.is_empty();
        // The batch ends whoever can be told: a Planner that cannot be told yet (no turn whose
        // settings a notice takes) is told nothing, as a plan with no Planner is, and the
        // failing rows stay readable on the plan page.
        let recipient = if failed.is_empty() && !all_passed {
            None
        } else {
            self.recheck_recipient(batch).await.unwrap_or_else(|error| {
                tracing::warn!(id=%batch.id, %error, "runs.recheck_untold");
                None
            })
        };
        let notice = if failed.is_empty() && !all_passed {
            None
        } else if let Some(recipient) = recipient {
            let asker = batch.asker_thread_id.is_some() || batch.asker_grant_id.is_some();
            let why = match (batch.asked, asker) {
                (false, _) => format!(
                    "After {} of version {} was marked done and completed its plan",
                    core_plans::TaskLabel(batch.cause_task),
                    batch.cause_version
                ),
                (true, true) => "As you asked".to_string(),
                (true, false) => "As the person asked".to_string(),
            };
            let body = if all_passed {
                // What proved nothing is not a pass; say what it was.
                let unchecked = rows
                    .iter()
                    .filter(|row| row.outcome.as_deref() != Some("passed"))
                    .count();
                let mut idle = Vec::new();
                for row in rows.iter().filter(|row| row.check_id != CONTRACT_CHECK) {
                    let check = Self::recheck_result(row)?;
                    if check.proved_nothing == Some(true) {
                        idle.push(format!(
                            "{} {}",
                            core_plans::TaskLabel(row.task),
                            row.check_id
                        ));
                    }
                }
                let mut passed = match (unchecked, idle.is_empty()) {
                    (0, true) => "Every check passed.".to_string(),
                    _ => "No check failed.".to_string(),
                };
                if unchecked > 0 {
                    passed.push_str(&format!(
                        " The contract check of {unchecked} task(s) could not run."
                    ));
                }
                if !idle.is_empty() {
                    passed.push_str(&format!(
                        " These ended well and ran no test: {}.",
                        idle.join(", ")
                    ));
                }
                format!(
                    "[Shadows] {why}, Shadows reran the checks of the project's done tasks. \
                    {passed}"
                )
            } else {
                format!(
                    "[Shadows] {why}, Shadows reran the checks of the project's done tasks. \
                    These no longer pass:\n{}\nTheir done marks stand. Read the change with \
                    task_diff, then amend or plan a correction.",
                    lines.join("\n")
                )
            };
            let recipient = match recipient {
                RecheckTo::Planner(recipient) => *recipient,
                RecheckTo::Author(grant) => {
                    let row = AuthorRow {
                        kind: "recheck",
                        source_id: batch.id.clone(),
                        attempt: None,
                        project_id: batch.project_id.clone(),
                        grant_id: grant.as_str().to_string(),
                        workflow_id: Some(batch.cause_workflow_id.clone()),
                        task: None,
                        body,
                    };
                    self.inner.store.keep_recheck_report(row, &batch.id).await?;
                    self.inner.author_reports.notify_waiters();
                    return Ok(());
                }
            };
            let card = RecheckNotice {
                plan_id: recipient.plan.plan_id,
                cause_workflow_id: WorkflowId::from_recorded(batch.cause_workflow_id.clone()),
                cause_version: batch.cause_version,
                cause_task: batch.cause_task,
                recheck_id: batch.id.clone(),
                failed,
            };
            let intent = NoticeIntent {
                planner: recipient.thread,
                body,
                model: recipient.invocation.requested_model,
                mode: recipient.invocation.requested_mode,
                effort: recipient.invocation.requested_effort,
                card: serde_json::to_value(card)?,
                waits: false,
            };
            Some(serde_json::to_string(&intent)?)
        } else {
            tracing::warn!(id=%batch.id, "runs.recheck_no_planner");
            None
        };
        self.inner.store.finish_batch(&batch.id, notice).await?;
        // An author's wait held by this batch now has nothing to wait for.
        self.inner.author_reports.notify_waiters();
        Ok(())
    }

    /// The external agent that hears `batch`: its asking grant, else, when no Planner asked,
    /// the grant that wrote the cause plan version.
    pub(crate) async fn recheck_author(&self, batch: &Batch) -> Result<Option<GrantId>, RunsError> {
        if let Some(grant) = &batch.asker_grant_id {
            return Ok(Some(GrantId::from_recorded(grant.clone())));
        }
        if batch.asker_thread_id.is_some() {
            return Ok(None);
        }
        let workflow = WorkflowId::from_recorded(batch.cause_workflow_id.clone());
        let plan = match self.read_plan(&workflow).await {
            Ok(plan) => plan,
            Err(RunsError::NotFound) => return Ok(None),
            Err(error) => return Err(error),
        };
        Ok(match plan.written_by {
            WrittenBy::External { grant_id } => Some(grant_id),
            _ => None,
        })
    }

    /// Who hears a batch: an external agent (`recheck_author`), else the asking Planner's
    /// thread, else the cause plan's Planner.
    async fn recheck_recipient(&self, batch: &Batch) -> Result<Option<RecheckTo>, RunsError> {
        if let Some(grant) = self.recheck_author(batch).await? {
            return Ok(Some(RecheckTo::Author(grant)));
        }
        let workflow = WorkflowId::from_recorded(batch.cause_workflow_id.clone());
        let Some(thread) = &batch.asker_thread_id else {
            return Ok(self
                .recipient_for(&workflow)
                .await?
                .map(|r| RecheckTo::Planner(Box::new(r))));
        };
        let thread = ThreadId::from_recorded(thread.clone());
        let plan = self.read_plan(&workflow).await?;
        let invocation = self.last_invocation(&thread).await.ok_or_else(|| {
            RunsError::Unavailable("the Planner has no turn whose settings a notice takes".into())
        })?;
        Ok(Some(RecheckTo::Planner(Box::new(
            crate::notify::Recipient {
                plan,
                thread,
                invocation,
            },
        ))))
    }

    pub(crate) fn recheck_result(row: &ResultRow) -> Result<CheckResult, RunsError> {
        let check: TaskCheck = serde_json::from_str(&row.run_json)?;
        let outcome = CheckOutcome::read(row.outcome.clone())?;
        Ok(CheckResult {
            for_task: row.task,
            id: row.check_id.clone(),
            by_shadows: row.check_id == CONTRACT_CHECK,
            run: check.run,
            folder: check.folder,
            reported: None,
            reported_note: None,
            outcome,
            proved_nothing: Self::proved_nothing(&row.check_id, outcome, row.proved_nothing),
            matches: None,
            exit_code: row.exit_code,
            head_before: row.head.clone(),
            head_after: row.head.clone(),
            checked_commit: None,
            output: row.output.clone(),
            truncated: row.truncated,
            started_at: row.started_at.clone(),
            finished_at: row.finished_at.clone(),
            basis: crate::Basis::read(row.basis_json.clone())?,
            witness: None,
        })
    }

    async fn deliver_recheck(&self, id: &str) -> Result<(), RunsError> {
        let batch = self.inner.store.recheck_batch(id).await?;
        if batch.notice_sent_at.is_some() {
            return Ok(());
        }
        if let Some(json) = batch.notice_json {
            let intent: NoticeIntent = serde_json::from_str(&json)?;
            let (thread, turn, notice) = intent.into_notice(format!("recheck-{id}"), None);
            self.inner
                .turns
                .queue_notice(thread, turn, notice)
                .await
                .map_err(|error| RunsError::Unavailable(error.to_string()))?;
            self.inner.store.recheck_sent(id).await?;
        }
        Ok(())
    }

    /// A batch a restart cut short runs its unfinished rows now, keeping the finished ones,
    /// then ends and delivers as it would have; a finished batch only delivers its notice.
    pub(crate) async fn recover_rechecks(&self, ids: Vec<String>) {
        for id in ids {
            if let Err(error) = self.run_recheck(&id).await {
                tracing::warn!(%id, %error, "runs.recheck_recovery_failed");
                self.abandon_recheck(&id, &error).await;
            }
        }
    }
}
