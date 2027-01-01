//! Confirming an attempt's command checks on the shared project folder.
use crate::git::Git;
use crate::place::Site;
use crate::recheck_live::LiveRow;
use crate::scope::Scope;
use crate::store::{Continued, checks::Finished};
use crate::{Attempt, AttemptId, AttemptOrigin, CheckOutcome, CheckResult, Runs, RunsError};
use crate::{AttemptChecks, Confirmation, ConfirmationState, ConfirmationWait, WaitKind};
use code_record::VerdictOutcome;
use core_db::Storage;
use core_plans::{FileAction, TaskCheck, TaskContract};
use core_projects::ProjectId;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};

/// How long a check's claim on the project's changes outlives the check: longer than
/// the project watcher's pause before it reports a batch.
pub(crate) const CHECK_CLAIM_AFTER: std::time::Duration = std::time::Duration::from_secs(3);
/// How the output of a check begins that Shadows itself could not run.
pub(crate) const COULD_NOT: &str = "Shadows could not run this check: ";
/// The longest a check waits for a question to its executor to begin.
const QUESTIONS_BEGIN: std::time::Duration = std::time::Duration::from_secs(30);

pub(crate) const OUTPUT_LIMIT: usize = 65_536;

/// The id of the check Shadows runs itself: the contract's symbols, by name.
/// Plans refuses a task check with this id.
pub(crate) const CONTRACT_CHECK: &str = "contract";

impl Runs {
    /// Scope alone can identify a current reservation. After release, only the recorded
    /// leftovers with identical folder and index contents explain the dirty path.
    async fn leftover_reason(
        &self,
        attempt: &Attempt,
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
        for row in self.inner.store.check_scopes(attempt).await? {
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
            core_plans::TaskLabel(attempt.task)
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
        let choice = self.inner.store.check_choice(&attempt.id).await?;
        Ok(AttemptChecks {
            confirmation,
            checks,
            skipped: choice.unwrap_or_default().skipped,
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
            let failed = finished.iter().any(|row| !Self::judged_passed(row));
            let head = HeadLine::single(
                finished
                    .iter()
                    .map(|row| (row.head_before.as_deref(), row.head_after.as_deref())),
            );
            let state = if failed {
                ConfirmationState::NotPassed
            } else {
                ConfirmationState::Passed
            };
            return at(state, None, head);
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

    /// Passed, or a `contract` check that could not run, which judged nothing.
    fn judged_passed(row: &CheckResult) -> bool {
        row.outcome == Some(CheckOutcome::Passed)
            || (row.id == CONTRACT_CHECK && row.outcome == Some(CheckOutcome::NotRun))
    }

    /// Confirms one attempt now, as its turn's end would, and answers its error.
    #[cfg(feature = "test-support")]
    pub async fn confirm_for_test(&self, id: &AttemptId) -> Result<(), RunsError> {
        let attempt = self.inner.store.get(id).await?;
        self.confirm_attempt(&attempt).await
    }

    /// The lock one check or merge of the project holds at a time.
    #[cfg(feature = "test-support")]
    pub async fn checking_for_test(
        &self,
        project: &ProjectId,
    ) -> std::sync::Arc<tokio::sync::Mutex<()>> {
        self.checking_lock(project).await
    }

    pub(crate) async fn confirm(&self, attempt: &Attempt) {
        if let Err(error) = self.confirm_attempt(attempt).await {
            tracing::warn!(attempt=%attempt.id, %error, "runs.confirm_failed");
            if let Err(error) = self.give_up_checks(attempt, &error).await {
                tracing::warn!(attempt=%attempt.id, %error, "runs.checks_left_open");
            }
        }
    }

    /// Checks that Shadows itself could not run still end, with the reason, and the plan's
    /// author hears of the task. The executor cannot mend this, so nothing returns to it.
    async fn give_up_checks(&self, attempt: &Attempt, error: &RunsError) -> Result<(), RunsError> {
        let store = &self.inner.store;
        if store.continued(&attempt.id).await? {
            return Ok(());
        }
        let recorded = store.check_results(&attempt.id).await?;
        let mut open = store.check_specs(&attempt.id).await?;
        if self.due_contract(attempt).await?.is_some() {
            open.push((attempt.task, open.len(), Self::contract_check()));
        }
        for (task, ordinal, check) in open {
            let ended = recorded
                .iter()
                .any(|row| row.for_task == task && row.id == check.id && row.finished_at.is_some());
            if ended {
                continue;
            }
            store
                .start_check(&attempt.id, task, &check, ordinal, None)
                .await?;
            let result = Finished {
                outcome: CheckOutcome::NotRun,
                exit_code: None,
                head: None,
                output: format!("{COULD_NOT}{error}"),
                truncated: false,
                clean_tree: false,
                foreign_leftovers: false,
            };
            store
                .finish_check(&attempt.id, task, &check.id, result)
                .await?;
        }
        self.notify(attempt).await?;
        store.mark_notice_sent(&attempt.id).await
    }

    fn contract_check() -> TaskCheck {
        TaskCheck {
            id: CONTRACT_CHECK.into(),
            run: vec![],
            folder: None,
            timeout_secs: None,
            proves: vec![],
            files: vec![],
        }
    }

    pub(crate) async fn wait_for_quiet(
        &self,
        attempt: &Attempt,
        site: &Site,
    ) -> Result<(), RunsError> {
        // Named on each pass, so a read names the executor busy now.
        while let Some(task) = self.executor_busy(&attempt.project_id, site).await? {
            self.set_live(&attempt.id, Live::Quiet(task));
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        Ok(())
    }

    /// Lets a question that waits for the attempt's executor begin before a check does: its turn
    /// would overlap the check, which then runs again from the start. The wait is short, since a
    /// question nobody can deliver must not hold the checks.
    async fn let_questions_begin(&self, attempt: &Attempt) -> Result<(), RunsError> {
        let until = tokio::time::Instant::now() + QUESTIONS_BEGIN;
        while tokio::time::Instant::now() < until
            && (self.inner.store.next_message(&attempt.thread_id).await?).is_some()
        {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        Ok(())
    }

    /// The task, when it is known, of an executor whose turn runs in the folder now.
    pub(crate) async fn executor_busy(
        &self,
        project: &ProjectId,
        site: &Site,
    ) -> Result<Option<Option<u32>>, RunsError> {
        for thread in self.inner.store.quiet_threads(project, site).await? {
            // The owner's one-row check, not the thread's whole history.
            if self.inner.operations.thread_is_busy(&thread).await? {
                return Ok(Some(self.inner.store.task_of_thread(&thread).await?));
            }
        }
        Ok(None)
    }

    pub(crate) async fn overlapped(
        &self,
        project: &ProjectId,
        site: &Site,
        start: &str,
        end: &str,
    ) -> Result<bool, RunsError> {
        for thread in self.inner.store.executor_threads(project, site).await? {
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
        let site = self.site_of(attempt).await?;
        self.choose_checks(attempt, &site).await?;
        let contract = self.due_contract(attempt).await?;
        let checks = self.inner.store.check_specs(&attempt.id).await?;
        let recorded = self.inner.store.check_results(&attempt.id).await?;
        // One that Shadows could not run, as when it was closing, is run now: no executor can
        // mend that.
        let could_not = |row: &CheckResult| {
            row.outcome == Some(CheckOutcome::NotRun)
                && (row.output.as_deref()).is_some_and(|output| output.starts_with(COULD_NOT))
        };
        let finished = |task: u32, id: &str| {
            recorded.iter().any(|row| {
                row.for_task == task && row.id == id && row.finished_at.is_some() && !could_not(row)
            })
        };
        let contract_done = contract.is_none() || finished(attempt.task, CONTRACT_CHECK);
        if contract_done
            && checks
                .iter()
                .all(|(task, _, check)| finished(*task, &check.id))
        {
            return self.after_checks(attempt).await;
        }
        self.wait_for_quiet(attempt, &site).await?;
        self.set_live(&attempt.id, Live::Lock);
        let lock = self.checking_lock(&attempt.project_id).await;
        let held = lock.lock().await;
        let holding = self.hold_checks(&attempt.project_id, Holder::Task(attempt.task));
        self.wait_for_quiet(attempt, &site).await?;
        self.set_live(&attempt.id, Live::Running);
        for (task, ordinal, check) in checks {
            let result = self
                .run_check(attempt, task, ordinal, &check, None, &site)
                .await?;
            self.inner
                .store
                .finish_check(&attempt.id, task, &check.id, result)
                .await?;
        }
        if let Some(contract) = contract {
            self.check_contract(attempt, &contract).await?;
        }
        drop(holding);
        drop(held);
        self.after_checks(attempt).await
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
        contract: &TaskContract,
    ) -> Result<(), RunsError> {
        let check = Self::contract_check();
        let site = self.site_of(attempt).await?;
        let git = Git::at(&site.folder);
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
        let verdict = self
            .inner
            .code_record
            .verify(
                attempt.id.as_str(),
                &attempt.project_id,
                attempt.task,
                contract,
                site.worktree(),
            )
            .await
            .map_err(|e| RunsError::Unavailable(e.to_string()))?;
        let outcome = Self::contract_outcome(verdict.outcome());
        let result = Finished {
            outcome,
            exit_code: None,
            head: git.head().await,
            output: verdict.lines(),
            truncated: false,
            clean_tree: false,
            foreign_leftovers: false,
        };
        self.inner
            .store
            .finish_check(&attempt.id, attempt.task, CONTRACT_CHECK, result)
            .await
    }

    pub(crate) async fn run_check(
        &self,
        attempt: &Attempt,
        task: u32,
        ordinal: usize,
        check: &TaskCheck,
        batch: Option<&str>,
        site: &Site,
    ) -> Result<Finished, RunsError> {
        let folder = site.folder.clone();
        let git = Git::at(&folder);
        let prefix = git.prefix().await.ok_or(RunsError::NotGit)?;
        let scopes = self
            .inner
            .store
            .attempt_writes(&attempt.project_id, site)
            .await?
            .iter()
            .map(|s| Scope::new(s).map_err(RunsError::BadScope))
            .collect::<Result<Vec<_>, _>>()?;
        let own = Scope::new(&self.inner.store.writes(&attempt.id).await?)
            .map_err(RunsError::BadScope)?;
        if batch.is_none() {
            self.let_questions_begin(attempt).await?;
        }
        for repetition in 0..3 {
            self.wait_for_quiet(attempt, site).await?;
            let dirty = git.changed(&prefix).await.map_err(RunsError::Unavailable)?;
            let leftovers: Vec<_> = dirty
                .iter()
                .filter(|p| scopes.iter().any(|s| s.admits(p)))
                .cloned()
                .collect();
            let before = git.head().await;
            let clean = dirty.is_empty() && git.untouched().await.unwrap_or(false);
            let live = match batch {
                Some(batch) => {
                    self.inner
                        .store
                        .start_recheck(batch, &attempt.id, check)
                        .await?;
                    Some(self.live_started(batch, task, &attempt.id, &check.id))
                }
                None => {
                    self.inner
                        .store
                        .start_check(&attempt.id, task, check, ordinal, before.clone())
                        .await?;
                    None
                }
            };
            if !leftovers.is_empty() {
                let foreign = !leftovers.iter().any(|p| own.admits(p));
                let output = self
                    .leftover_reason(attempt, &git, &own, &leftovers)
                    .await?;
                return Ok(Finished {
                    outcome: CheckOutcome::Inconclusive,
                    exit_code: None,
                    head: before,
                    output,
                    truncated: false,
                    clean_tree: false,
                    foreign_leftovers: foreign,
                });
            }
            let hashes = git.hash(&dirty).await.map_err(RunsError::Unavailable)?;
            let start = Storage::now();
            // What the check writes is Shadows' own work, not a change for the project's
            // Planner to explain (a regenerator a check runs rewrites its files). The hold
            // outlives the check briefly, since the watcher reports a write after its pause.
            let claim = self
                .inner
                .code
                .hold_claiming(&attempt.project_id, |_| true)
                .await;
            let values = self.check_values(&attempt.project_id).await;
            let mut result = Self::execute_check(&folder, check, &values, live).await;
            tokio::spawn(async move {
                tokio::time::sleep(CHECK_CLAIM_AFTER).await;
                drop(claim);
            });
            let end = Storage::now();
            result.head = git.head().await;
            let after = git.changed(&prefix).await.map_err(RunsError::Unavailable)?;
            let after_hashes = git.hash(&after).await.map_err(RunsError::Unavailable)?;
            if self
                .overlapped(&attempt.project_id, site, &start, &end)
                .await?
            {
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
            result.clean_tree = clean
                && result.outcome == CheckOutcome::Passed
                && before.is_some()
                && before == result.head
                && after.is_empty()
                && git.untouched().await.unwrap_or(false);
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

    /// Runs the check's command; `live`, for a recheck row, hears its output as it is printed.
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

    pub(crate) async fn execute_check(
        root: &Path,
        check: &TaskCheck,
        values: &project_environment::EnvironmentValues,
        mut live: Option<LiveRow>,
    ) -> Finished {
        let mut result = Finished {
            outcome: CheckOutcome::NotRun,
            exit_code: None,
            head: None,
            output: String::new(),
            truncated: false,
            clean_tree: false,
            foreign_leftovers: false,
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
        let env = std::env::vars()
            .filter(|(name, _)| inherited(name))
            .chain(values.for_commands())
            .collect();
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
        let out = tokio::spawn(read_check_output(stdout, send.clone(), values.redactor()));
        let err = tokio::spawn(read_check_output(stderr, send.clone(), values.redactor()));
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
        let wait = async {
            match tokio::time::timeout(check.timeout(), handle.wait()).await {
                Ok(status) => (false, status.map_err(|e| e.to_string())),
                Err(_) => {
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
        result.output = String::from_utf8_lossy(&bytes).into_owned();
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
        if !matches!(reads, (Ok(Ok(())), Ok(Ok(())))) {
            result.outcome = CheckOutcome::Inconclusive;
            result
                .output
                .push_str("\ncheck output could not be fully read");
        }
        if result.outcome == CheckOutcome::Passed
            && crate::no_test::Runner::ran_nothing(&check.run, &result.output, result.truncated)
        {
            result.outcome = CheckOutcome::Inconclusive;
            result
                .output
                .push_str("\nNo tests ran: a successful exit alone is not verification.");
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
            // Sent back once, it found nothing to change: the cause is not in its code.
            && !self.inner.store.returned_unchanged(&attempt.id).await?
        {
            let sha = attempt.commit.as_deref().unwrap_or_default();
            let details = results
                .iter()
                .map(|c| {
                    let line = Self::check_line(c, attempt.task, "you");
                    if c.outcome == Some(CheckOutcome::Passed) {
                        return line;
                    }
                    let output = c.output.as_deref().unwrap_or_default();
                    format!("{line}\n{}", Self::output_excerpt(&c.id, output))
                })
                .collect::<Vec<_>>()
                .join("\n");
            let prompt = format!(
                "Shadows ran {}'s checks on commit {sha} once the project was free, \
                and they did not all pass:\n{details}\nThe project is free now: run the checks and \
                finish inside the task's writes, then commit and report as before. \
                If nothing needs to change, report the same commit {sha}. {}",
                core_plans::TaskLabel(attempt.task),
                crate::COMMIT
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
            let next = self
                .inner
                .store
                .continue_attempt(
                    &attempt.id,
                    Continued {
                        addition: prompt.clone(),
                        start_head: Git::at(&self.attempt_folder(attempt).await?).head().await,
                        origin: AttemptOrigin::Checks,
                        command_id: format!("checks-{}", attempt.id),
                    },
                )
                .await;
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

    /// One check as a prompt line: `c1 passed`, `c2 failed (exit 1); {who} reported passed`,
    /// and `T3 c1 passed` for a check of a task that `task` uses.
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

/// Whether a check inherits this variable from the daemon: what finds its tools and the network,
/// and nothing that looks like a credential.
fn inherited(name: &str) -> bool {
    let key = name.to_ascii_uppercase();
    !["KEY", "TOKEN", "SECRET", "PASSWORD"]
        .iter()
        .any(|s| key.contains(s))
        && (["PATH", "HOME"].contains(&key.as_str())
            // Docker uses ProgramFiles to discover its system CLI plugins.
            || (cfg!(windows) && key == "PROGRAMFILES")
            || shadows_process::NETWORK_ENV
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&key))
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
}

async fn read_check_output<T: AsyncRead + Unpin>(
    mut stream: T,
    send: tokio::sync::mpsc::Sender<Vec<u8>>,
    mut redactor: project_environment::Redactor,
) -> std::io::Result<()> {
    let mut buf = [0; 8192];
    loop {
        let n = stream.read(&mut buf).await?;
        let safe = match n {
            0 => redactor.finish(),
            _ => redactor.push(&buf[..n]),
        };
        let gone = !safe.is_empty() && send.send(safe).await.is_err();
        if n == 0 || gone {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Runs, inherited};

    #[test]
    fn a_check_reaches_the_network_as_the_projects_commands_do_and_gets_no_key() {
        for name in ["https_proxy", "HTTPS_PROXY", "SSL_CERT_FILE", "Path"] {
            assert!(inherited(name), "{name}");
        }
        for name in ["NPM_TOKEN", "ANTHROPIC_API_KEY", "SHADOWS_HOME"] {
            assert!(!inherited(name), "{name}");
        }
    }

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
