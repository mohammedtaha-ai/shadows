//! One job: reading where every project's tasks stand, in one snapshot. Bounded by the live
//! plans and the running work: no query per attempt.
use super::RunsStore;
use super::marks::Carried;
use crate::checks::CONTRACT_CHECK;
use crate::standing::{StandingAttempt, StandingTask, TaskStanding};
use crate::{AttemptId, AttemptState, RunsError};
use core_db::{StorageError, Tx};
use core_operations::{OperationId, Operations};
use core_plans::{LivePlan, Plans, WorkflowId};
use core_projects::ProjectId;
use core_threads::ThreadId;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// A task of one plan version.
type TaskKey = (WorkflowId, u32);

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    project_id: String,
    workflow_id: String,
    version: i64,
    task: u32,
    thread_id: String,
    operation_id: Option<String>,
    state: String,
    reason: Option<String>,
    started_at: String,
    ended_at: Option<String>,
    released: bool,
    conflict_at: Option<String>,
    check_failed: bool,
    report_open: bool,
    done: Option<bool>,
}

/// One snapshot and what it has read of the plans.
struct Read<'a> {
    tx: &'a mut Tx,
    live: Vec<LivePlan>,
    carried: HashMap<WorkflowId, BTreeMap<u32, Carried>>,
}

impl RunsStore {
    pub async fn standing_tasks(&self) -> Result<Vec<StandingTask>, RunsError> {
        let mut tx = self.storage.reader().begin().await?;
        let live = Plans::live_plans_in(&mut tx).await?;
        let mut read = Read {
            tx: &mut tx,
            live,
            carried: HashMap::new(),
        };
        let mut found: BTreeMap<(String, u32), StandingTask> = BTreeMap::new();
        for (row, busy) in read.attempts().await? {
            if let Some(task) = read.stands(row, busy).await? {
                found
                    .entry((task.workflow_id.as_str().to_string(), task.task))
                    .or_insert(task);
            }
        }
        for task in read
            .closings()
            .await?
            .into_iter()
            .chain(read.rechecked().await?)
        {
            found
                .entry((task.workflow_id.as_str().to_string(), task.task))
                .or_insert(task);
        }
        let mut found: Vec<StandingTask> = found.into_values().collect();
        let named: Vec<TaskKey> = found
            .iter()
            .map(|task| (task.workflow_id.clone(), task.task))
            .collect();
        let titles = Plans::task_titles_in(read.tx, &named).await?;
        tx.commit().await?;
        for (task, key) in found.iter_mut().zip(named) {
            task.title = titles
                .get(&key)
                .cloned()
                .unwrap_or_else(|| core_plans::TaskLabel(task.task).to_string());
        }
        Ok(found)
    }
}

impl Read<'_> {
    /// One attempt per task, and whether its executor is at work: the one at work when there
    /// is one, else the latest attempt of a live plan's task.
    async fn attempts(&mut self) -> Result<Vec<(Row, bool)>, RunsError> {
        let in_a_turn = Operations::threads_in_a_turn_in(self.tx).await?;
        let live: Vec<&str> = self.live.iter().map(|p| p.workflow_id.as_str()).collect();
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT a.id, a.project_id, a.workflow_id, a.version, a.task, a.thread_id,
                    a.operation_id, a.state, a.reason, a.started_at, a.ended_at,
                    a.released_at IS NOT NULL AS released, a.conflict_at,
                    EXISTS (SELECT 1 FROM run_checks c
                             WHERE c.attempt_id = a.id AND c.finished_at IS NOT NULL
                               AND c.outcome <> 'passed'
                               AND NOT (c.check_id = ? AND c.outcome = 'not_run')) AS check_failed,
                    a.id IN (SELECT r.attempt_id FROM run_author_report r
                              WHERE r.kind IN ('ended', 'conflict') AND r.acked_at IS NULL
                                AND r.attempt_id IS NOT NULL) AS report_open,
                    m.done
               FROM run_attempts a
               LEFT JOIN run_task_marks m ON m.workflow_id = a.workflow_id
                    AND m.version = a.version AND m.task = a.task
              WHERE a.state = 'running'
                 OR a.thread_id IN (SELECT value FROM json_each(?))
                 OR (a.workflow_id IN (SELECT value FROM json_each(?))
                     AND a.number = (SELECT MAX(n.number) FROM run_attempts n
                                      WHERE n.workflow_id = a.workflow_id
                                        AND n.version = a.version AND n.task = a.task))
              ORDER BY a.workflow_id, a.task, a.number DESC",
        )
        .bind(CONTRACT_CHECK)
        .bind(serde_json::to_string(&in_a_turn)?)
        .bind(serde_json::to_string(&live)?)
        .fetch_all(&mut *self.tx)
        .await?;
        let in_a_turn: HashSet<&str> = in_a_turn.iter().map(ThreadId::as_str).collect();
        let mut chosen: Vec<(Row, bool)> = Vec::with_capacity(rows.len());
        for row in rows {
            let busy = row.state == AttemptState::Running.as_str()
                || in_a_turn.contains(row.thread_id.as_str());
            match chosen.last_mut() {
                Some((last, last_busy))
                    if last.workflow_id == row.workflow_id && last.task == row.task =>
                {
                    if busy && !*last_busy {
                        (*last, *last_busy) = (row, busy);
                    }
                }
                _ => chosen.push((row, busy)),
            }
        }
        Ok(chosen)
    }

    /// Where the attempt leaves its task; `None` when nothing of it waits or runs.
    async fn stands(&mut self, row: Row, busy: bool) -> Result<Option<StandingTask>, RunsError> {
        let state = AttemptState::parse(&row.state)
            .ok_or_else(|| StorageError::Constraint(format!("run_attempts.state {}", row.state)))?;
        let workflow = WorkflowId::from_recorded(row.workflow_id.clone());
        let (standing, since) = if busy {
            (TaskStanding::Working, None)
        } else if self
            .done(&workflow, row.version, row.task, row.done)
            .await?
        {
            return Ok(None);
        } else if let Some(at) = row.conflict_at {
            (TaskStanding::Conflict, Some(at))
        } else {
            let standing = match state {
                AttemptState::Committed
                    if row.released
                        && RunsStore::additions_in(self.tx, &workflow, row.version, row.task)
                            .await?
                            >= crate::amend::ADDITIONS =>
                {
                    TaskStanding::HandedBack
                }
                AttemptState::Committed if row.report_open => TaskStanding::OutsideAuthor,
                AttemptState::Committed if row.check_failed => TaskStanding::ChecksNotPassed,
                AttemptState::Committed => TaskStanding::ToJudge,
                AttemptState::Failed | AttemptState::Interrupted => TaskStanding::Stopped {
                    state,
                    reason: row.reason,
                },
                AttemptState::Running | AttemptState::Stopped => return Ok(None),
            };
            (standing, row.ended_at)
        };
        Ok(Some(StandingTask {
            project_id: ProjectId::from_recorded(row.project_id),
            workflow_id: workflow,
            version: row.version,
            task: row.task,
            title: String::new(),
            attempt: Some(StandingAttempt {
                id: AttemptId::from_recorded(row.id),
                thread_id: ThreadId::from_recorded(row.thread_id),
                operation_id: row.operation_id.map(OperationId::from_recorded),
            }),
            standing,
            since: since.unwrap_or(row.started_at),
        }))
    }

    /// Whether the task is marked done: by its own mark, else by the one an earlier version
    /// carries to it.
    async fn done(
        &mut self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        own: Option<bool>,
    ) -> Result<bool, RunsError> {
        match own {
            Some(done) => Ok(done),
            None if version == 1 => Ok(false),
            None => Ok(self.carried(workflow).await?.contains_key(&task)),
        }
    }

    async fn carried(
        &mut self,
        workflow: &WorkflowId,
    ) -> Result<&BTreeMap<u32, Carried>, RunsError> {
        if !self.carried.contains_key(workflow) {
            let plan = Plans::version_in(self.tx, workflow)
                .await
                .map_err(RunsError::from_plans)?;
            let carried = RunsStore::carried_in(self.tx, &plan).await?;
            self.carried.insert(workflow.clone(), carried);
        }
        Ok(&self.carried[workflow])
    }

    /// Divided tasks whose parts are done and whose own checks ended without passing.
    async fn closings(&mut self) -> Result<Vec<StandingTask>, RunsError> {
        let rows: Vec<(String, i64, u32, String)> = sqlx::query_as(
            "SELECT c.workflow_id, c.version, c.task, MAX(c.finished_at)
               FROM run_closing_checks c
              WHERE NOT EXISTS (SELECT 1 FROM run_task_marks m
                                 WHERE m.workflow_id = c.workflow_id AND m.version = c.version
                                   AND m.task = c.task AND m.done = 1)
              GROUP BY c.workflow_id, c.version, c.task
             HAVING COUNT(*) = COUNT(c.finished_at)
                AND SUM(c.outcome <> 'passed'
                        AND NOT (c.check_id = ? AND c.outcome = 'not_run')) > 0
              ORDER BY c.workflow_id, c.task",
        )
        .bind(CONTRACT_CHECK)
        .fetch_all(&mut *self.tx)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(workflow, version, task, since)| {
                let plan = self
                    .live
                    .iter()
                    .find(|p| p.workflow_id.as_str() == workflow)?;
                Some(StandingTask {
                    project_id: plan.project_id.clone(),
                    workflow_id: plan.workflow_id.clone(),
                    version,
                    task,
                    title: String::new(),
                    attempt: None,
                    standing: TaskStanding::ChecksNotPassed,
                    since,
                })
            })
            .collect())
    }

    /// Done tasks that no longer hold, each with the attempt last rechecked and when. A mark
    /// carried from an earlier version is read on the live version it is carried to.
    async fn rechecked(&mut self) -> Result<Vec<StandingTask>, RunsError> {
        let rows: Vec<(String, u32, String, String, Option<String>, String)> = sqlx::query_as(
            "SELECT r.workflow_id, r.task, r.attempt_id, a.thread_id, a.operation_id,
                    MAX(r.finished_at)
               FROM run_recheck_results r JOIN run_attempts a ON a.id = r.attempt_id
              WHERE r.finished_at IS NOT NULL
              GROUP BY r.workflow_id, r.version, r.task
              ORDER BY r.workflow_id, r.task",
        )
        .fetch_all(&mut *self.tx)
        .await?;
        let versions: BTreeSet<&str> = rows.iter().map(|row| row.0.as_str()).collect();
        let lost = RunsStore::no_longer_held_in(self.tx, &versions).await?;
        if lost.is_empty() {
            return Ok(Vec::new());
        }
        let failed: HashMap<TaskKey, _> = rows
            .into_iter()
            .map(|(workflow, task, attempt, thread, operation, at)| {
                let attempt = StandingAttempt {
                    id: AttemptId::from_recorded(attempt),
                    thread_id: ThreadId::from_recorded(thread),
                    operation_id: operation.map(OperationId::from_recorded),
                };
                ((WorkflowId::from_recorded(workflow), task), (attempt, at))
            })
            .filter(|(key, _)| lost.contains(key))
            .collect();
        let mut found = Vec::new();
        for plan in self.live.clone() {
            let own = failed
                .keys()
                .filter(|(workflow, _)| *workflow == plan.workflow_id)
                .map(|key| (key.1, key.clone()));
            let mut tasks: BTreeMap<u32, TaskKey> = own.collect();
            // Only what is not on a live version can be carried to one.
            let elsewhere = failed
                .keys()
                .any(|(workflow, _)| !self.live.iter().any(|p| p.workflow_id == *workflow));
            if plan.version > 1 && elsewhere {
                for (task, carried) in self.carried(&plan.workflow_id).await? {
                    if failed.contains_key(&carried.from) {
                        tasks.insert(*task, carried.from.clone());
                    }
                }
            }
            for (task, key) in tasks {
                let (attempt, since) = failed[&key].clone();
                found.push(StandingTask {
                    project_id: plan.project_id.clone(),
                    workflow_id: plan.workflow_id.clone(),
                    version: plan.version,
                    task,
                    title: String::new(),
                    attempt: Some(attempt),
                    standing: TaskStanding::NoLongerHolds,
                    since,
                });
            }
        }
        Ok(found)
    }
}
