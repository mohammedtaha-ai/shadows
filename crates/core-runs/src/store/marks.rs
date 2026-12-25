//! A person's done marks, which `needs` links wait for, and the plan's progress they make.
use super::RunsStore;
use crate::checks::CONTRACT_CHECK;
use crate::{AttemptId, RunsError};
use code_record::{CodeRecord, DoneRecord};
use core_db::{Actor, CommandContext, Storage, StorageError, Tx};
use core_plans::{Plans, WorkflowId};
use core_threads::ThreadId;
use std::collections::BTreeMap;

/// One row of `progress`: `(task, done, done_at, state)`.
type ProgressRow = (i64, Option<bool>, Option<String>, Option<String>);

/// A done mark an earlier version carries to an unchanged task (`carried_in`).
pub(super) struct Carried {
    pub done_at: Option<String>,
    pub from_version: i64,
    /// The marked copy: its version's id and its number there.
    pub from: (WorkflowId, u32),
}

impl Carried {
    /// The reason a carried mark reads with.
    fn reason(&self) -> String {
        format!("carried from v{}", self.from_version)
    }
}

/// The command record's scope for done marks: one id names one mark command.
const MARK_SCOPE: &str = "run.mark_done";

/// What a done mark's write needs that only other services know, read before it.
pub struct DoneFacts {
    /// The code record's entry for the task, when it has a contract.
    pub record: Option<DoneRecord>,
    /// Every plan of the project, so the recheck can tell which versions are superseded.
    pub plans: Vec<core_plans::PlanId>,
}

impl RunsStore {
    /// `(done, done_at, reason)`, when the task was ever marked.
    pub async fn mark(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Option<(bool, Option<String>, Option<String>)>, RunsError> {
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
    ) -> Result<Option<(bool, Option<String>, Option<String>)>, RunsError> {
        let row: Option<(bool, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT done, done_at, reason FROM run_task_marks
             WHERE workflow_id = ? AND version = ? AND task = ?",
        )
        .bind(workflow.as_str())
        .bind(version)
        .bind(i64::from(task))
        .fetch_optional(&mut *tx)
        .await?;
        if row.is_some() {
            return Ok(row);
        }
        let plan = Plans::version_in(tx, workflow)
            .await
            .map_err(RunsError::from_plans)?;
        Ok(Self::carried_in(tx, &plan)
            .await?
            .remove(&task)
            .map(|carried| {
                let reason = carried.reason();
                (true, carried.done_at, Some(reason))
            }))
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
                let mark: Option<(bool, Option<String>)> = sqlx::query_as(
                    "SELECT done, done_at FROM run_task_marks
                     WHERE workflow_id = ? AND version = ? AND task = ?",
                )
                .bind(workflow.as_str())
                .bind(earlier.version)
                .bind(i64::from(copy.content.number))
                .fetch_optional(&mut *tx)
                .await?;
                match mark {
                    Some((true, done_at)) => {
                        carried.insert(
                            number,
                            Carried {
                                done_at,
                                from_version: earlier.version,
                                from: (workflow.clone(), copy.content.number),
                            },
                        );
                        break;
                    }
                    Some((false, _)) => break,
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
            .is_some_and(|(done, _, _)| done))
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
        let DoneFacts { record, plans } = facts;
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
                        if let Some((id, state)) = candidate {
                            if state == "running" {
                                return Err(RunsError::ChecksNotConfirmed {
                                    checks: vec![format!(
                                        "{} executor is still running",
                                        core_plans::TaskLabel(task)
                                    )],
                                });
                            }
                            let id = crate::AttemptId::from_recorded(id);
                            Self::judge_checks_in(conn, &id, task).await?;
                        }
                    }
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
                            command_id, fingerprint,reason,judged_attempt_id)
                         VALUES (?,?,?,?,?,?,?,?,?)
                         ON CONFLICT (workflow_id, version, task) DO UPDATE SET
                           done = excluded.done, done_at = excluded.done_at,
                           command_id = excluded.command_id,
                           fingerprint = excluded.fingerprint, reason=excluded.reason,
                           judged_attempt_id=excluded.judged_attempt_id",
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
                        Self::begin_recheck_in(conn, &plan, &plans, cause, command_id).await?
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
    /// expected check with no finished result. A `contract` check that could not run judged
    /// nothing, so it asks no reason.
    async fn judge_checks_in(
        conn: &mut core_db::Tx,
        id: &crate::AttemptId,
        task: u32,
    ) -> Result<(), RunsError> {
        type CheckRow = (
            u32,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        );
        let rows: Vec<CheckRow> = sqlx::query_as(
            "SELECT for_task,check_id,outcome,finished_at,head_before,head_after
             FROM run_checks WHERE attempt_id=? ORDER BY for_task,ordinal",
        )
        .bind(id.as_str())
        .fetch_all(&mut *conn)
        .await?;
        let mut expected: std::collections::BTreeSet<(u32, String)> = Self::specs_in(conn, id)
            .await?
            .into_iter()
            .map(|(for_task, _, check)| (for_task, check.id))
            .collect();
        if Self::contract_due_in(conn, id).await? {
            expected.insert((task, CONTRACT_CHECK.into()));
        }
        expected.extend(rows.iter().map(|row| (row.0, row.1.clone())));
        let (mut failed, mut missing) = (Vec::new(), Vec::new());
        for (for_task, check) in &expected {
            let name = format!("{} {check}", core_plans::TaskLabel(*for_task));
            let row = rows
                .iter()
                .find(|row| row.0 == *for_task && row.1 == *check && row.3.is_some());
            match row {
                None => missing.push(name),
                Some((_, _, outcome, _, before, after)) => {
                    let unjudged = check == CONTRACT_CHECK && outcome.as_deref() == Some("not_run");
                    if outcome.as_deref() != Some("passed") && !unjudged {
                        let moved =
                            crate::checks::HeadLine::moved(before.as_deref(), after.as_deref());
                        failed.push(format!("{name}{moved}"));
                    }
                }
            }
        }
        if !failed.is_empty() {
            let finished = rows
                .iter()
                .filter(|row| row.3.is_some())
                .map(|row| (row.4.as_deref(), row.5.as_deref()));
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

    /// The version's rows: one per marked task with `state` none, and one per
    /// attempted task with its newest attempt's state and `done` none.
    pub async fn progress_in(
        tx: &mut Tx,
        workflow: &WorkflowId,
        version: i64,
    ) -> Result<Vec<ProgressRow>, RunsError> {
        let mut rows: Vec<ProgressRow> = sqlx::query_as(
            "SELECT task, done, done_at, NULL AS state FROM run_task_marks
             WHERE workflow_id = ?1 AND version = ?2
             UNION ALL
             SELECT a.task, NULL, NULL, a.state FROM run_attempts a
             WHERE a.workflow_id = ?1 AND a.version = ?2
               AND a.number = (SELECT MAX(b.number) FROM run_attempts b
                               WHERE b.workflow_id = a.workflow_id
                                 AND b.version = a.version AND b.task = a.task)",
        )
        .bind(workflow.as_str())
        .bind(version)
        .fetch_all(&mut *tx)
        .await?;
        // A first version has no earlier one to carry marks from.
        if version > 1 {
            let plan = Plans::version_in(tx, workflow)
                .await
                .map_err(RunsError::from_plans)?;
            for (task, carried) in Self::carried_in(tx, &plan).await? {
                rows.push((i64::from(task), Some(true), carried.done_at, None));
            }
        }
        Ok(rows)
    }
}
