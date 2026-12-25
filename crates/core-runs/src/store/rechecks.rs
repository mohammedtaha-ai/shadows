//! Durable recheck batches and their per-check results.
use super::{RunsStore, checks::Finished};
use crate::checks::CONTRACT_CHECK;
use crate::{AttemptId, RunsError};
use core_db::{Actor, JournalEntry, Storage, Tx};
use core_grants::GrantId;
use core_plans::{Plan, PlanId, Plans, TaskCheck, TaskContext, WorkflowId};
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(sqlx::FromRow)]
pub(crate) struct Batch {
    pub id: String,
    pub project_id: String,
    pub cause_workflow_id: String,
    pub cause_version: i64,
    pub cause_task: u32,
    /// Asked for by the person or a Planner, not begun by a done mark.
    pub asked: bool,
    /// The asking Planner's thread; none when the person asked or a mark began it.
    pub asker_thread_id: Option<String>,
    /// The asking external agent's grant; none unless one asked.
    pub asker_grant_id: Option<String>,
    pub finished_at: Option<String>,
    pub notice_json: Option<String>,
    pub notice_sent_at: Option<String>,
}

/// A batch as the plan page reads it.
#[derive(sqlx::FromRow)]
pub(crate) struct LastBatch {
    pub id: String,
    pub cause_workflow_id: String,
    pub cause_version: i64,
    pub cause_task: u32,
    pub asked: bool,
    pub asker_thread_id: Option<String>,
    pub created_at: String,
    pub finished_at: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(crate) struct ResultRow {
    pub attempt_id: String,
    pub workflow_id: String,
    pub version: i64,
    pub task: u32,
    pub check_id: String,
    pub run_json: String,
    pub outcome: Option<String>,
    pub proved_nothing: Option<bool>,
    pub exit_code: Option<i32>,
    pub head: Option<String>,
    pub output: Option<String>,
    pub truncated: bool,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub basis_json: Option<String>,
}

/// What a recheck must know of the project's done tasks that other services hold.
pub struct DoneTasks {
    /// Every plan of the project, so the recheck can tell which versions are superseded.
    pub plans: Vec<PlanId>,
    /// The workspaces whose results the project's own folder does not hold.
    pub outside: Vec<String>,
}

/// What began a recheck batch.
pub(crate) enum RecheckCause {
    /// The done mark of this task, which completed its plan version.
    Mark(u32),
    /// The person (both none), a Planner's thread or an external agent's grant asked for it.
    Asked(Option<core_threads::ThreadId>, Option<GrantId>),
}

/// Journals `kind` (RecheckStarted or RecheckFinished) for batch `id`, identifiers only.
async fn recheck_event_in(conn: &mut Tx, kind: &str, id: &str, at: &str) -> Result<(), RunsError> {
    let (project, workflow): (String, String) =
        sqlx::query_as("SELECT project_id,cause_workflow_id FROM run_rechecks WHERE id=?")
            .bind(id)
            .fetch_one(&mut *conn)
            .await?;
    let event = JournalEntry::new(kind, Actor::system())
        .with_project(&project)
        .with_payload(serde_json::json!({
            "project_id": project, "workflow_id": workflow, "recheck_id": id,
        }));
    JournalEntry::append_event(conn, event, at).await?;
    Ok(())
}

impl RunsStore {
    /// Whether every task of `plan` is marked done, as `conn` sees it.
    pub(super) async fn plan_complete_in(conn: &mut Tx, plan: &Plan) -> Result<bool, RunsError> {
        let done: Vec<u32> = sqlx::query_scalar(
            "SELECT task FROM run_task_marks WHERE workflow_id=? AND version=? AND done=1
             ORDER BY task",
        )
        .bind(plan.id.as_str())
        .bind(plan.version)
        .fetch_all(&mut *conn)
        .await?;
        let carried = Self::carried_in(conn, plan).await?;
        Ok(plan.tasks.iter().all(|task| {
            done.contains(&task.content.number) || carried.contains_key(&task.content.number)
        }))
    }

    /// A requested recheck of `plan`'s project under `command`: a replay answers the batch the
    /// first call began (none when there was nothing to recheck) and false, other input is a
    /// conflict.
    pub async fn ask_recheck(
        &self,
        command: core_db::CommandContext,
        plan: Plan,
        done: DoneTasks,
        asker: Option<core_threads::ThreadId>,
        asker_grant: Option<GrantId>,
    ) -> Result<(Option<String>, bool), RunsError> {
        const SCOPE: &str = "run.recheck";
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let seen = core_db::CommandContext::classify(conn, &command, SCOPE, "")
                        .await
                        .map_err(|error| match error {
                            core_db::StorageError::CommandConflict => RunsError::CommandConflict,
                            other => other.into(),
                        })?;
                    // A replay answers what this command recorded: its batch id, or empty when
                    // it found nothing to recheck.
                    if let Some(recorded) = seen {
                        return Ok((Some(recorded).filter(|id| !id.is_empty()), false));
                    }
                    let id = Self::begin_recheck_in(
                        conn,
                        &plan,
                        &done,
                        RecheckCause::Asked(asker, asker_grant),
                        &command.command_id,
                    )
                    .await?;
                    let target = id.clone().unwrap_or_default();
                    let ts = Storage::now();
                    core_db::CommandContext::record_command(
                        conn,
                        &command,
                        SCOPE,
                        "",
                        "run_recheck",
                        &target,
                        &ts,
                    )
                    .await?;
                    Ok((id, true))
                })
            })
            .await
    }

    pub(super) async fn begin_recheck_in(
        conn: &mut Tx,
        plan: &Plan,
        done: &DoneTasks,
        cause: RecheckCause,
        command: &str,
    ) -> Result<Option<String>, RunsError> {
        let (cause_task, asked, asker, asker_grant) = match cause {
            RecheckCause::Mark(task) => (Some(task), false, None, None),
            RecheckCause::Asked(asker, grant) => (None, true, asker, grant),
        };
        let superseded = Self::superseded_in(conn, &done.plans).await?;
        // Every done task of the project, in any plan and version: a done task is in the
        // project when one of its attempts ran there, and one with no attempt has no checks.
        // One whose accepted result waits outside the project's folder is left out below.
        let marks: Vec<(String, i64, u32, Option<String>)> = sqlx::query_as(
            "SELECT m.workflow_id,m.version,m.task,m.judged_attempt_id FROM run_task_marks m
             WHERE m.done=1 AND EXISTS (SELECT 1 FROM run_attempts a
               WHERE a.workflow_id=m.workflow_id AND a.version=m.version AND a.task=m.task
               AND a.project_id=?)
             ORDER BY m.workflow_id,m.version,m.task",
        )
        .bind(plan.project_id.as_str())
        .fetch_all(&mut *conn)
        .await?;
        let mut pending = Vec::new();
        for (workflow, version, task, judged) in marks {
            let workflow = WorkflowId::from_recorded(workflow);
            if (workflow == plan.id && Some(task) == cause_task)
                || superseded.contains(&(workflow.as_str().to_string(), task))
            {
                continue;
            }
            let attempt =
                match judged {
                    Some(id) => Some(id),
                    None => sqlx::query_scalar::<_, String>(
                        "SELECT id FROM run_attempts WHERE workflow_id=? AND version=? AND task=?
                     AND commit_sha IS NOT NULL ORDER BY number DESC LIMIT 1",
                    )
                    .bind(workflow.as_str())
                    .bind(version)
                    .bind(i64::from(task))
                    .fetch_optional(&mut *conn)
                    .await?,
                };
            let Some(attempt) = attempt else {
                continue;
            };
            let apart: Option<String> =
                sqlx::query_scalar("SELECT workspace_id FROM run_attempts WHERE id=?")
                    .bind(&attempt)
                    .fetch_one(&mut *conn)
                    .await?;
            if apart.is_some_and(|id| done.outside.contains(&id)) {
                continue;
            }
            let json: Option<String> = sqlx::query_scalar(
                "SELECT context_json FROM run_attempt_context WHERE attempt_id=?",
            )
            .bind(&attempt)
            .fetch_optional(&mut *conn)
            .await?;
            let Some(json) = json else {
                continue;
            };
            let context: TaskContext = serde_json::from_str(&json)?;
            if let Some(contract) = context.task.contract {
                let own = contract.checks.len();
                for (ordinal, check) in contract.checks.into_iter().enumerate() {
                    pending.push((
                        attempt.clone(),
                        workflow.clone(),
                        version,
                        task,
                        ordinal,
                        check,
                    ));
                }
                // The contract check is rechecked when the judged attempt had one, after the
                // task's own checks.
                let contract_row: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM run_checks
                     WHERE attempt_id=? AND for_task=? AND check_id=?)",
                )
                .bind(&attempt)
                .bind(i64::from(task))
                .bind(CONTRACT_CHECK)
                .fetch_one(&mut *conn)
                .await?;
                if contract_row {
                    let check = TaskCheck {
                        id: CONTRACT_CHECK.into(),
                        ..TaskCheck::default()
                    };
                    pending.push((attempt.clone(), workflow.clone(), version, task, own, check));
                }
            }
        }
        if pending.is_empty() {
            return Ok(None);
        }
        let (id, now) = (uuid::Uuid::new_v4().to_string(), Storage::now());
        sqlx::query(
            "INSERT INTO run_rechecks (id,project_id,plan_id,cause_workflow_id,cause_version,
             cause_task,cause_command,created_at,asked,asker_thread_id,asker_grant_id)
             VALUES (?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(&id)
        .bind(plan.project_id.as_str())
        .bind(plan.plan_id.as_str())
        .bind(plan.id.as_str())
        .bind(plan.version)
        .bind(i64::from(cause_task.unwrap_or(0)))
        .bind(command)
        .bind(&now)
        .bind(asked)
        .bind(asker.as_ref().map(|thread| thread.as_str().to_string()))
        .bind(asker_grant.as_ref().map(|grant| grant.as_str().to_string()))
        .execute(&mut *conn)
        .await?;
        for (attempt, workflow, version, task, ordinal, check) in pending {
            sqlx::query(
                "INSERT INTO run_recheck_results (recheck_id,attempt_id,workflow_id,version,
                 task,check_id,ordinal,run_json,folder) VALUES (?,?,?,?,?,?,?,?,?)",
            )
            .bind(&id)
            .bind(attempt)
            .bind(workflow.as_str())
            .bind(version)
            .bind(i64::from(task))
            .bind(&check.id)
            .bind(ordinal as i64)
            .bind(serde_json::to_string(&check)?)
            .bind(&check.folder)
            .execute(&mut *conn)
            .await?;
        }
        recheck_event_in(conn, "RecheckStarted", &id, &now).await?;
        Ok(Some(id))
    }

    pub async fn recheck_batch(&self, id: &str) -> Result<Batch, RunsError> {
        Ok(sqlx::query_as(
            "SELECT id,project_id,cause_workflow_id,cause_version,cause_task,asked,
             asker_thread_id,asker_grant_id,finished_at,notice_json,notice_sent_at
             FROM run_rechecks WHERE id=?",
        )
        .bind(id)
        .fetch_one(self.storage.reader())
        .await?)
    }

    /// Whether batch `id` exists (outer) and when it finished (inner, none while it runs).
    pub async fn recheck_finished(&self, id: &str) -> Result<Option<Option<String>>, RunsError> {
        Ok(
            sqlx::query_scalar("SELECT finished_at FROM run_rechecks WHERE id=?")
                .bind(id)
                .fetch_optional(self.storage.reader())
                .await?,
        )
    }

    /// The project's newest batch and its rows counted by outcome, in one read.
    pub async fn last_recheck(
        &self,
        project: &str,
    ) -> Result<Option<(LastBatch, crate::RecheckCounts)>, RunsError> {
        // One read transaction: the batch and its counts come from the same snapshot.
        let mut read = self.storage.reader().begin().await?;
        let Some(batch) = sqlx::query_as::<_, LastBatch>(
            "SELECT id,cause_workflow_id,cause_version,cause_task,asked,asker_thread_id,
             created_at,finished_at FROM run_rechecks WHERE project_id=?
             ORDER BY created_at DESC,id DESC LIMIT 1",
        )
        .bind(project)
        .fetch_optional(&mut *read)
        .await?
        else {
            return Ok(None);
        };
        let counts: Vec<(Option<String>, bool, u32)> = sqlx::query_as(
            "SELECT CASE WHEN finished_at IS NULL THEN NULL ELSE outcome END AS o,
                    outcome IS 'passed' AND proved_nothing IS 1 AS idle,COUNT(*)
             FROM run_recheck_results WHERE recheck_id=? GROUP BY o,idle ORDER BY o,idle",
        )
        .bind(&batch.id)
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        let mut total = crate::RecheckCounts::default();
        for (outcome, idle, n) in counts {
            let slot = match outcome.as_deref() {
                None => &mut total.unfinished,
                Some("passed") if idle => &mut total.proved_nothing,
                Some("passed") => &mut total.passed,
                Some("failed") => &mut total.failed,
                Some("timed_out") => &mut total.timed_out,
                Some("inconclusive") => &mut total.inconclusive,
                Some(_) => &mut total.not_run,
            };
            *slot += n;
        }
        Ok(Some((batch, total)))
    }

    pub async fn recheck_rows(&self, id: &str) -> Result<Vec<ResultRow>, RunsError> {
        Ok(sqlx::query_as(
            "SELECT attempt_id,workflow_id,version,task,check_id,run_json,outcome,proved_nothing,
             exit_code,head,output,truncated,started_at,finished_at,basis_json
             FROM run_recheck_results
             WHERE recheck_id=? ORDER BY workflow_id,version,task,ordinal,attempt_id",
        )
        .bind(id)
        .fetch_all(self.storage.reader())
        .await?)
    }

    /// The done tasks a newer version of their plan marks done too: the newest mark stands
    /// for the task, so an older version's checks are not run again.
    async fn superseded_in(
        conn: &mut Tx,
        plans: &[PlanId],
    ) -> Result<BTreeSet<(String, u32)>, RunsError> {
        let mut plan_of = BTreeMap::<String, String>::new();
        for plan in plans {
            for (workflow, _) in Plans::version_ids_in(conn, plan)
                .await
                .map_err(|e| RunsError::Unavailable(e.to_string()))?
            {
                plan_of.insert(workflow.as_str().to_string(), plan.as_str().to_string());
            }
        }
        if plan_of.is_empty() {
            return Ok(BTreeSet::new());
        }
        // Only the selected plans' versions: other projects' history is never read here.
        let workflows = serde_json::to_string(&plan_of.keys().collect::<Vec<_>>())?;
        let marks: Vec<(String, i64, u32)> = sqlx::query_as(
            "SELECT workflow_id,version,task FROM run_task_marks
             WHERE done=1 AND workflow_id IN (SELECT value FROM json_each(?))",
        )
        .bind(workflows)
        .fetch_all(&mut *conn)
        .await?;
        let mut newest = BTreeMap::<(&str, u32), i64>::new();
        for (workflow, version, task) in &marks {
            if let Some(plan) = plan_of.get(workflow) {
                let entry = newest.entry((plan.as_str(), *task)).or_insert(*version);
                *entry = (*entry).max(*version);
            }
        }
        Ok(marks
            .iter()
            .filter(|(workflow, version, task)| {
                plan_of
                    .get(workflow)
                    .and_then(|plan| newest.get(&(plan.as_str(), *task)))
                    .is_some_and(|newest| newest > version)
            })
            .map(|(workflow, _, task)| (workflow.clone(), *task))
            .collect())
    }

    /// Whether the same check of the same task did not pass either in the latest earlier batch
    /// that ran it: such a failure was told already, and is told again only after a pass. A
    /// row with no start belongs to a batch that stopped and told nothing.
    /// A `contract` row that could not run is skipped, so a server down once hides nothing.
    pub async fn failed_before(&self, batch: &str, row: &ResultRow) -> Result<bool, RunsError> {
        let previous: Option<Option<String>> = sqlx::query_scalar(
            "SELECT r.outcome FROM run_recheck_results r
             JOIN run_rechecks b ON b.id=r.recheck_id
             JOIN run_rechecks cur ON cur.id=?
             WHERE r.workflow_id=? AND r.task=? AND r.check_id=? AND r.finished_at IS NOT NULL
               AND r.started_at IS NOT NULL
               AND NOT (r.check_id='contract' AND r.outcome='not_run')
               AND (b.created_at<cur.created_at OR (b.created_at=cur.created_at AND b.id<cur.id))
             ORDER BY b.created_at DESC,b.id DESC LIMIT 1",
        )
        .bind(batch)
        .bind(&row.workflow_id)
        .bind(i64::from(row.task))
        .bind(&row.check_id)
        .fetch_optional(self.storage.reader())
        .await?;
        Ok(previous.is_some_and(|outcome| outcome.as_deref() != Some("passed")))
    }

    pub async fn start_recheck(
        &self,
        batch: &str,
        attempt: &AttemptId,
        check: &TaskCheck,
    ) -> Result<(), RunsError> {
        let (batch, attempt, check) = (batch.to_string(), attempt.clone(), check.id.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE run_recheck_results SET started_at=?
                WHERE recheck_id=? AND attempt_id=? AND check_id=? AND finished_at IS NULL",
                    )
                    .bind(Storage::now())
                    .bind(batch)
                    .bind(attempt.as_str())
                    .bind(check)
                    .execute(&mut *conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    pub async fn finish_recheck(
        &self,
        batch: &str,
        attempt: &AttemptId,
        check: &str,
        result: Finished,
    ) -> Result<(), RunsError> {
        let (batch, attempt, check) = (batch.to_string(), attempt.clone(), check.to_string());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE run_recheck_results SET outcome=?,exit_code=?,head=?,output=?,
                truncated=?,foreign_leftovers=?,proved_nothing=?,basis_json=?,finished_at=?
                WHERE recheck_id=? AND attempt_id=? AND check_id=?",
                    )
                    .bind(serde_json::to_value(result.outcome)?.as_str().unwrap())
                    .bind(result.exit_code)
                    .bind(result.head)
                    .bind(result.output)
                    .bind(result.truncated)
                    .bind(result.foreign_leftovers)
                    .bind(result.proved_nothing)
                    .bind(crate::Basis::written(result.basis.as_ref())?)
                    .bind(Storage::now())
                    .bind(batch)
                    .bind(attempt.as_str())
                    .bind(check)
                    .execute(&mut *conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    pub async fn finish_batch(&self, id: &str, notice: Option<String>) -> Result<(), RunsError> {
        let id = id.to_string();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move { Self::finish_batch_in(conn, &id, notice).await })
            })
            .await
    }

    /// Ends batch `id` after its worker failed: every row not yet finished becomes
    /// `not_run` with `reason` as its output, and the batch finishes with no notice. It told
    /// nothing, so its rows that did not pass lose their start: `failed_before` skips them
    /// and the next batch tells what it finds.
    pub async fn abandon_batch(&self, id: &str, reason: String) -> Result<(), RunsError> {
        let id = id.to_string();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE run_recheck_results SET outcome='not_run',output=?,finished_at=?
                         WHERE recheck_id=? AND finished_at IS NULL",
                    )
                    .bind(reason)
                    .bind(Storage::now())
                    .bind(&id)
                    .execute(&mut *conn)
                    .await?;
                    sqlx::query(
                        "UPDATE run_recheck_results SET started_at=NULL
                         WHERE recheck_id=? AND outcome<>'passed'",
                    )
                    .bind(&id)
                    .execute(&mut *conn)
                    .await?;
                    Self::finish_batch_in(conn, &id, None).await
                })
            })
            .await
    }

    pub(super) async fn finish_batch_in(
        conn: &mut Tx,
        id: &str,
        notice: Option<String>,
    ) -> Result<(), RunsError> {
        let at = Storage::now();
        let tasks: Vec<(String, String, i64, u32)> = sqlx::query_as(
            "SELECT DISTINCT b.project_id,r.workflow_id,r.version,r.task
             FROM run_recheck_results r JOIN run_rechecks b ON b.id=r.recheck_id
             WHERE r.recheck_id=? ORDER BY r.workflow_id,r.version,r.task",
        )
        .bind(id)
        .fetch_all(&mut *conn)
        .await?;
        let versions: BTreeSet<&str> = tasks.iter().map(|(_, id, ..)| id.as_str()).collect();
        let before = Self::no_longer_held_in(conn, &versions).await?;
        let moved = sqlx::query(
            "UPDATE run_rechecks SET finished_at=?,notice_json=?
             WHERE id=? AND finished_at IS NULL",
        )
        .bind(&at)
        .bind(notice)
        .bind(id)
        .execute(&mut *conn)
        .await?
        .rows_affected();
        if moved > 0 {
            recheck_event_in(conn, "RecheckFinished", id, &at).await?;
            let now = Self::no_longer_held_in(conn, &versions).await?;
            for (project, workflow, version, task) in &tasks {
                let key = (WorkflowId::from_recorded(workflow.clone()), *task);
                if before.contains(&key) != now.contains(&key) {
                    let project = core_projects::ProjectId::from_recorded(project.clone());
                    let actor = Actor::system();
                    super::mark_progress_in(conn, &project, &key.0, *version, *task, actor, &at)
                        .await?;
                }
            }
        }
        Ok(())
    }

    /// Of the tasks of `versions` marked done there, those with a check that did not pass in
    /// their project's newest recheck that ran to its end, and that nobody marked again since.
    /// A `contract` check that could not run says nothing against a task.
    pub(super) async fn no_longer_held_in(
        conn: &mut Tx,
        versions: &BTreeSet<&str>,
    ) -> Result<HashSet<(WorkflowId, u32)>, RunsError> {
        if versions.is_empty() {
            return Ok(HashSet::new());
        }
        let rows: Vec<(String, u32)> = sqlx::query_as(
            "SELECT DISTINCT m.workflow_id,m.task FROM run_task_marks m
             JOIN run_recheck_results r ON r.workflow_id=m.workflow_id AND r.version=m.version
              AND r.task=m.task
             JOIN run_rechecks b ON b.id=r.recheck_id
             WHERE m.workflow_id IN (SELECT value FROM json_each(?)) AND m.done=1
              AND m.done_at<=b.created_at
              AND r.outcome<>'passed' AND NOT (r.check_id=? AND r.outcome='not_run')
              AND b.id=(SELECT n.id FROM run_rechecks n
                WHERE n.project_id=b.project_id AND n.finished_at IS NOT NULL
                 AND NOT EXISTS (SELECT 1 FROM run_recheck_results x
                                 WHERE x.recheck_id=n.id AND x.started_at IS NULL)
                ORDER BY n.created_at DESC,n.id DESC LIMIT 1)
             ORDER BY m.workflow_id,m.task",
        )
        .bind(serde_json::to_string(versions)?)
        .bind(CONTRACT_CHECK)
        .fetch_all(conn)
        .await?;
        Ok((rows.into_iter())
            .map(|(workflow, task)| (WorkflowId::from_recorded(workflow), task))
            .collect())
    }

    pub async fn recheck_sent(&self, id: &str) -> Result<(), RunsError> {
        let (id, at) = (id.to_string(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move { Self::recheck_sent_in(conn, &id, &at).await })
            })
            .await
    }

    /// Settles batch `id`'s notice inside `conn`; a second settle keeps the first time.
    pub(super) async fn recheck_sent_in(
        conn: &mut Tx,
        id: &str,
        at: &str,
    ) -> Result<(), RunsError> {
        sqlx::query(
            "UPDATE run_rechecks SET notice_sent_at=COALESCE(notice_sent_at,?)
             WHERE id=?",
        )
        .bind(at)
        .bind(id)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// The batches of `project` still running.
    pub async fn running_rechecks(&self, project: &str) -> Result<Vec<Batch>, RunsError> {
        Ok(sqlx::query_as(
            "SELECT id,project_id,cause_workflow_id,cause_version,cause_task,asked,
             asker_thread_id,asker_grant_id,finished_at,notice_json,notice_sent_at
             FROM run_rechecks WHERE project_id=? AND finished_at IS NULL ORDER BY created_at,id",
        )
        .bind(project)
        .fetch_all(self.storage.reader())
        .await?)
    }

    pub async fn unfinished_rechecks(&self) -> Result<Vec<String>, RunsError> {
        Ok(sqlx::query_scalar(
            "SELECT id FROM run_rechecks WHERE finished_at IS NULL OR
            (notice_json IS NOT NULL AND notice_sent_at IS NULL) ORDER BY created_at,id",
        )
        .fetch_all(self.storage.reader())
        .await?)
    }
}
