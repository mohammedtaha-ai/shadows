//! A person's done marks, which `needs` links wait for, and the plan's progress they make.
use super::RunsStore;
use crate::checks::CONTRACT_CHECK;
use crate::{
    AttemptId, AttemptState, CheckOutcome, ConfirmationState, DoneBy, Runs, RunsError, StandsOver,
};
use code_record::{CodeRecord, DoneRecord};
use core_db::{Actor, CommandContext, Storage, StorageError, Tx};
use core_plans::{Plan, Plans, WorkflowId};
use core_threads::ThreadId;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A task's mark: its own, or the done mark an earlier version carries to it.
pub(crate) struct Mark {
    pub done: bool,
    pub done_at: Option<String>,
    pub reason: Option<String>,
    pub by: DoneBy,
    pub stands_over: StandsOver,
}

#[derive(sqlx::FromRow)]
struct MarkRow {
    task: u32,
    done: bool,
    done_at: Option<String>,
    reason: Option<String>,
    made_by: Option<String>,
    stands_over: Option<String>,
}

impl TryFrom<MarkRow> for Mark {
    type Error = RunsError;

    fn try_from(row: MarkRow) -> Result<Self, RunsError> {
        Ok(Self {
            done: row.done,
            done_at: row.done_at,
            reason: row.reason,
            by: match row.made_by {
                Some(by) => serde_json::from_value(by.into())?,
                None => DoneBy::Unknown,
            },
            stands_over: Self::over(row.stands_over)?,
        })
    }
}

impl Mark {
    fn over(stored: Option<String>) -> Result<StandsOver, RunsError> {
        Ok(match stored {
            Some(over) => serde_json::from_value(over.into())?,
            None => StandsOver::Unknown,
        })
    }
}

/// Where one task of a version stands: its mark and its newest attempt.
#[derive(Default)]
pub(crate) struct TaskAt {
    pub mark: Option<Mark>,
    /// Its done mark stands, and its checks did not pass when the project was last rechecked.
    pub no_longer_holds: bool,
    pub state: Option<AttemptState>,
}

/// A done mark an earlier version carries to an unchanged task (`carried_in`).
pub(super) struct Carried {
    pub done_at: Option<String>,
    pub from_version: i64,
    /// The marked copy: its version's id and its number there.
    pub from: (WorkflowId, u32),
    pub stands_over: StandsOver,
}

impl From<Carried> for Mark {
    fn from(carried: Carried) -> Self {
        Self {
            done: true,
            done_at: carried.done_at,
            reason: Some(format!("carried from v{}", carried.from_version)),
            by: DoneBy::Carried,
            stands_over: carried.stands_over,
        }
    }
}

/// The command record's scope for done marks: one id names one mark command.
const MARK_SCOPE: &str = "run.mark_done";

/// What a done mark's write needs that only its caller and other services know, read before it.
pub struct DoneFacts {
    pub by: DoneBy,
    /// The code record's entry for the task, when it has a contract.
    pub record: Option<DoneRecord>,
    /// What the recheck of a completed plan judges.
    pub tasks: super::rechecks::DoneTasks,
}

/// A check due on an attempt, with its result once it finished.
struct Due {
    for_task: u32,
    check: String,
    result: Option<DueResult>,
}

struct DueResult {
    outcome: Option<CheckOutcome>,
    proved_nothing: bool,
    head_before: Option<String>,
    head_after: Option<String>,
}

impl RunsStore {
    /// The task's mark, when it was ever marked.
    pub async fn mark(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Option<Mark>, RunsError> {
        let mut conn = self
            .storage
            .reader()
            .acquire()
            .await
            .map_err(StorageError::from)?;
        Self::mark_in(&mut conn, workflow, version, task).await
    }

    /// `mark`, as `tx` sees it. A task with no mark of its own in this version
    /// reads the done mark an earlier version carries to it (`carried_in`).
    async fn mark_in(
        tx: &mut Tx,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Option<Mark>, RunsError> {
        let row: Option<MarkRow> = sqlx::query_as(
            "SELECT task, done, done_at, reason, made_by, stands_over FROM run_task_marks
             WHERE workflow_id = ? AND version = ? AND task = ?",
        )
        .bind(workflow.as_str())
        .bind(version)
        .bind(i64::from(task))
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(row) = row {
            return Mark::try_from(row).map(Some);
        }
        let plan = Plans::version_in(tx, workflow)
            .await
            .map_err(RunsError::from_plans)?;
        Ok(Self::carried_in(tx, &plan)
            .await?
            .remove(&task)
            .map(Mark::from))
    }

    /// The done marks earlier versions carry to `plan`'s tasks that have no mark
    /// of their own: along each task's copy ancestry (Plans' lineage), the
    /// nearest earlier version's copy, while its content is the same as this
    /// task's (its number aside); a copy marked done carries its mark, one marked
    /// not done or changed carries nothing, one unmarked defers to the version
    /// before it. So approving a v2 that changes one task keeps the others done.
    pub(super) async fn carried_in(
        tx: &mut Tx,
        plan: &core_plans::Plan,
    ) -> Result<BTreeMap<u32, Carried>, RunsError> {
        let own: Vec<i64> = sqlx::query_scalar(
            "SELECT task FROM run_task_marks WHERE workflow_id = ? AND version = ?",
        )
        .bind(plan.id.as_str())
        .bind(plan.version)
        .fetch_all(&mut *tx)
        .await?;
        let mut carried = BTreeMap::new();
        if plan.previous.is_none() {
            return Ok(carried);
        }
        let own: std::collections::HashSet<i64> = own.into_iter().collect();
        let lineages = Plans::task_lineages_in(tx, &plan.id)
            .await
            .map_err(RunsError::from_plans)?;
        // Each earlier version is read once, however many tasks look back into it.
        let mut versions: std::collections::HashMap<WorkflowId, core_plans::Plan> =
            std::collections::HashMap::new();
        for task in &plan.tasks {
            let number = task.content.number;
            if own.contains(&i64::from(number)) {
                continue;
            }
            let lineage = lineages.get(&number).map(Vec::as_slice).unwrap_or_default();
            let ancestors = lineage.get(1..).unwrap_or_default();
            let mut previous = plan.previous.clone();
            while let Some(workflow) = previous {
                let earlier = match versions.entry(workflow.clone()) {
                    std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                    std::collections::hash_map::Entry::Vacant(entry) => entry.insert(
                        Plans::version_in(tx, &workflow)
                            .await
                            .map_err(RunsError::from_plans)?,
                    ),
                };
                previous = earlier.previous.clone();
                let Some(copy) = earlier.tasks.iter().find(|t| ancestors.contains(&t.id)) else {
                    break;
                };
                let mut same = copy.content.clone();
                same.number = number;
                if same != task.content {
                    break;
                }
                let mark: Option<(bool, Option<String>, Option<String>)> = sqlx::query_as(
                    "SELECT done, done_at, stands_over FROM run_task_marks
                     WHERE workflow_id = ? AND version = ? AND task = ?",
                )
                .bind(workflow.as_str())
                .bind(earlier.version)
                .bind(i64::from(copy.content.number))
                .fetch_optional(&mut *tx)
                .await?;
                match mark {
                    Some((true, done_at, over)) => {
                        carried.insert(
                            number,
                            Carried {
                                done_at,
                                from_version: earlier.version,
                                from: (workflow.clone(), copy.content.number),
                                stands_over: Mark::over(over)?,
                            },
                        );
                        break;
                    }
                    Some((false, ..)) => break,
                    None => continue,
                }
            }
        }
        Ok(carried)
    }

    /// Whether the task is marked done, as `tx` sees it: what `needs` waits for.
    pub async fn done_in(
        tx: &mut Tx,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<bool, RunsError> {
        Ok(Self::mark_in(tx, workflow, version, task)
            .await?
            .is_some_and(|mark| mark.done))
    }

    /// A replay of the same command with the same request writes nothing, and
    /// with another request is a conflict. The command record keeps every
    /// command, so a later mark of the same task does not forget an earlier one.
    /// Answers the attempt the mark judged while it still holds its scope and
    /// the mark is still this command's, also on a replay.
    pub async fn put_mark(
        &self,
        command: CommandContext,
        plan: core_plans::Plan,
        task: u32,
        done: bool,
        reason: Option<String>,
        facts: DoneFacts,
    ) -> Result<super::Marked, RunsError> {
        let DoneFacts { by, record, tasks } = facts;
        let (workflow, version, ts) = (plan.id.clone(), plan.version, Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let seen = CommandContext::classify(conn, &command, MARK_SCOPE, "")
                        .await
                        .map_err(|error| match error {
                            StorageError::CommandConflict => RunsError::CommandConflict,
                            other => other.into(),
                        })?;
                    if seen.is_some() {
                        let judged =
                            Self::judged_scope(conn, &workflow, version, task, &command.command_id)
                                .await?;
                        return Ok(super::Marked {
                            judged,
                            recheck: None,
                        });
                    }
                    if done && reason.is_none() {
                        let candidate: Option<(String, String)> = sqlx::query_as(
                            "SELECT id,state FROM run_attempts WHERE workflow_id=? AND version=?
                             AND task=? AND state IN ('running','committed')
                             ORDER BY number DESC LIMIT 1",
                        )
                        .bind(workflow.as_str())
                        .bind(version)
                        .bind(i64::from(task))
                        .fetch_optional(&mut *conn)
                        .await?;
                        match candidate {
                            Some((_, state)) if state == "running" => {
                                return Err(RunsError::ChecksNotConfirmed {
                                    checks: vec![format!(
                                        "{} executor is still running",
                                        core_plans::TaskLabel(task)
                                    )],
                                });
                            }
                            Some((id, _)) => {
                                let id = crate::AttemptId::from_recorded(id);
                                Self::judge_checks_in(conn, &id, task).await?;
                            }
                            // The person may have done the work themselves and need not say so.
                            None if by != DoneBy::Person => {
                                return Err(RunsError::NothingCommitted { task });
                            }
                            None => {}
                        }
                    }
                    let over = match done {
                        true => Some(Self::stands_over_in(conn, &plan, task, by).await?),
                        false => None,
                    };
                    let (command_id, fingerprint) =
                        (&command.command_id, &command.request_fingerprint);
                    // The attempt this mark judges: the task's latest, when it is
                    // committed and still holds its scope. A replay frees only it.
                    let judged: Option<String> = if done {
                        let latest: Option<(String, String, Option<String>)> = sqlx::query_as(
                            "SELECT id, state, released_at FROM run_attempts
                            WHERE workflow_id=? AND version=? AND task=?
                            ORDER BY number DESC LIMIT 1",
                        )
                        .bind(workflow.as_str())
                        .bind(version)
                        .bind(i64::from(task))
                        .fetch_optional(&mut *conn)
                        .await?;
                        latest
                            .filter(|(_, state, released)| {
                                state == "committed" && released.is_none()
                            })
                            .map(|(id, _, _)| id)
                    } else {
                        None
                    };
                    sqlx::query(
                        "INSERT INTO run_task_marks
                           (workflow_id, version, task, done, done_at,
                            command_id, fingerprint,reason,judged_attempt_id,made_by,stands_over)
                         VALUES (?,?,?,?,?,?,?,?,?,?,?)
                         ON CONFLICT (workflow_id, version, task) DO UPDATE SET
                           done = excluded.done, done_at = excluded.done_at,
                           command_id = excluded.command_id,
                           fingerprint = excluded.fingerprint, reason=excluded.reason,
                           judged_attempt_id=excluded.judged_attempt_id,
                           made_by=excluded.made_by, stands_over=excluded.stands_over",
                    )
                    .bind(workflow.as_str())
                    .bind(version)
                    .bind(i64::from(task))
                    .bind(done)
                    .bind(done.then_some(&ts))
                    .bind(command_id)
                    .bind(fingerprint)
                    .bind(reason)
                    .bind(judged)
                    .bind(by.as_str())
                    .bind(over.map(StandsOver::as_str))
                    .execute(&mut *conn)
                    .await?;
                    let mark = format!("{}/{version}/{task}", workflow.as_str());
                    CommandContext::record_command(
                        conn,
                        &command,
                        MARK_SCOPE,
                        "",
                        "run_task_mark",
                        &mark,
                        &ts,
                    )
                    .await?;
                    let actor = Actor {
                        kind: command.principal_kind.clone(),
                        id: command.principal_id.clone(),
                    };
                    let (project, at) = (&plan.project_id, &ts);
                    super::mark_progress_in(conn, project, &workflow, version, task, actor, at)
                        .await?;
                    Self::record_in(
                        conn,
                        &plan.project_id,
                        &workflow,
                        version,
                        task,
                        done,
                        record,
                    )
                    .await?;
                    // Only the mark that completes its plan version rechecks the project.
                    let recheck = if done && Self::plan_complete_in(conn, &plan).await? {
                        let cause = super::rechecks::RecheckCause::Mark(task);
                        Self::begin_recheck_in(conn, &plan, &tasks, cause, command_id).await?
                    } else {
                        None
                    };
                    let judged =
                        Self::judged_scope(conn, &workflow, version, task, command_id).await?;
                    Ok(super::Marked { judged, recheck })
                })
            })
            .await
    }

    /// Refuses a done mark without a reason over attempt `id`'s checks: any finished check
    /// that did not pass (a failure wins and the refusal names the missing ones too), else any
    /// expected check with no finished result, else any that passed and proved nothing: taking
    /// such a pass for proof is the person's word, so it is written down. A `contract` check that
    /// could not run is Shadows' own lack and no pass to take on trust, so it asks no reason.
    async fn judge_checks_in(
        conn: &mut core_db::Tx,
        id: &crate::AttemptId,
        task: u32,
    ) -> Result<(), RunsError> {
        let due = Self::due_in(conn, id, task).await?;
        let (mut failed, mut missing, mut hollow) = (Vec::new(), Vec::new(), Vec::new());
        for check in &due {
            let name = format!("{} {}", core_plans::TaskLabel(check.for_task), check.check);
            match &check.result {
                None => missing.push(name),
                Some(result)
                    if result.outcome != Some(CheckOutcome::Passed) && !result.proved_nothing =>
                {
                    let moved = crate::checks::HeadLine::moved(
                        result.head_before.as_deref(),
                        result.head_after.as_deref(),
                    );
                    failed.push(format!("{name}{moved}"));
                }
                Some(result)
                    if result.outcome == Some(CheckOutcome::Passed) && result.proved_nothing =>
                {
                    hollow.push(name);
                }
                Some(_) => {}
            }
        }
        if !failed.is_empty() {
            let finished = (due.iter())
                .filter_map(|check| check.result.as_ref())
                .map(|row| (row.head_before.as_deref(), row.head_after.as_deref()));
            let mut checks: Vec<String> = failed.into_iter().chain(missing).collect();
            checks.sort();
            return Err(RunsError::ChecksNotPassed {
                checks,
                head: crate::checks::HeadLine::of(finished),
            });
        }
        if !missing.is_empty() {
            return Err(RunsError::ChecksNotConfirmed { checks: missing });
        }
        if !hollow.is_empty() {
            return Err(RunsError::ChecksProvedNothing { checks: hollow });
        }
        Ok(())
    }

    /// Every check due on attempt `id` at `task`, each with its result once it finished.
    async fn due_in(
        conn: &mut core_db::Tx,
        id: &AttemptId,
        task: u32,
    ) -> Result<Vec<Due>, RunsError> {
        #[derive(sqlx::FromRow)]
        struct CheckRow {
            for_task: u32,
            check_id: String,
            outcome: Option<String>,
            proved_nothing: Option<bool>,
            finished_at: Option<String>,
            head_before: Option<String>,
            head_after: Option<String>,
        }
        let rows: Vec<CheckRow> = sqlx::query_as(
            "SELECT for_task,check_id,outcome,proved_nothing,finished_at,head_before,head_after
             FROM run_checks WHERE attempt_id=? ORDER BY for_task,ordinal",
        )
        .bind(id.as_str())
        .fetch_all(&mut *conn)
        .await?;
        let mut due: BTreeSet<(u32, String)> = Self::specs_in(conn, id)
            .await?
            .into_iter()
            .map(|(for_task, _, check)| (for_task, check.id))
            .collect();
        if Self::contract_due_in(conn, id).await? {
            due.insert((task, CONTRACT_CHECK.into()));
        }
        due.extend(rows.iter().map(|row| (row.for_task, row.check_id.clone())));
        let mut checks = Vec::with_capacity(due.len());
        for (for_task, check) in due {
            let row = (rows.iter()).find(|row| {
                row.for_task == for_task && row.check_id == check && row.finished_at.is_some()
            });
            let result = match row {
                None => None,
                Some(row) => {
                    let outcome = CheckOutcome::read(row.outcome.clone())?;
                    let nothing = Runs::proved_nothing(&check, outcome, row.proved_nothing);
                    Some(DueResult {
                        outcome,
                        proved_nothing: nothing == Some(true),
                        head_before: row.head_before.clone(),
                        head_after: row.head_after.clone(),
                    })
                }
            };
            checks.push(Due {
                for_task,
                check,
                result,
            });
        }
        Ok(checks)
    }

    /// What a done mark of `task` made by `by` stands over now: the checks of its latest
    /// committed attempt, else those a divided task kept.
    async fn stands_over_in(
        conn: &mut Tx,
        plan: &Plan,
        task: u32,
        by: DoneBy,
    ) -> Result<StandsOver, RunsError> {
        let latest: Option<String> = sqlx::query_scalar(
            "SELECT id FROM run_attempts WHERE workflow_id=? AND version=?
             AND task=? AND state='committed' ORDER BY number DESC LIMIT 1",
        )
        .bind(plan.id.as_str())
        .bind(plan.version)
        .bind(i64::from(task))
        .fetch_optional(&mut *conn)
        .await?;
        if let Some(id) = latest {
            let due = Self::due_in(conn, &AttemptId::from_recorded(id), task).await?;
            return Ok(Self::over_checks(&due));
        }
        let closing = Self::closing_checks_in(conn, &plan.id, plan.version, task).await?;
        Ok(if !closing.is_empty() {
            Runs::closing_state(&closing).into()
        } else if by == DoneBy::Shadows {
            StandsOver::Parts
        } else {
            StandsOver::NoCommit
        })
    }

    fn over_checks(due: &[Due]) -> StandsOver {
        if due.iter().any(|check| check.result.is_none()) {
            return StandsOver::Unchecked;
        }
        let ended = due.iter().filter_map(|check| check.result.as_ref());
        ConfirmationState::of(ended.map(|result| (result.outcome, result.proved_nothing))).into()
    }

    /// Once the last check of attempt `id` ends, a mark made over it before that says what
    /// they came to.
    pub(super) async fn settle_mark_in(conn: &mut Tx, id: &AttemptId) -> Result<(), RunsError> {
        let mark: Option<(String, i64, u32)> = sqlx::query_as(
            "SELECT m.workflow_id,m.version,m.task FROM run_attempts a
             JOIN run_task_marks m ON m.workflow_id=a.workflow_id AND m.version=a.version
              AND m.task=a.task
             WHERE a.id=? AND a.state='committed' AND m.done=1 AND m.stands_over='unchecked'
              AND NOT EXISTS (SELECT 1 FROM run_attempts n WHERE n.workflow_id=a.workflow_id
               AND n.version=a.version AND n.task=a.task AND n.state='committed'
               AND n.number>a.number)",
        )
        .bind(id.as_str())
        .fetch_optional(&mut *conn)
        .await?;
        let Some((workflow, version, task)) = mark else {
            return Ok(());
        };
        let over = Self::over_checks(&Self::due_in(conn, id, task).await?);
        sqlx::query(
            "UPDATE run_task_marks SET stands_over=? WHERE workflow_id=? AND version=? AND task=?",
        )
        .bind(over.as_str())
        .bind(workflow)
        .bind(version)
        .bind(i64::from(task))
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// The attempt a task carried into `plan` without one of its own was
    /// marked done on. Along the task's copy ancestry (Plans' lineage), the
    /// newest earlier version with a committed attempt at it gives its latest
    /// one, but only when that version's task is marked done and the mark
    /// came after that attempt committed: the mark, and the record it wrote,
    /// are then for that attempt's commit. None otherwise.
    pub async fn carried_attempt(
        &self,
        plan: &core_plans::Plan,
        task: u32,
    ) -> Result<Option<AttemptId>, RunsError> {
        let mut read = self
            .storage
            .reader()
            .begin()
            .await
            .map_err(StorageError::from)?;
        let lineage = Plans::task_lineage_in(&mut read, &plan.id, task)
            .await
            .map_err(RunsError::from_plans)?;
        let ancestors = lineage.get(1..).unwrap_or_default();
        let mut previous = plan.previous.clone();
        while let Some(workflow) = previous {
            let earlier = Plans::version_in(&mut read, &workflow)
                .await
                .map_err(RunsError::from_plans)?;
            previous = earlier.previous.clone();
            let Some(number) = earlier
                .tasks
                .iter()
                .find(|t| ancestors.contains(&t.id))
                .map(|t| t.content.number)
            else {
                continue;
            };
            // RFC 3339 texts of varying fractional length: compared as
            // instants, never as text.
            let latest: Option<(String, bool)> = sqlx::query_as(
                "SELECT a.id, COALESCE(m.done = 1
                        AND julianday(m.done_at) >= julianday(a.ended_at), 0)
                 FROM run_attempts a
                 LEFT JOIN run_task_marks m ON m.workflow_id = a.workflow_id
                   AND m.version = a.version AND m.task = a.task
                 WHERE a.workflow_id=? AND a.version=? AND a.task=? AND a.state='committed'
                 ORDER BY a.number DESC LIMIT 1",
            )
            .bind(workflow.as_str())
            .bind(earlier.version)
            .bind(i64::from(number))
            .fetch_optional(&mut *read)
            .await?;
            let Some((latest, marked_after)) = latest else {
                continue;
            };
            return Ok(marked_after.then(|| AttemptId::from_recorded(latest)));
        }
        Ok(None)
    }

    /// The code record follows the mark in its own write: done records the
    /// task's contract, without the verdict when an attempt of this version
    /// committed after `record` was read and is not the record's; not done,
    /// or no contract, removes it.
    async fn record_in(
        tx: &mut Tx,
        project: &core_projects::ProjectId,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        done: bool,
        record: Option<DoneRecord>,
    ) -> Result<(), RunsError> {
        let Some(mut record) = record.filter(|_| done) else {
            CodeRecord::forget_done_in(tx, project, workflow, version, task).await?;
            return Ok(());
        };
        let latest: Option<String> = sqlx::query_scalar(
            "SELECT id FROM run_attempts WHERE workflow_id=? AND version=?
             AND task=? AND state='committed' ORDER BY number DESC LIMIT 1",
        )
        .bind(workflow.as_str())
        .bind(version)
        .bind(i64::from(task))
        .fetch_optional(&mut *tx)
        .await?;
        // A committed attempt stays committed, so none here means the record
        // was read with none of this version's own: its attempt, if any, is
        // the one the task was carried from.
        if latest.is_some() && latest != record.attempt {
            record.verdict = None;
        }
        CodeRecord::record_done_in(tx, &record).await?;
        Ok(())
    }

    /// The unreleased attempt judged by the current mark, when `command` made it.
    async fn judged_scope(
        tx: &mut Tx,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        command: &str,
    ) -> Result<Option<(AttemptId, ThreadId)>, RunsError> {
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT a.id,a.thread_id FROM run_task_marks m
             JOIN run_attempts a ON a.id=m.judged_attempt_id
             WHERE m.workflow_id=? AND m.version=? AND m.task=? AND m.command_id=?
             AND m.done=1 AND a.released_at IS NULL",
        )
        .bind(workflow.as_str())
        .bind(version)
        .bind(i64::from(task))
        .bind(command)
        .fetch_optional(&mut *tx)
        .await?;
        Ok(row.map(|(id, thread)| {
            (
                AttemptId::from_recorded(id),
                ThreadId::from_recorded(thread),
            )
        }))
    }

    /// Where each marked or attempted task of the version stands, by its number.
    pub async fn progress_in(
        tx: &mut Tx,
        workflow: &WorkflowId,
        version: i64,
    ) -> Result<HashMap<u32, TaskAt>, RunsError> {
        let mut found: HashMap<u32, TaskAt> = HashMap::new();
        let attempts: Vec<(u32, String)> = sqlx::query_as(
            "SELECT a.task, a.state FROM run_attempts a
             WHERE a.workflow_id = ?1 AND a.version = ?2
               AND a.number = (SELECT MAX(b.number) FROM run_attempts b
                               WHERE b.workflow_id = a.workflow_id
                                 AND b.version = a.version AND b.task = a.task)
             ORDER BY a.task",
        )
        .bind(workflow.as_str())
        .bind(version)
        .fetch_all(&mut *tx)
        .await?;
        for (task, state) in attempts {
            found.entry(task).or_default().state = AttemptState::parse(&state);
        }
        let marks: Vec<MarkRow> = sqlx::query_as(
            "SELECT task, done, done_at, reason, made_by, stands_over FROM run_task_marks
             WHERE workflow_id = ? AND version = ? ORDER BY task",
        )
        .bind(workflow.as_str())
        .bind(version)
        .fetch_all(&mut *tx)
        .await?;
        // Each done task with the copy its mark was made on, which a recheck names.
        let mut done: Vec<(u32, (WorkflowId, u32))> = Vec::new();
        for row in marks {
            let task = row.task;
            if row.done {
                done.push((task, (workflow.clone(), task)));
            }
            found.entry(task).or_default().mark = Some(row.try_into()?);
        }
        // A first version has no earlier one to carry marks from.
        if version > 1 {
            let plan = Plans::version_in(tx, workflow)
                .await
                .map_err(RunsError::from_plans)?;
            for (task, carried) in Self::carried_in(tx, &plan).await? {
                done.push((task, carried.from.clone()));
                found.entry(task).or_default().mark = Some(carried.into());
            }
        }
        let versions: BTreeSet<&str> = done.iter().map(|(_, (id, _))| id.as_str()).collect();
        let lost = Self::no_longer_held_in(tx, &versions).await?;
        for (task, copy) in &done {
            if lost.contains(copy) {
                found.entry(*task).or_default().no_longer_holds = true;
            }
        }
        Ok(found)
    }
}
