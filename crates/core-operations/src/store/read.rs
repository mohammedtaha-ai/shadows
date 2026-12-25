use sqlx::SqliteConnection;

use crate::{OperationId, OperationRecord, Operations};
use core_runtime::RuntimeInstanceId;
use core_threads::ThreadId;

use core_db::StorageError;

type OperationRow = (
    String,
    String,
    String,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    i64,
    Option<String>,
    Option<String>,
);

/// `SELECT` of an `OperationRow` from `operation o`, then the rest of the query.
macro_rules! select_operations {
    ($rest:literal) => {
        concat!(
            "SELECT o.id, o.kind, o.status_kind, o.thread_id, o.runtime_instance_id,
                    o.outcome_json, o.failure_stage, o.failure_reason, o.interrupt_reason,
                    o.cancel_requested_at, o.created_at, o.started_at, o.finished_at,
                    (SELECT MAX(l.seq) FROM durable_event l
                      WHERE l.operation_id = o.id AND l.kind LIKE 'Operation%'),
                    o.limit_json, o.cancel_requested_by_kind
               FROM operation o ",
            $rest
        )
    };
}

impl Operations {
    pub async fn get_operation_in(
        conn: &mut SqliteConnection,
        op_id: &OperationId,
    ) -> Result<OperationRecord, StorageError> {
        let row: OperationRow = sqlx::query_as(select_operations!("WHERE o.id = ?"))
            .bind(op_id.as_str())
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(StorageError::NotFound("operation"))?;
        into_operation(row)
    }

    pub async fn list_operations_for_thread_in(
        conn: &mut SqliteConnection,
        thread_id: &ThreadId,
    ) -> Result<Vec<OperationRecord>, StorageError> {
        let rows: Vec<OperationRow> = sqlx::query_as(select_operations!(
            "JOIN durable_event e ON e.operation_id = o.id AND e.kind = 'OperationCreated'
              WHERE o.thread_id = ? ORDER BY e.seq DESC"
        ))
        .bind(thread_id.as_str())
        .fetch_all(&mut *conn)
        .await?;
        rows.into_iter().map(into_operation).collect()
    }

    /// The newest turn of every thread that has had one, by thread. Its first journal
    /// event says which is newest.
    pub async fn latest_of_threads(&self) -> Result<Vec<OperationRecord>, StorageError> {
        let rows: Vec<OperationRow> = sqlx::query_as(select_operations!(
            "WHERE o.id IN (SELECT n.id FROM (
                 SELECT t.id, MAX((SELECT MIN(e.seq) FROM durable_event e
                                    WHERE e.operation_id = t.id))
                   FROM operation t WHERE t.thread_id IS NOT NULL GROUP BY t.thread_id) n)
              ORDER BY o.thread_id"
        ))
        .fetch_all(self.store.storage.reader())
        .await?;
        rows.into_iter().map(into_operation).collect()
    }

    /// The records of `ids`, by id; an unknown one is left out.
    pub async fn records(&self, ids: &[OperationId]) -> Result<Vec<OperationRecord>, StorageError> {
        let ids: Vec<&str> = ids.iter().map(OperationId::as_str).collect();
        let rows: Vec<OperationRow> = sqlx::query_as(select_operations!(
            "WHERE o.id IN (SELECT value FROM json_each(?)) ORDER BY o.id"
        ))
        .bind(serde_json::to_string(&ids)?)
        .fetch_all(self.store.storage.reader())
        .await?;
        rows.into_iter().map(into_operation).collect()
    }

    /// The threads in a turn, Pending or Running, by id.
    pub async fn threads_in_a_turn_in(
        conn: &mut SqliteConnection,
    ) -> Result<Vec<ThreadId>, StorageError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT thread_id FROM operation
              WHERE status_kind IN ('Pending','Running') AND thread_id IS NOT NULL
              ORDER BY thread_id",
        )
        .fetch_all(conn)
        .await?;
        Ok(ids.into_iter().map(ThreadId::from_recorded).collect())
    }

    pub async fn non_terminal_operations_owned_by(
        &self,
        runtime: &RuntimeInstanceId,
    ) -> Result<Vec<OperationId>, StorageError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM operation
              WHERE runtime_instance_id = ? AND status_kind IN ('Pending','Running')
              ORDER BY id",
        )
        .bind(runtime.as_str())
        .fetch_all(self.store.storage.reader())
        .await?;
        Ok(ids.into_iter().map(OperationId::from_stored).collect())
    }
}

fn into_operation(r: OperationRow) -> Result<OperationRecord, StorageError> {
    Ok(OperationRecord {
        id: OperationId::from_stored(r.0),
        kind: r.1,
        status_kind: r.2,
        thread_id: r.3,
        runtime_instance_id: RuntimeInstanceId::from_recorded(r.4),
        outcome_json: r.5,
        failure_stage: r.6,
        failure_reason: r.7,
        interrupt_reason: r.8,
        limit: r.14.map(|cut| serde_json::from_str(&cut)).transpose()?,
        cancel_requested_at: r.9,
        cancel_requested_by: r.15,
        created_at: r.10,
        started_at: r.11,
        finished_at: r.12,
        seq: r.13,
    })
}

impl Operations {
    /// The newest Pending or Running turn, including the gap before live registration.
    pub async fn pending_or_running_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
    ) -> Result<Option<OperationId>, StorageError> {
        let id: Option<String> = sqlx::query_scalar(
            "SELECT o.id FROM operation o
             JOIN durable_event e ON e.operation_id=o.id AND e.kind='OperationCreated'
             WHERE o.thread_id=? AND o.status_kind IN ('Pending','Running') ORDER BY e.seq DESC",
        )
        .bind(thread.as_str())
        .fetch_optional(conn)
        .await?;
        Ok(id.map(OperationId::from_stored))
    }
}
