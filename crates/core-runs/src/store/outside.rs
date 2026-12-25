//! What attempts wrote outside the folders they worked in.
use super::{RunsStore, attempt_progress_in};
use crate::RunsError;
use crate::model::{Attempt, AttemptId};
use core_db::{Actor, Storage};
use core_plans::WorkflowId;
use sqlx::SqliteConnection;
use std::collections::HashMap;

impl RunsStore {
    /// Keeps `paths` on the attempt and journals its progress, so an open page reads them.
    pub async fn keep_outside(&self, id: &AttemptId, paths: &[String]) -> Result<(), RunsError> {
        let (id, paths) = (id.clone(), serde_json::to_string(paths)?);
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query("UPDATE run_attempts SET wrote_outside_json=? WHERE id=?")
                        .bind(paths)
                        .bind(id.as_str())
                        .execute(&mut *conn)
                        .await?;
                    attempt_progress_in(conn, &id, Actor::system(), &Storage::now()).await
                })
            })
            .await
    }

    /// What every attempt at the task of `attempt` wrote outside its folder.
    pub async fn outside_of(&self, attempt: &Attempt) -> Result<Vec<String>, RunsError> {
        let mut conn = self.storage.reader().acquire().await?;
        let task = (attempt.workflow_id.clone(), attempt.version, attempt.task);
        let mut found = Self::outside_in(&mut conn, &[task]).await?;
        Ok(found
            .drain()
            .next()
            .map_or_else(Vec::new, |(_, paths)| paths))
    }

    /// `outside_of` for each named task of a version that has any: each path once, in the order
    /// they were written.
    pub(super) async fn outside_in(
        conn: &mut SqliteConnection,
        tasks: &[(WorkflowId, i64, u32)],
    ) -> Result<HashMap<(WorkflowId, u32), Vec<String>>, RunsError> {
        let rows: Vec<(String, u32, String)> = sqlx::query_as(
            "SELECT a.workflow_id, a.task, p.value
               FROM json_each(?) n
               JOIN run_attempts a ON a.workflow_id = json_extract(n.value, '$[0]')
                    AND a.version = json_extract(n.value, '$[1]')
                    AND a.task = json_extract(n.value, '$[2]')
               JOIN json_each(a.wrote_outside_json) p
              ORDER BY a.workflow_id, a.task, a.number, p.key",
        )
        .bind(serde_json::to_string(tasks)?)
        .fetch_all(conn)
        .await?;
        let mut found: HashMap<_, Vec<String>> = HashMap::new();
        for (workflow, task, path) in rows {
            let paths = (found.entry((WorkflowId::from_recorded(workflow), task))).or_default();
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        Ok(found)
    }
}
