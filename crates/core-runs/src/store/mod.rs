//! Runs' private persistence: attempts with their contract conflicts, their
//! saved contexts, task marks and lessons records.
//!
//! `RunsStore` is private to the crate, so its methods are `pub` only to
//! the service; no other service's write calls into it, and nothing here is
//! declared under `shared_in_transaction`.
pub(super) mod author;
mod brief;
pub(super) mod checks;
mod conductor;
mod conflict;
mod executor_choice;
mod lessons;
pub(super) mod marks;
pub(super) mod messages;
pub(super) mod places;
pub(super) mod pulls;
pub(super) mod rechecks;
mod recover;
pub(super) mod saved;
mod split;

use std::sync::Arc;

use sqlx::SqliteConnection;

use crate::model::{Attempt, AttemptId, AttemptState, Need, ProjectExecution};
use crate::repair::RepairKind;
use crate::scope::Scope;
use crate::{Runs, RunsError};
use core_db::{Actor, JournalEntry, Storage, StorageError};
use core_grants::{Grant, Grants};
use core_operations::OperationId;
use core_plans::{Plan, Plans, TaskContent, WorkflowId};
use core_projects::ProjectId;
use core_threads::ThreadId;

#[derive(sqlx::FromRow)]
struct AttemptRow {
    id: String,
    project_id: String,
    workflow_id: String,
    version: i64,
    task: i64,
    number: i64,
    thread_id: String,
    operation_id: Option<String>,
    model: String,
    harness: String,
    effort: Option<String>,
    state: String,
    commit_sha: Option<String>,
    reason: Option<String>,
    started_at: String,
    ended_at: Option<String>,
    report: Option<String>,
    addition: Option<String>,
    origin: String,
}

#[derive(sqlx::FromRow)]
struct ExecutionRow {
    id: String,
    workflow_id: String,
    version: i64,
    task: i64,
    number: i64,
    thread_id: String,
    state: String,
    harness: String,
    model: String,
    effort: Option<String>,
    started_at: String,
    ended_at: Option<String>,
}

impl TryFrom<ExecutionRow> for ProjectExecution {
    type Error = StorageError;

    fn try_from(row: ExecutionRow) -> Result<Self, Self::Error> {
        let small = |n: i64| {
            u32::try_from(n).map_err(|_| StorageError::Constraint("run_attempts number".into()))
        };
        let state = AttemptState::parse(&row.state)
            .ok_or_else(|| StorageError::Constraint(format!("run_attempts.state {}", row.state)))?;
        Ok(Self {
            id: AttemptId::from_recorded(row.id),
            workflow_id: WorkflowId::from_recorded(row.workflow_id),
            version: row.version,
            task: small(row.task)?,
            number: small(row.number)?,
            thread_id: ThreadId::from_recorded(row.thread_id),
            state,
            harness: row.harness,
            model: row.model,
            effort: row.effort,
            started_at: row.started_at,
            ended_at: row.ended_at,
            plan_title: None,
            task_title: None,
        })
    }
}

pub(super) struct RunsStore {
    storage: Arc<Storage>,
    /// When this process began: a row still open from before it was left by a stopped daemon.
    started: String,
    /// Holds the next Start between its preflight and its admission write.
    #[cfg(feature = "test-support")]
    gate: std::sync::Mutex<Option<Gate>>,
    #[cfg(feature = "test-support")]
    save_gate: std::sync::Mutex<Option<Gate>>,
    /// Holds the next save of an attempt's files between its copy and its cleaning.
    #[cfg(feature = "test-support")]
    clean_gate: std::sync::Mutex<Option<Gate>>,
}

/// A test's hold on one Start: it hears the Start arrive, then lets it go on.
#[cfg(feature = "test-support")]
struct Gate {
    reached: tokio::sync::oneshot::Sender<()>,
    release: tokio::sync::oneshot::Receiver<()>,
}

/// What Start asks the store to record.
pub(crate) struct NewAttempt {
    pub(crate) command_id: String,
    pub(crate) fingerprint: String,
    pub(crate) project: ProjectId,
    pub(crate) workflow: WorkflowId,
    pub(crate) version: i64,
    pub(crate) task: u32,
    pub(crate) writes: Vec<String>,
    /// The commit HEAD named at Start; `None` on a branch with no commit.
    pub(crate) start_head: Option<String>,
    /// The place it works in; none on the open branch.
    pub(crate) place: Option<String>,
    /// The worktree its session opens in; none for the project's own folder.
    pub(crate) folder: Option<String>,
}

/// What an addition asks the store to record on the attempt it begins.
pub(crate) struct Continued {
    pub(crate) origin: crate::AttemptOrigin,
    pub(crate) command_id: String,
    pub(crate) addition: String,
    /// The commit HEAD named when the addition was sent.
    pub(crate) start_head: Option<String>,
}

pub(crate) struct Begun {
    pub(crate) attempt: Attempt,
    /// The same command was already accepted: nothing was written.
    pub(crate) replayed: bool,
}

pub(crate) struct Marked {
    pub(crate) judged: Option<(AttemptId, ThreadId)>,
    pub(crate) recheck: Option<String>,
}

/// Journals TaskProgressChanged for `attempt`, its identities read from its run_attempts row.
async fn attempt_progress_in(
    conn: &mut SqliteConnection,
    attempt: &AttemptId,
    actor: Actor,
    at: &str,
) -> Result<(), RunsError> {
    let (project, workflow, version, task): (String, String, i64, i64) = sqlx::query_as(
        "SELECT project_id, workflow_id, version, task FROM run_attempts WHERE id = ?",
    )
    .bind(attempt.as_str())
    .fetch_one(&mut *conn)
    .await?;
    progress_event_in(
        conn,
        &project,
        &workflow,
        version,
        task,
        Some(attempt),
        actor,
        at,
    )
    .await
}

/// Journals TaskProgressChanged for a mark: attempt_id null.
async fn mark_progress_in(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    workflow: &WorkflowId,
    version: i64,
    task: u32,
    actor: Actor,
    at: &str,
) -> Result<(), RunsError> {
    let (project, workflow) = (project.as_str(), workflow.as_str());
    progress_event_in(
        conn,
        project,
        workflow,
        version,
        i64::from(task),
        None,
        actor,
        at,
    )
    .await
}

/// The event's identifier-only payload: a reader asks `progress` for the state.
#[allow(clippy::too_many_arguments)]
async fn progress_event_in(
    conn: &mut SqliteConnection,
    project: &str,
    workflow: &str,
    version: i64,
    task: i64,
    attempt: Option<&AttemptId>,
    actor: Actor,
    at: &str,
) -> Result<(), RunsError> {
    let event = JournalEntry::new("TaskProgressChanged", actor)
        .with_project(project)
        .with_payload(serde_json::json!({
            "project_id": project, "workflow_id": workflow, "version": version,
            "task": task, "attempt_id": attempt.map(AttemptId::as_str),
        }));
    JournalEntry::append_event(conn, event, at).await?;
    Ok(())
}

impl RunsStore {
    /// One read snapshot, for an answer made of several reads.
    pub async fn snapshot(&self) -> Result<sqlx::Transaction<'static, sqlx::Sqlite>, StorageError> {
        Ok(self.storage.reader().begin().await?)
    }

    /// Settles a person's Stop and records its notice obligation atomically.
    pub async fn finish_owed(&self, id: &AttemptId) -> Result<bool, RunsError> {
        let (id, ts) = (id.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let moved = sqlx::query(
                "UPDATE run_attempts SET state='stopped', reason=NULL, ended_at=?, notice_due=1
                 WHERE id=? AND state='running' AND conflict_json IS NULL",
            ).bind(&ts).bind(id.as_str()).execute(&mut *conn).await?;
                    if moved.rows_affected() == 1 {
                        attempt_progress_in(conn, &id, Actor::user("local"), &ts).await?;
                    }
                    Ok(moved.rows_affected() == 1)
                })
            })
            .await
    }
    /// Where `task` of `workflow` stands in its plan's versions: itself and each recorded
    /// ancestor, with the number it has there. A number alone names another task as well.
    async fn copies_in(
        conn: &mut SqliteConnection,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<Vec<(WorkflowId, u32)>, RunsError> {
        let lineage = Plans::task_lineage_in(conn, workflow, task)
            .await
            .map_err(RunsError::from_plans)?;
        let mut copies = vec![(workflow.clone(), task)];
        let mut next = Some(workflow.clone());
        // A version is loaded only while an ancestor is still to be found.
        while copies.len() < lineage.len()
            && let Some(id) = next.take()
        {
            let version = Plans::version_in(conn, &id)
                .await
                .map_err(RunsError::from_plans)?;
            if id != *workflow
                && let Some(copy) = version.tasks.iter().find(|t| lineage.contains(&t.id))
            {
                copies.push((id, copy.content.number));
            }
            next = version.previous;
        }
        Ok(copies)
    }

    /// The latest attempt at the task or an ancestor decides whether dirty work may be
    /// carried on.
    pub async fn last_ended(
        &self,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<Option<Attempt>, RunsError> {
        let mut read = self
            .storage
            .reader()
            .begin()
            .await
            .map_err(StorageError::from)?;
        let mut latest: Option<(String, bool, String)> = None;
        for (workflow, task) in Self::copies_in(&mut read, workflow, task).await? {
            let candidate: Option<(String, bool, String)> = sqlx::query_as(
                "SELECT id, released_at IS NOT NULL, started_at FROM run_attempts
                 WHERE workflow_id=? AND task=? ORDER BY started_at DESC, id DESC LIMIT 1",
            )
            .bind(workflow.as_str())
            .bind(i64::from(task))
            .fetch_optional(&mut *read)
            .await?;
            if let Some(candidate) = candidate
                && latest
                    .as_ref()
                    .is_none_or(|old| (&candidate.2, &candidate.0) > (&old.2, &old.0))
            {
                latest = Some(candidate);
            }
        }
        let attempt = match latest {
            Some((id, true, _)) => {
                let attempt = Self::load(&mut read, &AttemptId::from_recorded(id)).await?;
                (attempt.commit.is_none()
                    && matches!(
                        attempt.state,
                        AttemptState::Stopped | AttemptState::Interrupted | AttemptState::Failed
                    ))
                .then_some(attempt)
            }
            _ => None,
        };
        read.commit().await.map_err(StorageError::from)?;
        Ok(attempt)
    }

    /// Reads the scope state and conflict flag from one snapshot.
    pub async fn live(&self, workflows: &[WorkflowId]) -> Result<Vec<(Attempt, bool)>, RunsError> {
        let mut read = self
            .storage
            .reader()
            .begin()
            .await
            .map_err(StorageError::from)?;
        let mut result = Vec::new();
        for workflow in workflows {
            let ids: Vec<(String, bool)> = sqlx::query_as(
                "SELECT id, conflict_json IS NOT NULL FROM run_attempts
                 WHERE workflow_id=? AND released_at IS NULL ORDER BY version, task, number",
            )
            .bind(workflow.as_str())
            .fetch_all(&mut *read)
            .await?;
            for (id, conflict) in ids {
                let attempt = Self::load(&mut read, &AttemptId::from_recorded(id)).await?;
                result.push((attempt, conflict));
            }
        }
        read.commit().await.map_err(StorageError::from)?;
        result.sort_by_key(|(a, _)| (a.version, a.task, a.number));
        Ok(result)
    }

    pub fn with_storage(storage: Arc<Storage>) -> Self {
        Self {
            storage,
            started: Storage::now(),
            #[cfg(feature = "test-support")]
            gate: std::sync::Mutex::new(None),
            #[cfg(feature = "test-support")]
            save_gate: std::sync::Mutex::new(None),
            #[cfg(feature = "test-support")]
            clean_gate: std::sync::Mutex::new(None),
        }
    }

    /// Holds the next `begin_attempt` before its write: the receiver hears it
    /// arrive, and the sender lets it go on.
    #[cfg(feature = "test-support")]
    pub fn gate(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        Self::set_gate(&self.gate)
    }

    #[cfg(feature = "test-support")]
    fn set_gate(
        gate: &std::sync::Mutex<Option<Gate>>,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        let (reached, heard) = tokio::sync::oneshot::channel();
        let (go, release) = tokio::sync::oneshot::channel();
        *gate.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) =
            Some(Gate { reached, release });
        (heard, go)
    }

    /// Admission's durable checks in one read snapshot: Start's preflight.
    pub async fn admission(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<(Plan, TaskContent), RunsError> {
        let mut snapshot = (self.storage.reader().begin().await).map_err(StorageError::from)?;
        let admitted = Runs::admit_in(&mut snapshot, workflow, version, task).await?;
        snapshot.commit().await.map_err(StorageError::from)?;
        Ok(admitted)
    }

    /// Grants' check that `grant` is still live as authenticated, in one read.
    pub async fn grant_live(&self, grant: &Grant) -> Result<(), RunsError> {
        let mut read = (self.storage.reader().begin().await).map_err(StorageError::from)?;
        Grants::check_live_in(&mut read, grant).await?;
        read.commit().await.map_err(StorageError::from)?;
        Ok(())
    }

    /// The tasks `task` needs, with their marks as one read sees them.
    pub async fn needs(&self, plan: &Plan, task: u32) -> Result<Vec<Need>, RunsError> {
        let mut conn = self
            .storage
            .reader()
            .acquire()
            .await
            .map_err(StorageError::from)?;
        Runs::needs_in(&mut conn, plan, task).await
    }

    /// Changes after each commit that appended to the journal, a turn's
    /// ending among them.
    pub fn committed(&self) -> tokio::sync::watch::Receiver<i64> {
        self.storage.watch_committed()
    }

    /// The replay check, the plan's state and `needs` marks, the busy check,
    /// the overlap check and the insert are one write, so a Start cannot pass
    /// on what a concurrent Start, Draft or mark changed.
    pub async fn begin_attempt(&self, new: NewAttempt) -> Result<Begun, RunsError> {
        #[cfg(feature = "test-support")]
        Self::wait_at(&self.gate).await;
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if let Some(attempt) = Self::by_command(
                        conn,
                        &new.command_id,
                        &new.fingerprint,
                        &new.workflow,
                        new.version,
                        new.task,
                    )
                    .await?
                    {
                        return Ok(Begun {
                            attempt,
                            replayed: true,
                        });
                    }
                    Runs::admit_in(conn, &new.workflow, new.version, new.task).await?;
                    Self::check_free(conn, &new).await?;
                    let choice = Self::executor_choice_in(conn, &new.workflow, new.task)
                        .await?
                        .ok_or(RunsError::NoExecutorChoice)?;
                    let thread = core_threads::Threads::create_executor_in(
                        conn,
                        &new.project,
                        core_plans::TaskLabel(new.task).to_string(),
                        &choice.harness,
                    )
                    .await?;
                    if let Some(folder) = &new.folder {
                        core_threads::Threads::set_folder_in(conn, &thread, folder).await?;
                    }
                    let number: i64 = sqlx::query_scalar(
                        "SELECT COALESCE(MAX(number), 0) + 1 FROM run_attempts
                         WHERE workflow_id = ? AND version = ? AND task = ?",
                    )
                    .bind(new.workflow.as_str())
                    .bind(new.version)
                    .bind(i64::from(new.task))
                    .fetch_one(&mut *conn)
                    .await?;
                    let id = AttemptId::generate();
                    sqlx::query(
                        "INSERT INTO run_attempts
                           (id, project_id, workflow_id, version, task, number, thread_id,
                            model, state, writes_json, started_at, command_id, fingerprint,
                            start_head, harness, effort, place_id)
                         VALUES (?,?,?,?,?,?,?,?,'running',?,?,?,?,?,?,?,?)",
                    )
                    .bind(id.as_str())
                    .bind(new.project.as_str())
                    .bind(new.workflow.as_str())
                    .bind(new.version)
                    .bind(i64::from(new.task))
                    .bind(number)
                    .bind(thread.as_str())
                    .bind(&choice.model)
                    .bind(serde_json::to_string(&new.writes)?)
                    .bind(&ts)
                    .bind(&new.command_id)
                    .bind(&new.fingerprint)
                    .bind(&new.start_head)
                    .bind(&choice.harness)
                    .bind(&choice.effort)
                    .bind(&new.place)
                    .execute(&mut *conn)
                    .await?;
                    attempt_progress_in(conn, &id, Actor::system(), &ts).await?;
                    let task = (&new.project, &new.workflow, new.task);
                    Self::capture_in(conn, &id, task, &ts).await?;
                    let attempt = Self::load(conn, &id).await?;
                    Ok(Begun {
                        attempt,
                        replayed: false,
                    })
                })
            })
            .await
    }

    #[cfg(feature = "test-support")]
    async fn wait_at(gate: &std::sync::Mutex<Option<Gate>>) {
        let gate = gate
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(gate) = gate {
            let _ = gate.reached.send(());
            let _ = gate.release.await;
        }
    }

    /// The attempt `command` already started, read before any check that the
    /// plan's later state could change.
    pub async fn replay(
        &self,
        command: &str,
        fingerprint: &str,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Option<Attempt>, RunsError> {
        let mut conn = self
            .storage
            .reader()
            .acquire()
            .await
            .map_err(StorageError::from)?;
        Self::by_command(&mut conn, command, fingerprint, workflow, version, task).await
    }

    /// The attempt `command` started; the same id with other input is a
    /// conflict.
    async fn by_command(
        conn: &mut SqliteConnection,
        command: &str,
        fingerprint: &str,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Option<Attempt>, RunsError> {
        let row: Option<(String, String, String)> =
            sqlx::query_as("SELECT id, fingerprint, model FROM run_attempts WHERE command_id = ?")
                .bind(command)
                .fetch_optional(&mut *conn)
                .await?;
        match row {
            Some((id, seen, model)) => {
                if seen != fingerprint
                    && seen
                        != core_db::CommandContext::fingerprint(
                            "run.start",
                            &serde_json::json!({
                                "workflow": workflow, "version": version,
                                "task": task, "model": model,
                            }),
                        )
                {
                    return Err(RunsError::CommandConflict);
                }
                Ok(Some(Self::load(conn, &AttemptId::from_recorded(id)).await?))
            }
            None => Ok(None),
        }
    }

    /// The busy and overlap checks of `begin_attempt`, read without writing:
    /// what Start would answer now. Only `begin_attempt`'s write decides.
    pub async fn check_held(&self, new: &NewAttempt) -> Result<(), RunsError> {
        let mut conn = self
            .storage
            .reader()
            .acquire()
            .await
            .map_err(StorageError::from)?;
        Self::check_free(&mut conn, new).await
    }

    /// An attempt holds its scope until `released_at`, whatever its state.
    async fn check_free(conn: &mut SqliteConnection, new: &NewAttempt) -> Result<(), RunsError> {
        // Work in another folder is in nobody's way: a clash with it shows at the merge.
        let held: Vec<(i64, i64, String, String)> = sqlx::query_as(
            "SELECT task, version, workflow_id, writes_json FROM run_attempts
             WHERE project_id = ? AND released_at IS NULL AND place_id IS ?
             ORDER BY started_at, id",
        )
        .bind(new.project.as_str())
        .bind(&new.place)
        .fetch_all(&mut *conn)
        .await?;
        let same = |(task, version, workflow, _): &(i64, i64, String, String)| {
            *task == i64::from(new.task)
                && *version == new.version
                && workflow == new.workflow.as_str()
        };
        if held.iter().any(same) {
            return Err(RunsError::TaskBusy);
        }
        for (task, _, _, writes) in &held {
            let writes: Vec<String> = serde_json::from_str(writes)?;
            if Scope::may_overlap(&new.writes, &writes) {
                return Err(RunsError::Overlap {
                    task: u32::try_from(*task).unwrap_or(0),
                });
            }
        }
        Ok(())
    }

    /// The task an executor thread serves; none for a thread with no attempt (a Planner's or
    /// a question's).
    pub async fn task_of_thread(&self, thread: &ThreadId) -> Result<Option<u32>, RunsError> {
        let task: Option<i64> = sqlx::query_scalar(
            "SELECT task FROM run_attempts WHERE thread_id=? ORDER BY started_at, id LIMIT 1",
        )
        .bind(thread.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        Ok(task.and_then(|task| u32::try_from(task).ok()))
    }

    pub async fn get(&self, id: &AttemptId) -> Result<Attempt, RunsError> {
        let mut conn = self
            .storage
            .reader()
            .acquire()
            .await
            .map_err(StorageError::from)?;
        Self::load(&mut conn, id).await
    }

    async fn load(conn: &mut SqliteConnection, id: &AttemptId) -> Result<Attempt, RunsError> {
        let row: Option<AttemptRow> = sqlx::query_as(
            "SELECT id, project_id, workflow_id, version, task, number, thread_id,
                    operation_id, model, state, commit_sha, reason, started_at, ended_at,
                    report, addition, origin, harness, effort
                 FROM run_attempts WHERE id = ?",
        )
        .bind(id.as_str())
        .fetch_optional(&mut *conn)
        .await?;
        let mut attempt = row
            .map(Self::into_attempt)
            .transpose()?
            .ok_or(RunsError::NotFound)?;
        attempt.saved = Self::saved_work_in(conn, id).await?;
        Ok(attempt)
    }

    fn into_attempt(row: AttemptRow) -> Result<Attempt, StorageError> {
        let small = |n: i64| {
            u32::try_from(n).map_err(|_| StorageError::Constraint("run_attempts number".into()))
        };
        let state = AttemptState::parse(&row.state)
            .ok_or_else(|| StorageError::Constraint(format!("run_attempts.state {}", row.state)))?;
        Ok(Attempt {
            id: AttemptId::from_recorded(row.id),
            project_id: ProjectId::from_recorded(row.project_id),
            workflow_id: WorkflowId::from_recorded(row.workflow_id),
            version: row.version,
            task: small(row.task)?,
            number: small(row.number)?,
            thread_id: ThreadId::from_recorded(row.thread_id),
            operation_id: row.operation_id.map(OperationId::from_recorded),
            model: row.model,
            harness: row.harness,
            effort: row.effort,
            state,
            commit: row.commit_sha,
            reason: row.reason,
            started_at: row.started_at,
            ended_at: row.ended_at,
            report: row.report,
            addition: row.addition,
            saved: None,
            origin: serde_json::from_value(serde_json::Value::String(row.origin))
                .map_err(|e| StorageError::Constraint(e.to_string()))?,
        })
    }

    pub async fn set_operation(
        &self,
        id: &AttemptId,
        operation: &OperationId,
    ) -> Result<(), RunsError> {
        let (id, operation) = (id.clone(), operation.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query("UPDATE run_attempts SET operation_id = ? WHERE id = ?")
                        .bind(operation.as_str())
                        .bind(id.as_str())
                        .execute(&mut *conn)
                        .await?;
                    Ok(())
                })
            })
            .await
    }

    /// Leaves `Running` for `state`. Answers whether this call moved it: an
    /// attempt that already left `Running` keeps the state it has.
    pub async fn finish(
        &self,
        id: &AttemptId,
        state: AttemptState,
        reason: Option<String>,
    ) -> Result<bool, RunsError> {
        let (id, ts) = (id.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let moved = sqlx::query(
                        "UPDATE run_attempts SET state = ?, reason = ?, ended_at = ?
                         WHERE id = ? AND state = 'running'",
                    )
                    .bind(state.as_str())
                    .bind(reason)
                    .bind(&ts)
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    if moved.rows_affected() == 1 {
                        attempt_progress_in(conn, &id, Actor::system(), &ts).await?;
                    }
                    Ok(moved.rows_affected() == 1)
                })
            })
            .await
    }

    /// The latest attempt of the task `scope` names on `thread`: the one an
    /// executor grant belongs to.
    pub async fn executor_attempt(
        &self,
        thread: &ThreadId,
        scope: &core_grants::TaskScope,
    ) -> Result<Attempt, RunsError> {
        let id: Option<String> = sqlx::query_scalar(
            "SELECT id FROM run_attempts
             WHERE thread_id = ? AND workflow_id = ? AND version = ? AND task = ?
             ORDER BY number DESC LIMIT 1",
        )
        .bind(thread.as_str())
        .bind(&scope.workflow)
        .bind(scope.version)
        .bind(i64::from(scope.task))
        .fetch_optional(self.storage.reader())
        .await?;
        let id = id.ok_or(RunsError::NotFound)?;
        self.get(&AttemptId::from_recorded(id)).await
    }

    /// The `writes` the attempt was started with.
    pub async fn writes(&self, id: &AttemptId) -> Result<Vec<String>, RunsError> {
        let writes: String =
            sqlx::query_scalar("SELECT writes_json FROM run_attempts WHERE id = ?")
                .bind(id.as_str())
                .fetch_optional(self.storage.reader())
                .await?
                .ok_or(RunsError::NotFound)?;
        Ok(serde_json::from_str(&writes)?)
    }

    /// The commit HEAD named when the attempt started.
    pub async fn start_head(&self, id: &AttemptId) -> Result<Option<String>, RunsError> {
        let head: Option<Option<String>> =
            sqlx::query_scalar("SELECT start_head FROM run_attempts WHERE id = ?")
                .bind(id.as_str())
                .fetch_optional(self.storage.reader())
                .await?;
        head.ok_or(RunsError::NotFound)
    }

    /// Records the accepted commit and report: a `Running` attempt with no
    /// accepted conflict becomes `Committed`. Answers whether this call moved
    /// it; one that left `Running` or took a conflict meanwhile keeps its
    /// state, so a report and a conflict have one winner.
    pub async fn record_report(
        &self,
        id: &AttemptId,
        sha: &str,
        report: &str,
        checks: Vec<(u32, usize, core_plans::TaskCheck, crate::ReportedCheck)>,
    ) -> Result<bool, RunsError> {
        let (id, sha, report) = (id.clone(), sha.to_string(), report.to_string());
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let moved = sqlx::query(
                        "UPDATE run_attempts
                         SET state = 'committed', commit_sha = ?, report = ?, ended_at = ?
                         WHERE id = ? AND state = 'running' AND conflict_json IS NULL",
                    )
                    .bind(&sha)
                    .bind(&report)
                    .bind(&ts)
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    let accepted = moved.rows_affected() == 1;
                    if accepted {
                        attempt_progress_in(conn, &id, Actor::system(), &ts).await?;
                        for (task, ordinal, check, reported) in checks {
                            sqlx::query(
                                "INSERT INTO run_checks
                                 (attempt_id, for_task, check_id, ordinal, run_json, folder,
                                  reported, reported_note) VALUES (?,?,?,?,?,?,?,?)",
                            )
                            .bind(id.as_str())
                            .bind(i64::from(task))
                            .bind(&check.id)
                            .bind(ordinal as i64)
                            .bind(serde_json::to_string(&check.run)?)
                            .bind(&check.folder)
                            .bind(serde_json::to_value(reported.outcome)?.as_str().unwrap())
                            .bind(&reported.note)
                            .execute(&mut *conn)
                            .await?;
                        }
                    }
                    Ok(accepted)
                })
            })
            .await
    }

    /// The attempt's session cannot write any more: its scope is free.
    pub async fn release(&self, id: &AttemptId) -> Result<(), RunsError> {
        let (id, ts) = (id.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE run_attempts SET released_at = ?
                         WHERE id = ? AND released_at IS NULL",
                    )
                    .bind(&ts)
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// The task's latest attempt when it is committed and still holds its
    /// scope: the one waiting for the Planner's judgment.
    pub async fn awaiting(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Option<(AttemptId, ThreadId)>, RunsError> {
        let row: Option<(String, String, String, Option<String>)> = sqlx::query_as(
            "SELECT id, state, thread_id, released_at FROM run_attempts
             WHERE workflow_id = ? AND version = ? AND task = ?
             ORDER BY number DESC LIMIT 1",
        )
        .bind(workflow.as_str())
        .bind(version)
        .bind(i64::from(task))
        .fetch_optional(self.storage.reader())
        .await?;
        Ok(match row {
            Some((id, state, thread, None)) if state == AttemptState::Committed.as_str() => Some((
                AttemptId::from_recorded(id),
                ThreadId::from_recorded(thread),
            )),
            _ => None,
        })
    }

    /// How many of the task's attempts, from the newest down, carry an
    /// addition before the first that does not (the one a Start began).
    pub async fn additions_since_start(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<u32, RunsError> {
        let additions: Vec<String> = sqlx::query_scalar(
            "SELECT origin FROM run_attempts
             WHERE workflow_id = ? AND version = ? AND task = ? ORDER BY number DESC",
        )
        .bind(workflow.as_str())
        .bind(version)
        .bind(i64::from(task))
        .fetch_all(self.storage.reader())
        .await?;
        let count = additions
            .iter()
            .take_while(|a| a.as_str() != "start")
            .filter(|a| a.as_str() == "planner")
            .count();
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    /// One write: `previous`, committed and still holding its scope, is
    /// released into a new `Running` attempt on the same thread carrying the
    /// addition. Any other `previous` is `NotAwaiting`; a version that may no
    /// longer start work keeps its scope with `previous` and answers why.
    pub async fn continue_attempt(
        &self,
        previous: &AttemptId,
        next: Continued,
    ) -> Result<Attempt, RunsError> {
        let (previous, ts) = (previous.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if next.origin == crate::AttemptOrigin::Checks {
                        let replay: Option<String> =
                            sqlx::query_scalar("SELECT id FROM run_attempts WHERE command_id = ?")
                                .bind(&next.command_id)
                                .fetch_optional(&mut *conn)
                                .await?;
                        if let Some(id) = replay {
                            return Self::load(conn, &AttemptId::from_recorded(id)).await;
                        }
                    }
                    type Row = (i64, String, Option<String>, String, i64, String);
                    let row: Option<Row> = sqlx::query_as(
                        "SELECT task, state, released_at, workflow_id, version, project_id
                         FROM run_attempts WHERE id = ?",
                    )
                    .bind(previous.as_str())
                    .fetch_optional(&mut *conn)
                    .await?;
                    let (task, state, released, workflow, version, project) =
                        row.ok_or(RunsError::NotFound)?;
                    if state != AttemptState::Committed.as_str() || released.is_some() {
                        return Err(RunsError::NotAwaiting {
                            task: u32::try_from(task).unwrap_or(0),
                        });
                    }
                    let workflow = WorkflowId::from_recorded(workflow);
                    let execution = Plans::execution_plan_in(conn, &workflow, version)
                        .await
                        .map_err(RunsError::from_plans)?;
                    if let Some(refusal) = execution.refusal {
                        return Err(refusal.into());
                    }
                    sqlx::query("UPDATE run_attempts SET released_at = ? WHERE id = ?")
                        .bind(&ts)
                        .bind(previous.as_str())
                        .execute(&mut *conn)
                        .await?;
                    let id = AttemptId::generate();
                    sqlx::query(
                        "INSERT INTO run_attempts
                           (id, project_id, workflow_id, version, task, number, thread_id,
                            model, state, writes_json, started_at, command_id, fingerprint,
                            start_head, addition, origin, harness, effort, place_id)
                         SELECT ?, p.project_id, p.workflow_id, p.version, p.task,
                                (SELECT MAX(o.number) + 1 FROM run_attempts o
                                 WHERE o.workflow_id = p.workflow_id
                                   AND o.version = p.version AND o.task = p.task),
                                p.thread_id, p.model, 'running', p.writes_json, ?, ?,
                                'amend', ?, ?, ?, p.harness, p.effort, p.place_id
                         FROM run_attempts p WHERE p.id = ?",
                    )
                    .bind(id.as_str())
                    .bind(&ts)
                    .bind(&next.command_id)
                    .bind(&next.start_head)
                    .bind(&next.addition)
                    .bind(serde_json::to_value(next.origin)?.as_str().unwrap())
                    .bind(previous.as_str())
                    .execute(&mut *conn)
                    .await?;
                    let project = ProjectId::from_recorded(project);
                    let task = u32::try_from(task).unwrap_or(0);
                    attempt_progress_in(conn, &id, Actor::system(), &ts).await?;
                    Self::capture_in(conn, &id, (&project, &workflow, task), &ts).await?;
                    Self::load(conn, &id).await
                })
            })
            .await
    }

    /// A new `Running` attempt that carries on the session of `previous`, a done task's, to mend
    /// its branch. Nobody is told of its end: the branch's page says it.
    pub(crate) async fn begin_repair(
        &self,
        previous: &Attempt,
        kind: RepairKind,
        prompt: &str,
        start_head: Option<String>,
    ) -> Result<Attempt, RunsError> {
        let (previous, prompt, ts) = (previous.id.clone(), prompt.to_string(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let id = AttemptId::generate();
                    let begun = sqlx::query(
                        "INSERT INTO run_attempts
                           (id, project_id, workflow_id, version, task, number, thread_id,
                            model, state, writes_json, started_at, command_id, fingerprint,
                            start_head, addition, origin, harness, effort, place_id, repair,
                            notice_sent_at)
                         SELECT ?1, p.project_id, p.workflow_id, p.version, p.task,
                                (SELECT MAX(o.number) + 1 FROM run_attempts o
                                 WHERE o.workflow_id = p.workflow_id
                                   AND o.version = p.version AND o.task = p.task),
                                p.thread_id, p.model, 'running', ?2, ?3, 'repair-' || ?1,
                                'repair', ?4, ?5, 'checks', p.harness, p.effort, p.place_id, ?6, ?3
                         FROM run_attempts p WHERE p.id = ?7 AND NOT EXISTS
                           (SELECT 1 FROM run_attempts b
                             WHERE b.place_id = p.place_id AND b.released_at IS NULL)",
                    )
                    .bind(id.as_str())
                    // What a merge, a check or a review asks for may be in any file.
                    .bind(r#"["**"]"#)
                    .bind(&ts)
                    .bind(&start_head)
                    .bind(&prompt)
                    .bind(kind.as_str())
                    .bind(previous.as_str())
                    .execute(&mut *conn)
                    .await?;
                    if begun.rows_affected() == 0 {
                        return Err(RunsError::TaskBusy);
                    }
                    let attempt = Self::load(conn, &id).await?;
                    attempt_progress_in(conn, &id, Actor::system(), &ts).await?;
                    let task = (&attempt.project_id, &attempt.workflow_id, attempt.task);
                    Self::capture_in(conn, &id, task, &ts).await?;
                    Ok(attempt)
                })
            })
            .await
    }

    pub(crate) async fn repair_kind(
        &self,
        id: &AttemptId,
    ) -> Result<Option<RepairKind>, RunsError> {
        let kind: Option<Option<String>> =
            sqlx::query_scalar("SELECT repair FROM run_attempts WHERE id=?")
                .bind(id.as_str())
                .fetch_optional(self.storage.reader())
                .await?;
        Ok(kind.flatten().map(|kind| RepairKind::from_stored(&kind)))
    }

    pub async fn work_begun(&self, project: &ProjectId) -> Result<bool, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM run_attempts WHERE project_id=?)")
                .bind(project.as_str())
                .fetch_one(self.storage.reader())
                .await?,
        )
    }

    pub async fn project_executions(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<ProjectExecution>, RunsError> {
        let rows: Vec<ExecutionRow> = sqlx::query_as(
            "SELECT id, workflow_id, version, task, number, thread_id, state,
                    harness, model, effort, started_at, ended_at
             FROM run_attempts
             WHERE project_id = ?1 AND (state = 'running' OR id IN (
                 SELECT id FROM run_attempts WHERE project_id = ?1 AND state <> 'running'
                 ORDER BY substr(started_at, 1, 19) ||
                          substr(rtrim(substr(started_at, 21), 'Z') || '000000000', 1, 9) DESC,
                          id DESC
                 LIMIT 20
             ))
             ORDER BY (state = 'running') DESC,
                      substr(started_at, 1, 19) ||
                      substr(rtrim(substr(started_at, 21), 'Z') || '000000000', 1, 9) DESC,
                      id DESC",
        )
        .bind(project.as_str())
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(ProjectExecution::try_from)
            .collect::<Result<_, _>>()?)
    }

    /// A task's attempts, newest first.
    pub async fn attempts(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Vec<Attempt>, RunsError> {
        let mut read = (self.storage.reader().begin().await).map_err(StorageError::from)?;
        let rows: Vec<AttemptRow> = sqlx::query_as(
            "SELECT id, project_id, workflow_id, version, task, number, thread_id,
                    operation_id, model, state, commit_sha, reason, started_at, ended_at,
                    report, addition, origin, harness, effort
             FROM run_attempts
             WHERE workflow_id = ? AND version = ? AND task = ? ORDER BY number DESC",
        )
        .bind(workflow.as_str())
        .bind(version)
        .bind(i64::from(task))
        .fetch_all(&mut *read)
        .await?;
        let mut attempts = Vec::with_capacity(rows.len());
        for row in rows {
            let mut attempt = Self::into_attempt(row)?;
            attempt.saved = Self::saved_work_in(&mut read, &attempt.id).await?;
            attempts.push(attempt);
        }
        read.commit().await.map_err(StorageError::from)?;
        Ok(attempts)
    }
}
