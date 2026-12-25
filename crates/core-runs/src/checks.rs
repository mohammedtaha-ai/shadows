//! Confirming an attempt's command checks on the shared project folder.
use crate::CheckedCommit;
use crate::basis::Basis;
use crate::git::Git;
use crate::no_test::Runner;
use crate::place::Ground;
use crate::recheck_live::LiveRow;
use crate::scope::Scope;
use crate::shown::Shown;
use crate::store::{Continued, checks::Finished};
use crate::witness::Trial;
use crate::{Attempt, AttemptId, AttemptOrigin, CheckOutcome, CheckResult, Runs, RunsError};
use crate::{AttemptChecks, Confirmation, ConfirmationState, ConfirmationWait, WaitKind};
use code_record::VerdictOutcome;
use core_db::Storage;
use core_plans::{FileAction, Plan, TaskCheck, TaskContract};
use core_projects::ProjectId;
use core_threads::ThreadId;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt};

/// How long a check's claim on the project's changes outlives the check: longer than
/// the project watcher's pause before it reports a batch.
pub(crate) const CHECK_CLAIM_AFTER: std::time::Duration = std::time::Duration::from_secs(3);

pub(crate) const OUTPUT_LIMIT: usize = 65_536;

/// The id of the check Shadows runs itself: the contract's symbols, by name.
/// Plans refuses a task check with this id.
pub(crate) const CONTRACT_CHECK: &str = "contract";

impl Runs {
    /// Scope alone can identify a current reservation. After release, only the recorded
    /// leftovers with identical folder and index contents explain the dirty path.
    async fn leftover_reason(
        &self,
        work: &CheckFor<'_>,
        git: &Git,
        own: &Scope,
        paths: &[String],
    ) -> Result<String, RunsError> {
        use crate::SavedState;
        use crate::store::saved::SavedEntry;
        let mut lines = Vec::new();
        let (local, mut pending): (Vec<_>, Vec<_>) =
            paths.iter().cloned().partition(|p| own.admits(p));
        if !local.is_empty() {
            lines.push(format!(
                "uncommitted changes inside task writes: {}",
                local.join(", ")
            ));
        }
        if pending.is_empty() {
            return Ok(lines.join("\n"));
        }
        for row in self.inner.store.check_scopes(work.project()).await? {
            if pending.is_empty() {
                break;
            }
            let writes: Vec<String> = serde_json::from_str(&row.writes_json)?;
            let scope = Scope::new(&writes).map_err(RunsError::BadScope)?;
            let (mut found, rest): (Vec<_>, Vec<_>) =
                pending.into_iter().partition(|p| scope.admits(p));
            pending = rest;
            if found.is_empty() {
                continue;
            }
            if !row.held {
                // An ended attempt that recorded nothing here says nothing of an older one.
                let entries: Vec<SavedEntry> = match &row.files_json {
                    Some(json) => serde_json::from_str(json)?,
                    None => Vec::new(),
                };
                let mut now = git.standing(&found).await.unwrap_or_default().into_iter();
                let (known, other): (Vec<_>, Vec<_>) = found.into_iter().partition(|path| {
                    let standing = now.next();
                    entries.iter().any(|file| {
                        file.path == *path
                            && matches!(file.state, SavedState::Left | SavedState::Failed)
                            && Some(&file.standing) == standing.as_ref()
                    })
                });
                found = known;
                pending.extend(other);
            }
            if found.is_empty() {
                continue;
            }
            let workflow = core_plans::WorkflowId::from_recorded(row.workflow_id);
            let title = self
                .read_plan(&workflow)
                .await
                .map(|p| p.title)
                .unwrap_or_else(|_| workflow.to_string());
            let verb = if row.held { "has" } else { "left" };
            let label = if found.len() == 1 { "file" } else { "files" };
            lines.push(format!(
                "{} ({title}, attempt {}, {}) {verb} {} uncommitted {label}: {}.",
                core_plans::TaskLabel(row.task),
                row.number,
                row.state,
                found.len(),
                found.join(", ")
            ));
        }
        if !pending.is_empty() {
            lines.push(format!(
                "{} changed; the source is unknown.",
                pending.join(", ")
            ));
        }
        lines.push(format!(
            "{}'s check did not run.",
            core_plans::TaskLabel(work.task())
        ));
        Ok(lines.join("\n"))
    }

    /// The project's checking lock: Shadows runs one check at a time in a folder, and a
    /// restart clears a check's unfinished result only while none runs.
    pub(crate) async fn checking_lock(
        &self,
        project: &ProjectId,
    ) -> std::sync::Arc<tokio::sync::Mutex<()>> {
        self.inner
            .checking
            .lock()
            .await
            .entry(project.clone())
            .or_insert_with(|| std::sync::Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }

    /// The check outcome a contract verdict is stored as.
    pub(crate) fn contract_outcome(outcome: VerdictOutcome) -> CheckOutcome {
        match outcome {
            VerdictOutcome::Passed => CheckOutcome::Passed,
            VerdictOutcome::Failed => CheckOutcome::Failed,
            VerdictOutcome::NotRun => CheckOutcome::NotRun,
        }
    }

    /// Whether `contract` gets a `contract` check: at least one promised symbol in a file the
    /// task creates or modifies.
    pub(crate) fn contract_due(contract: &TaskContract) -> bool {
        contract.symbols.iter().any(|symbol| {
            contract.files.iter().any(|file| {
                file.path == symbol.path
                    && matches!(file.action, FileAction::Create | FileAction::Modify)
            })
        })
    }

    /// Whether check `id`, ended with `outcome`, judged nothing: a command that ended well and
    /// ran no test (`stored`, read from its output when it ended), or a `contract` check that
    /// could not run. None while it has not ended, and for a command that passed before
    /// Shadows looked.
    pub(crate) fn proved_nothing(
        id: &str,
        outcome: Option<CheckOutcome>,
        stored: Option<bool>,
    ) -> Option<bool> {
        match outcome? {
            CheckOutcome::NotRun if id == CONTRACT_CHECK => Some(true),
            CheckOutcome::Passed if id != CONTRACT_CHECK => stored,
            _ => Some(false),
        }
    }

    /// 4,000 characters of check `id`'s output, as a prompt carries it. A command's error comes
    /// last, so its output keeps the end; the contract check lists the missing symbols first,
    /// so its output keeps the start.
    pub(crate) fn output_excerpt(id: &str, output: &str) -> String {
        if id == CONTRACT_CHECK {
            return output.chars().take(4000).collect();
        }
        let skip = output.chars().count().saturating_sub(4000);
        output.chars().skip(skip).collect()
    }
}

/// What a command check is run for.
pub(crate) enum CheckFor<'a> {
    /// A committed attempt's confirmation.
    Attempt(&'a Attempt),
    /// A row of recheck batch `batch`, on the attempt its done mark judged.
    Recheck {
        batch: &'a str,
        attempt: &'a Attempt,
    },
    /// A check a divided task kept, once its parts are done.
    Closing { plan: &'a Plan, task: u32 },
    /// An accepted result combined with others before it enters the person's branch. Nothing is
    /// recorded: whoever combined them gets the answer.
    Combined(&'a Attempt),
}

impl CheckFor<'_> {
    fn project(&self) -> &ProjectId {
        match self {
            Self::Attempt(attempt) | Self::Recheck { attempt, .. } | Self::Combined(attempt) => {
                &attempt.project_id
            }
            Self::Closing { plan, .. } => &plan.project_id,
        }
    }

    fn task(&self) -> u32 {
        match self {
            Self::Attempt(attempt) | Self::Recheck { attempt, .. } | Self::Combined(attempt) => {
                attempt.task
            }
            Self::Closing { task, .. } => *task,
        }
    }
}

/// One check of an attempt on a folder that is not its own, and what it came to.
pub(crate) struct Ran {
    /// The task the check belongs to: the attempt's own, or one it uses.
    pub(crate) task: u32,
    pub(crate) check: TaskCheck,
    pub(crate) result: Finished,
}

/// Where a confirmation in progress stands, as only this process knows it.
#[derive(Clone, Copy)]
pub(crate) enum Live {
    /// Waiting for the project to be quiet; the task whose executor was busy at the last look.
    Quiet(Option<u32>),
    /// Waiting for the project's checking lock.
    Lock,
    /// Running its checks under the lock.
    Running,
}

/// Who holds a project's checking lock.
#[derive(Clone, Copy)]
pub(crate) enum Holder {
    Task(u32),
    Recheck,
}

/// Removes its attempt's live entry when the confirmation returns, by any path.
struct Confirming<'a> {
    runs: &'a Runs,
    attempt: AttemptId,
}

impl Drop for Confirming<'_> {
    fn drop(&mut self) {
        self.runs.live_map().remove(&self.attempt);
    }
}

/// Names its project's lock holder until the lock is released.
pub(crate) struct Holding<'a> {
    runs: &'a Runs,
    project: ProjectId,
}

impl Drop for Holding<'_> {
    fn drop(&mut self) {
        self.runs.holders().remove(&self.project);
    }
}

/// How a refusal or a note spells the HEADs some finished checks ran at.
pub(crate) struct HeadLine;

impl HeadLine {
    fn short(head: &str) -> &str {
        head.get(..7).unwrap_or(head)
    }

    /// The one HEAD every row ran at and left unmoved; none for no row, several, or a move.
    pub(crate) fn single<'a>(
        rows: impl IntoIterator<Item = (Option<&'a str>, Option<&'a str>)>,
    ) -> Option<String> {
        let mut one: Option<&str> = None;
        for (before, after) in rows {
            let (Some(before), Some(after)) = (before, after) else {
                return None;
            };
            if before != after || one.is_some_and(|h| h != before) {
                return None;
            }
            one = Some(before);
        }
        one.map(str::to_string)
    }

    /// `at <short sha>`, `at several HEADs`, or `at an unknown HEAD` when no row finished.
    pub(crate) fn of<'a>(
        rows: impl IntoIterator<Item = (Option<&'a str>, Option<&'a str>)> + Clone,
    ) -> String {
        if rows.clone().into_iter().next().is_none() {
            return "at an unknown HEAD".into();
        }
        match Self::single(rows) {
            Some(head) => format!("at {}", Self::short(&head)),
            None => "at several HEADs".into(),
        }
    }

    /// ` (<before> → <after>)`, short shas, for a row whose HEAD moved during its run, else empty.
    pub(crate) fn moved(before: Option<&str>, after: Option<&str>) -> String {
        match (before, after) {
            (Some(before), Some(after)) if before != after => {
                format!(" ({} → {})", Self::short(before), Self::short(after))
            }
            _ => String::new(),
        }
    }
}

impl Runs {
    fn live_map(&self) -> std::sync::MutexGuard<'_, std::collections::HashMap<AttemptId, Live>> {
        self.inner
            .confirming
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn holders(&self) -> std::sync::MutexGuard<'_, std::collections::HashMap<ProjectId, Holder>> {
        self.inner
            .check_holders
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Names `holder` as the project's lock holder; call right after taking the lock, and
    /// drop the answer right before releasing it.
    pub(crate) fn hold_checks(&self, project: &ProjectId, holder: Holder) -> Holding<'_> {
        self.holders().insert(project.clone(), holder);
        Holding {
            runs: self,
            project: project.clone(),
        }
    }

    /// Moves a confirmation in progress to `live`; an attempt not being confirmed is left out.
    fn set_live(&self, attempt: &AttemptId, live: Live) {
        if let Some(entry) = self.live_map().get_mut(attempt) {
            *entry = live;
        }
    }
}

impl Runs {
    pub async fn check_results(&self, id: &AttemptId) -> Result<Vec<CheckResult>, RunsError> {
        self.inner.store.get(id).await?;
        self.inner.store.check_results(id).await
    }

    /// The attempt's check rows and where its confirmation stands.
    pub async fn attempt_checks(&self, id: &AttemptId) -> Result<AttemptChecks, RunsError> {
        let attempt = self.inner.store.get(id).await?;
        self.attempt_checks_of(&attempt).await
    }

    pub(crate) async fn attempt_checks_of(
        &self,
        attempt: &Attempt,
    ) -> Result<AttemptChecks, RunsError> {
        let checks = self.inner.store.check_results(&attempt.id).await?;
        let mut due: BTreeSet<(u32, String)> = self
            .inner
            .store
            .check_specs(&attempt.id)
            .await?
            .into_iter()
            .map(|(task, _, check)| (task, check.id))
            .collect();
        if self.due_contract(attempt).await?.is_some() {
            due.insert((attempt.task, CONTRACT_CHECK.into()));
        }
        due.extend(checks.iter().map(|row| (row.for_task, row.id.clone())));
        let confirmation = self.confirmation_of(attempt, &due, &checks);
        Ok(AttemptChecks {
            confirmation,
            checks,
        })
    }

    /// Finished results first, so a read after the last finish is final whatever the live
    /// map still says; then the live map; else waiting for no one Shadows can name.
    fn confirmation_of(
        &self,
        attempt: &Attempt,
        due: &BTreeSet<(u32, String)>,
        rows: &[CheckResult],
    ) -> Confirmation {
        let at = |state, waiting_for, head| Confirmation {
            state,
            waiting_for,
            head,
            checked_commit: None,
        };
        if due.is_empty() {
            return at(ConfirmationState::None, None, None);
        }
        let finished: Vec<&CheckResult> = due
            .iter()
            .filter_map(|(task, id)| {
                rows.iter()
                    .find(|row| row.for_task == *task && row.id == *id && row.finished_at.is_some())
            })
            .collect();
        if finished.len() == due.len() {
            let head = HeadLine::single(
                finished
                    .iter()
                    .map(|row| (row.head_before.as_deref(), row.head_after.as_deref())),
            );
            let ended = finished.iter();
            let state = ConfirmationState::of(
                ended.map(|row| (row.outcome, row.proved_nothing == Some(true))),
            );
            return Confirmation {
                checked_commit: Self::checked_commit(&finished),
                ..at(state, None, head)
            };
        }
        let live = self.live_map().get(&attempt.id).copied();
        let wait = |kind, task| Some(ConfirmationWait { kind, task });
        match live {
            Some(Live::Running) => at(ConfirmationState::Running, None, None),
            Some(Live::Quiet(task)) => at(
                ConfirmationState::Waiting,
                wait(WaitKind::Executor, task),
                None,
            ),
            Some(Live::Lock) => {
                let holder = self.holders().get(&attempt.project_id).copied();
                let waiting_for = match holder {
                    Some(Holder::Task(task)) => wait(WaitKind::Check, Some(task)),
                    Some(Holder::Recheck) => wait(WaitKind::Recheck, None),
                    None => wait(WaitKind::Check, None),
                };
                at(ConfirmationState::Waiting, waiting_for, None)
            }
            None => at(ConfirmationState::Waiting, None, None),
        }
    }

    /// The reported commit only when every row ran at it; none when one does not say.
    fn checked_commit(rows: &[&CheckResult]) -> Option<CheckedCommit> {
        let mut all = Some(CheckedCommit::Same);
        for row in rows {
            match row.checked_commit {
                Some(CheckedCommit::Another) => return Some(CheckedCommit::Another),
                Some(CheckedCommit::Same) => {}
                None => all = None,
            }
        }
        all.filter(|_| !rows.is_empty())
    }

    /// Confirms one attempt now, as its turn's end would, and answers its error.
    #[cfg(feature = "test-support")]
    pub async fn confirm_for_test(&self, id: &AttemptId) -> Result<(), RunsError> {
        let attempt = self.inner.store.get(id).await?;
        self.confirm_attempt(&attempt).await
    }

    pub(crate) async fn confirm(&self, attempt: &Attempt) {
        if let Err(error) = self.confirm_attempt(attempt).await {
            tracing::warn!(attempt=%attempt.id, %error, "runs.confirm_failed");
        }
    }

    /// The executor threads whose turns can change the files `work` is checked on: every one
    /// that shares the project's folder, only its own in a folder of its own, and none in one
    /// made for the check. With `ended`, those of past attempts too.
    async fn writers_on(
        &self,
        work: &CheckFor<'_>,
        ground: &Ground,
        ended: bool,
    ) -> Result<Vec<ThreadId>, RunsError> {
        match work {
            _ if ground.shared && ended => self.inner.store.executor_threads(work.project()).await,
            _ if ground.shared => self.inner.store.quiet_threads(work.project()).await,
            CheckFor::Attempt(attempt) => Ok(vec![attempt.thread_id.clone()]),
            _ => Ok(Vec::new()),
        }
    }

    pub(crate) async fn wait_for_quiet(
        &self,
        work: &CheckFor<'_>,
        ground: &Ground,
    ) -> Result<(), RunsError> {
        // Named on each pass, so a read names the executor busy now.
        while let Some(task) = self.executor_busy(work, ground).await? {
            if let CheckFor::Attempt(attempt) = work {
                self.set_live(&attempt.id, Live::Quiet(task));
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        Ok(())
    }

    /// The task, when it is known, of an executor whose turn can change the checked files now.
    async fn executor_busy(
        &self,
        work: &CheckFor<'_>,
        ground: &Ground,
    ) -> Result<Option<Option<u32>>, RunsError> {
        for thread in self.writers_on(work, ground, false).await? {
            // The owner's one-row check, not the thread's whole history.
            if self.inner.operations.thread_is_busy(&thread).await? {
                return Ok(Some(self.inner.store.task_of_thread(&thread).await?));
            }
        }
        Ok(None)
    }

    async fn overlapped(
        &self,
        work: &CheckFor<'_>,
        ground: &Ground,
        start: &str,
        end: &str,
    ) -> Result<bool, RunsError> {
        for thread in self.writers_on(work, ground, true).await? {
            let operations = self
                .inner
                .turns
                .operations(&thread)
                .await
                .map_err(|e| RunsError::Unavailable(e.to_string()))?;
            for op in &operations {
                let (started, finished) = (op.started_at.as_deref(), op.finished_at.as_deref());
                if Self::ran_during(start, end, started, finished)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Whether a turn that started at `started` and finished at `finished` (either still
    /// open when absent) shared any instant with the check from `start` to `end`. Times are
    /// compared as instants: rows written before the fixed width trim their fraction.
    fn ran_during(
        start: &str,
        end: &str,
        started: Option<&str>,
        finished: Option<&str>,
    ) -> Result<bool, RunsError> {
        let at = |text: &str| Storage::instant(text).map_err(RunsError::from);
        let began_before_end = match started {
            Some(started) => at(started)? < at(end)?,
            None => true,
        };
        let ended_after_start = match finished {
            Some(finished) => at(finished)? > at(start)?,
            None => true,
        };
        Ok(began_before_end && ended_after_start)
    }

    async fn confirm_attempt(&self, attempt: &Attempt) -> Result<(), RunsError> {
        if self.inner.store.continued(&attempt.id).await? {
            return Ok(());
        }
        self.live_map()
            .insert(attempt.id.clone(), Live::Quiet(None));
        let _confirming = Confirming {
            runs: self,
            attempt: attempt.id.clone(),
        };
        let contract = self.due_contract(attempt).await?;
        let checks = self.inner.store.check_specs(&attempt.id).await?;
        let recorded = self.inner.store.check_results(&attempt.id).await?;
        let finished = |task: u32, id: &str| {
            recorded
                .iter()
                .any(|row| row.for_task == task && row.id == id && row.finished_at.is_some())
        };
        let contract_done = contract.is_none() || finished(attempt.task, CONTRACT_CHECK);
        if contract_done
            && checks
                .iter()
                .all(|(task, _, check)| finished(*task, &check.id))
        {
            return self.after_checks(attempt).await;
        }
        let work = CheckFor::Attempt(attempt);
        let ground = match self.ground_of(attempt).await {
            Ok(ground) => ground,
            // Nothing can be checked in a folder that is gone, and the judge is told all the same.
            Err(RunsError::Workspace(error)) => {
                tracing::warn!(attempt = %attempt.id, %error, "runs.checks_have_no_folder");
                self.notify(attempt).await?;
                return self.inner.store.mark_notice_sent(&attempt.id).await;
            }
            Err(error) => return Err(error),
        };
        self.wait_for_quiet(&work, &ground).await?;
        self.set_live(&attempt.id, Live::Lock);
        let lock = self.checking_lock(&attempt.project_id).await;
        let held = lock.lock().await;
        let holding = self.hold_checks(&attempt.project_id, Holder::Task(attempt.task));
        self.wait_for_quiet(&work, &ground).await?;
        self.set_live(&attempt.id, Live::Running);
        for (task, ordinal, check) in checks {
            let start = Instant::now();
            let mut result = self
                .run_check(&work, &ground, task, ordinal, &check)
                .await?;
            self.try_without(
                attempt,
                &ground,
                (task, &check),
                &mut result,
                start.elapsed(),
            )
            .await;
            self.inner
                .store
                .finish_check(&attempt.id, task, &check.id, result)
                .await?;
        }
        if let Some(contract) = contract {
            self.check_contract(attempt, &ground, &contract).await?;
        }
        drop(holding);
        drop(held);
        self.after_checks(attempt).await
    }

    /// Runs every check `attempt` must pass on `folder`, a checkout of its result combined with
    /// others, under the project's checking lock. Answers what each came to and records none.
    pub(crate) async fn checks_on(
        &self,
        attempt: &Attempt,
        folder: &Path,
    ) -> Result<Vec<Ran>, RunsError> {
        let ground = self.ground_at(&attempt.project_id, folder).await?;
        let lock = self.checking_lock(&attempt.project_id).await;
        let held = lock.lock().await;
        let holding = self.hold_checks(&attempt.project_id, Holder::Task(attempt.task));
        let work = CheckFor::Combined(attempt);
        let mut ran = Vec::new();
        for (task, ordinal, check) in self.inner.store.check_specs(&attempt.id).await? {
            let result = self.run_check(&work, &ground, task, ordinal, &check).await;
            let result = result?;
            ran.push(Ran {
                task,
                check,
                result,
            });
        }
        if let Some(contract) = self.due_contract(attempt).await? {
            let key = format!("combined:{}", attempt.id);
            ran.push(Ran {
                task: attempt.task,
                check: Self::contract_check(),
                result: self
                    .verify_contract(&key, attempt, attempt.task, &ground, &contract)
                    .await?,
            });
        }
        drop(holding);
        drop(held);
        Ok(ran)
    }

    /// The check Shadows runs itself, as a row names it.
    fn contract_check() -> TaskCheck {
        TaskCheck {
            id: CONTRACT_CHECK.into(),
            ..TaskCheck::default()
        }
    }

    /// What the code of `ground` holds of what `contract` promises, kept under `key`.
    pub(crate) async fn verify_contract(
        &self,
        key: &str,
        attempt: &Attempt,
        task: u32,
        ground: &Ground,
        contract: &TaskContract,
    ) -> Result<Finished, RunsError> {
        let (record, project) = (&self.inner.code_record, &attempt.project_id);
        let verdict = match ground.shared {
            true => record.verify(key, project, task, contract).await,
            false => {
                record
                    .verify_in(key, project, &ground.folder, task, contract)
                    .await
            }
        };
        let verdict = verdict.map_err(|e| RunsError::Unavailable(e.to_string()))?;
        let outcome = Self::contract_outcome(verdict.outcome());
        Ok(Finished {
            outcome,
            exit_code: None,
            head: Git::at(&ground.folder).head().await,
            output: verdict.lines(),
            truncated: false,
            proved_nothing: outcome == CheckOutcome::NotRun,
            foreign_leftovers: false,
            basis: None,
            witness: None,
        })
    }

    /// The attempt's own contract, when its `contract` check is due: at least
    /// one promised symbol in a file the task creates or modifies.
    async fn due_contract(&self, attempt: &Attempt) -> Result<Option<TaskContract>, RunsError> {
        let contract = self
            .inner
            .store
            .context(&attempt.id)
            .await?
            .and_then(|(context, _)| context.task.contract);
        Ok(contract.filter(Self::contract_due))
    }

    /// Records the `contract` row unfinished, asks `CodeRecord` for the verdict
    /// under the attempt's id, and finishes the row with its outcome and lines.
    async fn check_contract(
        &self,
        attempt: &Attempt,
        ground: &Ground,
        contract: &TaskContract,
    ) -> Result<(), RunsError> {
        let check = Self::contract_check();
        let git = Git::at(&ground.folder);
        self.inner
            .store
            .start_check(
                &attempt.id,
                attempt.task,
                &check,
                contract.checks.len(),
                git.head().await,
            )
            .await?;
        let (key, task) = (attempt.id.as_str(), attempt.task);
        let result = self
            .verify_contract(key, attempt, task, ground, contract)
            .await?;
        self.inner
            .store
            .finish_check(&attempt.id, attempt.task, CONTRACT_CHECK, result)
            .await
    }

    /// Runs `check` of `task` for `work` on `ground`, under the project's checking lock, and
    /// answers what it came to: only while no turn runs that could change the files, on a folder
    /// with nothing uncommitted in the writes of any attempt that shares it, again when a turn
    /// ran beside it, and inconclusive when it moved HEAD or changed the working tree.
    pub(crate) async fn run_check(
        &self,
        work: &CheckFor<'_>,
        ground: &Ground,
        task: u32,
        ordinal: usize,
        check: &TaskCheck,
    ) -> Result<Finished, RunsError> {
        let project = work.project();
        let folder = &ground.folder;
        let git = Git::at(folder);
        let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
        let own = match work {
            CheckFor::Attempt(attempt)
            | CheckFor::Recheck { attempt, .. }
            | CheckFor::Combined(attempt) => self.inner.store.writes(&attempt.id).await?,
            CheckFor::Closing { plan, task } => (plan.tasks.iter())
                .find(|t| t.content.number == *task)
                .map(|t| t.content.writes.clone())
                .unwrap_or_default(),
        };
        let own = Scope::new(&own).map_err(RunsError::BadScope)?;
        let shared = match ground.shared {
            true => self.inner.store.attempt_writes(project).await?,
            false => Vec::new(),
        };
        let scopes = shared
            .iter()
            .map(|s| Scope::new(s).map_err(RunsError::BadScope))
            .collect::<Result<Vec<_>, _>>()?;
        // A divided task's own paths may be no attempt's.
        let watched = |path: &String| own.admits(path) || scopes.iter().any(|s| s.admits(path));
        for repetition in 0..3 {
            self.wait_for_quiet(work, ground).await?;
            // Asked each time: a turn can have named a program since.
            if let Err(error) = self.git_on(project, folder).await {
                return Ok(Finished {
                    outcome: CheckOutcome::Inconclusive,
                    exit_code: None,
                    head: git.head().await,
                    output: error.to_string(),
                    truncated: false,
                    proved_nothing: false,
                    foreign_leftovers: false,
                    basis: None,
                    witness: None,
                });
            }
            let dirty = git.changed(&prefix).await.map_err(RunsError::Unavailable)?;
            let leftovers: Vec<_> = dirty.iter().filter(|p| watched(p)).cloned().collect();
            let before = git.head().await;
            let live = match work {
                CheckFor::Recheck { batch, attempt } => {
                    self.inner
                        .store
                        .start_recheck(batch, &attempt.id, check)
                        .await?;
                    Some(self.live_started(batch, task, &attempt.id, &check.id))
                }
                CheckFor::Attempt(attempt) => {
                    self.inner
                        .store
                        .start_check(&attempt.id, task, check, ordinal, before.clone())
                        .await?;
                    None
                }
                // All of its rows began together, or there is none.
                CheckFor::Closing { .. } | CheckFor::Combined(_) => None,
            };
            if !leftovers.is_empty() {
                let foreign = !leftovers.iter().any(|p| own.admits(p));
                let output = self.leftover_reason(work, &git, &own, &leftovers).await?;
                return Ok(Finished {
                    outcome: CheckOutcome::Inconclusive,
                    exit_code: None,
                    head: before,
                    output,
                    truncated: false,
                    proved_nothing: false,
                    foreign_leftovers: foreign,
                    basis: None,
                    witness: None,
                });
            }
            let hashes = git.hash(&dirty).await.map_err(RunsError::Unavailable)?;
            let values = self.check_values(project).await;
            let basis = match &before {
                Some(commit) => Some(
                    self.basis_of(work, ground, check, commit, &hashes, values.stamp())
                        .await?,
                ),
                None => None,
            };
            let start = Storage::now();
            // What the check writes is Shadows' own work, not a change for the project's
            // Planner to explain (a regenerator a check runs rewrites its files). The hold
            // outlives the check briefly, since the watcher reports a write after its pause.
            let claim = match ground.shared {
                true => Some(self.inner.code.hold_claiming(project, |_| true).await),
                false => None,
            };
            let mut result = Self::execute_check(folder, check, &values, live, basis, None).await;
            tokio::spawn(async move {
                tokio::time::sleep(CHECK_CLAIM_AFTER).await;
                drop(claim);
            });
            let end = Storage::now();
            result.head = git.head().await;
            let after = git.changed(&prefix).await.map_err(RunsError::Unavailable)?;
            let after_hashes = git.hash(&after).await.map_err(RunsError::Unavailable)?;
            if self.overlapped(work, ground, &start, &end).await? {
                if repetition < 2 {
                    continue;
                }
                result.outcome = CheckOutcome::Inconclusive;
                result.output = "another executor's turn ran during the check".into();
            } else if !matches!(
                result.outcome,
                CheckOutcome::NotRun | CheckOutcome::TimedOut
            ) && (before != result.head || dirty != after || hashes != after_hashes)
            {
                result.outcome = CheckOutcome::Inconclusive;
                let mut causes = Vec::new();
                if before != result.head {
                    let name =
                        |head: &Option<String>| head.clone().unwrap_or_else(|| "no commit".into());
                    causes.push(format!(
                        "the check moved HEAD from {} to {}",
                        name(&before),
                        name(&result.head)
                    ));
                }
                let changed = Self::tree_changes(&hashes, &after_hashes);
                if !changed.is_empty() {
                    causes.push(Self::changed_files_line(&changed));
                }
                for cause in causes {
                    if !result.output.is_empty() && !result.output.ends_with('\n') {
                        result.output.push('\n');
                    }
                    result.output.push_str(&cause);
                }
            }
            result.proved_nothing &= result.outcome == CheckOutcome::Passed;
            return Ok(result);
        }
        unreachable!("the final repetition returns a result")
    }

    /// The paths a check changed: those in only one of the trees before and after it, and
    /// those whose content hash differs between the two, in path order.
    fn tree_changes(before: &[(String, String)], after: &[(String, String)]) -> Vec<String> {
        let before: BTreeMap<_, _> = before.iter().map(|(p, h)| (p, h)).collect();
        let after: BTreeMap<_, _> = after.iter().map(|(p, h)| (p, h)).collect();
        let paths: BTreeSet<_> = before.keys().chain(after.keys()).collect();
        paths
            .into_iter()
            .filter(|path| before.get(*path) != after.get(*path))
            .map(|path| path.to_string())
            .collect()
    }

    /// The line naming the files a check changed: 20 paths at most, then how many more.
    fn changed_files_line(changed: &[String]) -> String {
        const SHOWN: usize = 20;
        let mut line = format!(
            "the check changed files in the working tree: {}",
            changed
                .iter()
                .take(SHOWN)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        );
        if changed.len() > SHOWN {
            line.push_str(&format!(" and {} more", changed.len() - SHOWN));
        }
        line
    }

    /// The project's saved variables and secrets for a check's command. A check still runs without
    /// them: its own output says what it missed.
    pub(crate) async fn check_values(
        &self,
        project: &ProjectId,
    ) -> project_environment::EnvironmentValues {
        match self.inner.environment.values(project).await {
            Ok(values) => values,
            Err(error) => {
                tracing::warn!(%project, %error, "runs.check_values_unread");
                Default::default()
            }
        }
    }

    /// Runs the check's command; `live`, for a recheck row, hears its output as it is printed.
    /// `basis`, what it stands on, comes back with what only the run could tell. A `trial` ends
    /// also when its folder is asked back, as one that did not end in time.
    pub(crate) async fn execute_check(
        root: &Path,
        check: &TaskCheck,
        values: &project_environment::EnvironmentValues,
        mut live: Option<LiveRow>,
        basis: Option<Basis>,
        trial: Option<Trial>,
    ) -> Finished {
        let mut result = Finished {
            outcome: CheckOutcome::NotRun,
            exit_code: None,
            head: None,
            output: String::new(),
            truncated: false,
            proved_nothing: false,
            foreign_leftovers: false,
            basis,
            witness: None,
        };
        let folder = root.join(check.folder.as_deref().unwrap_or("."));
        let canonical = match (root.canonicalize(), folder.canonicalize()) {
            (Ok(root), Ok(folder)) if folder.starts_with(&root) => folder,
            _ => {
                result.output = "check folder is unavailable or outside the project".into();
                return result;
            }
        };
        let Some(program) = check.run.first() else {
            result.output = "check has no program".into();
            return result;
        };
        let env: Vec<(String, String)> = std::env::vars()
            .filter(|(name, _)| {
                let key = name.to_ascii_uppercase();
                !["KEY", "TOKEN", "SECRET", "PASSWORD"]
                    .iter()
                    .any(|s| key.contains(s))
                    && (["PATH", "HOME"].contains(&key.as_str())
                        // Docker uses ProgramFiles to discover its system CLI plugins.
                        || (cfg!(windows) && key == "PROGRAMFILES")
                        || [
                            "GO",
                            "CARGO_",
                            "RUSTUP_",
                            "JAVA_",
                            "NODE_",
                            "NPM_",
                            "PYTHON",
                            "VIRTUAL_ENV",
                            "COMPOSER_",
                            "PHP",
                        ]
                        .iter()
                        .any(|s| key.starts_with(s)))
            })
            .chain(values.for_commands())
            .chain(trial.iter().flat_map(Trial::told))
            .collect();
        if let Some(basis) = &mut result.basis {
            // A value saved for the project stands after the program's own.
            let mut last_first = env.iter().rev();
            basis.program = last_first
                .find(|(name, _)| name.eq_ignore_ascii_case("PATH"))
                .and_then(|(_, path)| shadows_process::find_command(program, path.as_ref()))
                .map(|found| found.display().to_string());
        }
        let mut handle = match shadows_process::spawn(shadows_process::ProcessSpec {
            executable: PathBuf::from(program),
            args: check.run[1..].to_vec(),
            cwd: canonical,
            env,
            capture_stdout: true,
            pipe_stdin: true,
        }) {
            Ok(h) => h,
            Err(e) => {
                result.output = e.to_string();
                return result;
            }
        };
        let Some((stdin, stdout, stderr)) = handle.take_stdio() else {
            result.output = "check output was unavailable".into();
            return result;
        };
        drop(stdin);
        let (send, mut receive) = tokio::sync::mpsc::channel(16);
        // The output is stored, shown and given to the Planner, so no secret stays in it.
        let read = (
            read_check_output(
                stdout,
                send.clone(),
                values.redactor(),
                Shown::of(&check.shows),
            ),
            read_check_output(
                stderr,
                send.clone(),
                values.redactor(),
                Shown::of(&check.shows),
            ),
        );
        let (out, err) = (tokio::spawn(read.0), tokio::spawn(read.1));
        drop(send);
        let collect = async {
            let mut bytes = VecDeque::new();
            let mut truncated = false;
            while let Some(chunk) = receive.recv().await {
                if let Some(live) = live.as_mut() {
                    live.chunk(&chunk);
                }
                bytes.extend(chunk);
                if bytes.len() > OUTPUT_LIMIT {
                    bytes.drain(..bytes.len() - OUTPUT_LIMIT);
                    truncated = true;
                }
            }
            (bytes.into_iter().collect::<Vec<_>>(), truncated)
        };
        let limit = trial.as_ref().map_or(check.timeout(), |trial| trial.limit);
        let asked_back = async {
            match trial {
                Some(mut trial) => trial.asked.wait().await,
                None => std::future::pending().await,
            }
        };
        let wait = async {
            let ended = tokio::select! {
                ended = tokio::time::timeout(limit, handle.wait()) => ended.ok(),
                () = asked_back => None,
            };
            match ended {
                Some(status) => (false, status.map_err(|e| e.to_string())),
                None => {
                    let killed = handle.terminate_tree().map_err(|e| e.to_string());
                    let status = if killed.is_ok() {
                        handle.wait().await.map_err(|e| e.to_string())
                    } else {
                        killed.map(|_| unreachable!())
                    };
                    (true, status)
                }
            }
        };
        let ((timed_out, status), (bytes, truncated)) = tokio::join!(wait, collect);
        let reads = tokio::join!(out, err);
        // Whole at last: a token nobody saved is told by its shape, which a stream lets pass.
        let kept = values.redactor();
        result.output = kept.text(&String::from_utf8_lossy(&bytes));
        result.truncated = truncated;
        result.outcome = if timed_out {
            CheckOutcome::TimedOut
        } else {
            match status {
                Ok(status) => {
                    result.exit_code = status.code();
                    if status.success() {
                        CheckOutcome::Passed
                    } else {
                        CheckOutcome::Failed
                    }
                }
                Err(error) => {
                    result.output.push_str(&error);
                    CheckOutcome::NotRun
                }
            }
        };
        let mut not_shown = Vec::new();
        if let (Ok(Ok(out)), Ok(Ok(err))) = reads {
            not_shown = out.into_iter().filter(|name| err.contains(name)).collect();
        } else {
            result.outcome = CheckOutcome::Inconclusive;
            result
                .output
                .push_str("\ncheck output could not be fully read");
        }
        result.proved_nothing = result.outcome == CheckOutcome::Passed
            && (!not_shown.is_empty()
                || Runner::ran_nothing(&check.run, &result.output, truncated));
        if let Some(basis) = &mut result.basis {
            basis.not_shown = not_shown;
        }
        result
    }

    async fn after_checks(&self, attempt: &Attempt) -> Result<(), RunsError> {
        if self.inner.store.continued(&attempt.id).await? {
            return Ok(());
        }
        let results = self.check_results(&attempt.id).await?;
        // Another attempt's uncommitted files are not this executor's to commit, so a result
        // made inconclusive by them alone goes to the Planner without a return.
        if self.inner.store.returnable_checks(&attempt.id).await?
            && self.inner.store.returns_since(&attempt.id).await? < 2
        {
            let sha = attempt.commit.as_deref().unwrap_or_default();
            let details = results
                .iter()
                .map(|c| {
                    let line = Self::check_line(c, attempt.task, "you");
                    if c.outcome == Some(CheckOutcome::Passed) && c.proved_nothing != Some(true) {
                        return line;
                    }
                    let output = c.output.as_deref().unwrap_or_default();
                    format!("{line}\n{}", Self::output_excerpt(&c.id, output))
                })
                .collect::<Vec<_>>()
                .join("\n");
            let at = Self::ran_elsewhere(&results, sha)
                .map_or_else(|| format!("on commit {sha}"), |at| format!("{at},"));
            let prompt = format!(
                "Shadows ran {}'s checks {at} once the project was free, \
                and they did not all pass:\n{details}\nThe project is free now: run the checks and \
                finish inside the task's writes, then commit and report as before. \
                If nothing needs to change, report the same commit {sha}. {}{}",
                core_plans::TaskLabel(attempt.task),
                Self::how_to_commit(attempt),
                Self::outside_asked(attempt).map_or_else(String::new, |told| format!("\n{told}"))
            );
            // A question's turn on this thread would make the return's turn fail to send:
            // wait for it to end under the lock `pump` sends under, so none starts before
            // the running attempt bars it.
            let lock = self.message_lock(&attempt.thread_id).await;
            let held = loop {
                let held = lock.lock().await;
                if !self.thread_busy(&attempt.thread_id).await? {
                    break held;
                }
                drop(held);
                tokio::time::sleep(Duration::from_secs(1)).await;
            };
            let next = async {
                let returned = Continued {
                    addition: prompt.clone(),
                    start_head: self.head_after(attempt).await?,
                    origin: AttemptOrigin::Checks,
                    command_id: format!("checks-{}", attempt.id),
                    fingerprint: None,
                };
                self.inner
                    .store
                    .continue_attempt(&attempt.id, returned)
                    .await
            };
            let next = next.await;
            drop(held);
            match next {
                Ok(next) => {
                    self.run_turn(next, prompt, core_turns::BegunBy::Shadows)
                        .await?;
                    return Ok(());
                }
                Err(error) => tracing::warn!(attempt=%attempt.id,%error,"runs.return_refused"),
            }
        }
        self.notify(attempt).await?;
        self.inner.store.mark_notice_sent(&attempt.id).await
    }

    /// Where the finished checks of `rows` ran when it was not only at the reported commit
    /// `sha`: the shared branch may hold later commits by the time the project is free.
    pub(crate) fn ran_elsewhere(rows: &[CheckResult], sha: &str) -> Option<String> {
        let finished: Vec<_> = (rows.iter())
            .filter(|row| row.finished_at.is_some())
            .collect();
        if Self::checked_commit(&finished) != Some(CheckedCommit::Another) {
            return None;
        }
        let heads = finished.iter();
        let one = HeadLine::single(
            heads.map(|row| (row.head_before.as_deref(), row.head_after.as_deref())),
        );
        Some(match one {
            Some(head) => format!("at commit {head}, not at the reported commit {sha}"),
            None => format!("at several commits, not only at the reported commit {sha}"),
        })
    }

    /// One check as a prompt line: `c1 passed`, `c2 failed (exit 1); {who} reported passed`,
    /// `c3 ended well and ran no test`, and `T3 c1 passed` for a check of a task that `task`
    /// uses.
    pub(crate) fn check_line(check: &CheckResult, task: u32, who: &str) -> String {
        fn wire<T: serde::Serialize>(value: T) -> String {
            serde_json::to_value(value)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default()
        }
        let mut line = if check.for_task == task {
            check.id.clone()
        } else {
            format!("{} {}", core_plans::TaskLabel(check.for_task), check.id)
        };
        match check.outcome {
            Some(CheckOutcome::Passed) if check.proved_nothing == Some(true) => {
                let unseen = check.basis.iter().flat_map(|basis| &basis.not_shown);
                let unseen: Vec<&str> = unseen.map(String::as_str).collect();
                let hollow = check.witness.as_ref().filter(|w| w.proves_nothing());
                match unseen.is_empty() {
                    true if hollow.is_some() => line.push_str(
                        " passed, and passed again without the work, with only its tests in \
                         place: it proves nothing of the work",
                    ),
                    true => line.push_str(" ended well and ran no test"),
                    false => line.push_str(&format!(
                        " ended well and did not show that these tests ran: {}",
                        unseen.join("; ")
                    )),
                }
            }
            Some(outcome) => {
                line.push(' ');
                line.push_str(&wire(outcome));
            }
            None => line.push_str(" has no result yet"),
        }
        if check.outcome != Some(CheckOutcome::Passed)
            && let Some(code) = check.exit_code
        {
            line.push_str(&format!(" (exit {code})"));
        }
        if check.matches == Some(false)
            && let Some(reported) = check.reported
        {
            line.push_str(&format!("; {who} reported {}", wire(reported)));
        }
        line
    }
}

/// Hands on what `stream` prints without its secrets, and answers which names of `shown` it never
/// showed.
async fn read_check_output<T: AsyncRead + Unpin>(
    mut stream: T,
    send: tokio::sync::mpsc::Sender<Vec<u8>>,
    mut redactor: project_environment::Redactor,
    mut shown: Shown,
) -> std::io::Result<Vec<String>> {
    let mut buf = [0; 8192];
    loop {
        let n = stream.read(&mut buf).await?;
        let safe = match n {
            0 => redactor.finish(),
            _ => redactor.push(&buf[..n]),
        };
        shown.read(&safe);
        let gone = !safe.is_empty() && send.send(safe).await.is_err();
        if n == 0 || gone {
            return Ok(shown.missing());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Runs;

    const START: &str = "2026-11-25T12:00:00.5Z";
    const END: &str = "2026-11-25T12:00:02.5Z";

    #[test]
    fn a_turn_ending_just_after_the_check_starts_overlaps_in_any_width() {
        let ended = Some("2026-11-25T12:00:00.52Z");
        assert!(Runs::ran_during(START, END, Some("2026-11-25T11:00:00Z"), ended).unwrap());
    }

    #[test]
    fn a_turn_ending_before_the_check_starts_does_not_overlap() {
        let ended = Some("2026-11-25T12:00:00.499999999Z");
        assert!(!Runs::ran_during(START, END, Some("2026-11-25T11:00:00Z"), ended).unwrap());
    }

    #[test]
    fn a_turn_starting_on_the_whole_second_before_the_end_overlaps() {
        let started = Some("2026-11-25T12:00:02Z");
        assert!(Runs::ran_during(START, END, started, None).unwrap());
    }

    #[test]
    fn an_unreadable_time_is_an_error_not_a_pass() {
        assert!(Runs::ran_during(START, END, Some("yesterday"), None).is_err());
    }
}
