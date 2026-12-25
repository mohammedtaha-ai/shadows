//! One job: the runs of works' checks on their files together.
use core_db::Storage;
use core_workspaces::{Prepared, PreparedId, WorkspaceId};
use sqlx::Row;
use sqlx::sqlite::SqliteRow;

use super::RunsStore;
use crate::accept::{CombinedCheck, CombinedChecks};
use crate::{Attempt, RunsError, StandsOver};

const COLUMNS: &str = "r.id, r.prepared_id, r.commit_sha, r.tree, r.checks_json, r.started_at, \
    r.finished_at";

impl RunsStore {
    fn read_combined(row: SqliteRow) -> Result<CombinedChecks, RunsError> {
        let checks: Option<String> = row.try_get("checks_json")?;
        Ok(CombinedChecks {
            id: row.try_get("id")?,
            prepared: PreparedId::from_recorded(row.try_get("prepared_id")?),
            commit: row.try_get("commit_sha")?,
            tree: row.try_get("tree")?,
            started_at: row.try_get("started_at")?,
            finished_at: row.try_get("finished_at")?,
            checks: match checks {
                Some(checks) => serde_json::from_str(&checks)?,
                None => Vec::new(),
            },
        })
    }

    pub async fn combined_run(&self, id: &str) -> Result<CombinedChecks, RunsError> {
        let text = format!("SELECT {COLUMNS} FROM combined_check_run r WHERE r.id = ?");
        let row = sqlx::query(sqlx::AssertSqlSafe(text))
            .bind(id)
            .fetch_optional(self.storage.reader())
            .await?;
        Self::read_combined(row.ok_or(RunsError::NotFound)?)
    }

    /// The newest run that judged `work`.
    pub async fn combined_of(
        &self,
        work: &WorkspaceId,
    ) -> Result<Option<CombinedChecks>, RunsError> {
        let text = format!(
            "SELECT {COLUMNS} FROM combined_check_run r
               JOIN combined_check_work w ON w.run_id = r.id
              WHERE w.workspace_id = ? ORDER BY r.number DESC LIMIT 1"
        );
        let row = sqlx::query(sqlx::AssertSqlSafe(text))
            .bind(work.as_str())
            .fetch_optional(self.storage.reader())
            .await?;
        row.map(Self::read_combined).transpose()
    }

    pub async fn begin_combined(
        &self,
        prepared: &Prepared,
        due: &[(WorkspaceId, Attempt)],
    ) -> Result<String, RunsError> {
        let id = uuid::Uuid::new_v4().to_string();
        let (run, prepared) = (id.clone(), prepared.clone());
        let works: Vec<WorkspaceId> = due.iter().map(|(work, _)| work.clone()).collect();
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO combined_check_run
                           (id, project_id, number, prepared_id, commit_sha, tree, started_at)
                         SELECT ?, ?, COALESCE(MAX(number), 0) + 1, ?, ?, ?, ?
                           FROM combined_check_run WHERE project_id = ?",
                    )
                    .bind(&run)
                    .bind(prepared.project_id.as_str())
                    .bind(prepared.id.as_str())
                    .bind(&prepared.commit)
                    .bind(&prepared.tree)
                    .bind(Storage::now())
                    .bind(prepared.project_id.as_str())
                    .execute(&mut *tx)
                    .await?;
                    for work in works {
                        let add = "INSERT INTO combined_check_work (run_id, workspace_id)
                                   VALUES (?, ?)";
                        let add = sqlx::query(add).bind(&run).bind(work.as_str());
                        add.execute(&mut *tx).await?;
                    }
                    Ok::<_, RunsError>(())
                })
            })
            .await?;
        Ok(id)
    }

    pub async fn finish_combined(
        &self,
        id: &str,
        checks: &[CombinedCheck],
    ) -> Result<(), RunsError> {
        let (id, checks) = (id.to_string(), serde_json::to_string(checks)?);
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE combined_check_run SET checks_json = ?, finished_at = ?
                          WHERE id = ?",
                    )
                    .bind(checks)
                    .bind(Storage::now())
                    .bind(id)
                    .execute(tx)
                    .await?;
                    Ok::<_, RunsError>(())
                })
            })
            .await
    }

    /// Writes what the done mark of the task of `attempt` stands over.
    pub async fn set_stands_over(
        &self,
        attempt: &Attempt,
        over: StandsOver,
    ) -> Result<(), RunsError> {
        let (workflow, version) = (attempt.workflow_id.clone(), attempt.version);
        let task = i64::from(attempt.task);
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE run_task_marks SET stands_over = ?
                          WHERE workflow_id = ? AND version = ? AND task = ? AND done = 1",
                    )
                    .bind(over.as_str())
                    .bind(workflow.as_str())
                    .bind(version)
                    .bind(task)
                    .execute(tx)
                    .await?;
                    Ok::<_, RunsError>(())
                })
            })
            .await
    }

    /// The attempts at the work of a folder that ended with an accepted commit, newest first.
    pub async fn accepted_all_at(&self, work: &WorkspaceId) -> Result<Vec<Attempt>, RunsError> {
        let mut read = self.snapshot().await?;
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM run_attempts WHERE workspace_id = ? AND state = 'committed'
              ORDER BY number DESC",
        )
        .bind(work.as_str())
        .fetch_all(&mut *read)
        .await?;
        let mut found = Vec::new();
        for id in ids {
            let id = crate::AttemptId::from_recorded(id);
            found.push(Self::load(&mut read, &id).await?);
        }
        Ok(found)
    }

    /// The attempt whose task judges the result in a folder: the one that ended with an accepted
    /// commit, else the newest, whose work the person finished themselves.
    pub async fn judged_at(&self, work: &WorkspaceId) -> Result<Option<Attempt>, RunsError> {
        let mut read = self.snapshot().await?;
        let id: Option<String> = sqlx::query_scalar(
            "SELECT id FROM run_attempts WHERE workspace_id = ?
              ORDER BY state = 'committed' DESC, number DESC LIMIT 1",
        )
        .bind(work.as_str())
        .fetch_optional(&mut *read)
        .await?;
        let Some(id) = id else { return Ok(None) };
        let attempt = Self::load(&mut read, &crate::AttemptId::from_recorded(id)).await?;
        Ok(Some(attempt))
    }
}
