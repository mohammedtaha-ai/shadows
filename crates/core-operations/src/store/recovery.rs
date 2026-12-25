use super::transition::{Before, Transition};
use crate::{OperationId, Operations, ReconcileReport};
use core_db::{Actor, StorageError};
use core_runtime::{Runtime, RuntimeInstanceId};
use sqlx::SqliteConnection;

impl Operations {
    /// Interrupts, inside the caller's write, every operation that another runtime left open.
    pub async fn recover_in(
        conn: &mut SqliteConnection,
        current: &RuntimeInstanceId,
        ts: &str,
    ) -> Result<Recovered, StorageError> {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT o.id, o.status_kind, o.runtime_instance_id
               FROM operation o
              WHERE o.status_kind IN ('Pending','Running')
                AND o.runtime_instance_id <> ?
              ORDER BY o.id",
        )
        .bind(current.as_str())
        .fetch_all(&mut *conn)
        .await?;

        let mut report = ReconcileReport::default();
        let mut transitions = Vec::new();
        for (op_id, status, owner) in rows {
            let stop_kind = Runtime::stop_kind_in(conn, &owner).await?;
            let op_id = OperationId::from_stored(op_id);
            let reason = match status.as_str() {
                "Pending" => "PreviousRuntimeEndedBeforeStart",
                _ => "PreviousRuntimeEndedDuringRun",
            };
            let before = Before::read_before(conn, &op_id).await?;
            let affected = sqlx::query(
                "UPDATE operation
                    SET status_kind = 'Interrupted',
                        interrupt_reason = ?,
                        finished_at = ?
                  WHERE id = ? AND status_kind = ? AND runtime_instance_id <> ?",
            )
            .bind(reason)
            .bind(ts)
            .bind(op_id.as_str())
            .bind(&status)
            .bind(current.as_str())
            .execute(&mut *conn)
            .await?
            .rows_affected();
            if affected == 0 {
                continue;
            }
            transitions.push(
                Transition::record(
                    conn,
                    &op_id,
                    Before::existed(before)?,
                    "Interrupted",
                    Transition::event(
                        "OperationInterrupted",
                        Actor::system(),
                        Some(serde_json::json!({ "reason": reason })),
                    ),
                    ts,
                )
                .await?
                .with_detail(reason.to_string()),
            );
            report.interrupted.push(op_id.clone());
            if stop_kind.as_deref() == Some("Graceful") {
                report.anomalies.push(op_id);
            }
        }
        Ok(Recovered {
            runtime: current.clone(),
            report,
            transitions,
        })
    }
}

/// What one recovery interrupted, for its caller to log once its write is committed.
#[must_use]
pub struct Recovered {
    pub report: ReconcileReport,
    runtime: RuntimeInstanceId,
    transitions: Vec<Transition>,
}

impl Recovered {
    pub fn log(&self) {
        for transition in &self.transitions {
            transition.log();
        }
        let ReconcileReport {
            interrupted,
            anomalies,
        } = &self.report;
        tracing::info!(
            runtime_instance_id = %self.runtime,
            interrupted = interrupted.len(), anomalies = anomalies.len(),
            "recovery.reconcile"
        );
        for op in anomalies {
            tracing::error!(operation_id = %op,
                "recovery.anomaly: a Graceful runtime owned a non-terminal operation");
        }
    }
}
