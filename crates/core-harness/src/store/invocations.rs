//! Invocation writes in the transaction that owns the turn command or ending.
use super::HarnessStore;
use crate::{BegunBy, NewInvocation};
use core_db::StorageError;
use sqlx::SqliteConnection;

impl HarnessStore {
    pub(crate) async fn record_invocation_in(
        conn: &mut SqliteConnection,
        operation: &str,
        input: NewInvocation<'_>,
        ts: &str,
    ) -> Result<(), StorageError> {
        let NewInvocation {
            identity,
            settings,
            versions,
            snapshot,
            account,
            begun_by,
        } = input;
        let [
            role,
            kind,
            harness_path,
            harness_version,
            agent_path,
            agent_version,
        ] = identity;
        let standards = &versions.standards;
        let structure = standards.version.as_ref();
        let exceptions = match standards.exceptions.as_slice() {
            [] => None,
            told => Some(serde_json::to_string(told)?),
        };
        sqlx::query(
            "INSERT INTO agent_invocation
               (id, operation_id, role, harness_kind, harness_path, harness_version,
                agent_path, agent_version, requested_model, requested_mode,
                requested_effort, prompt_version,
                planner_instructions_version_id, standards_structure, standards_version,
                standards_additions_version_id, standards_exceptions, account, begun_by,
                created_at)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(operation)
        .bind(role)
        .bind(kind)
        .bind(harness_path)
        .bind(harness_version)
        .bind(agent_path)
        .bind(agent_version)
        .bind(&settings.model)
        .bind(&settings.mode)
        .bind(&settings.effort)
        .bind(&versions.prompt)
        .bind(&versions.instructions)
        .bind(structure.map_or(core_standards::Standards::DEFAULT, |v| v.id.as_str()))
        .bind(structure.map(|v| v.number))
        .bind(&standards.additions)
        .bind(exceptions)
        .bind(account.map(|a| a.as_str()))
        .bind(begun_by.as_str())
        .bind(ts)
        .execute(&mut *conn)
        .await?;
        let recorded = core_operations::Operations::get_operation_in(
            conn,
            &core_operations::OperationId::from_recorded(operation.to_owned()),
        )
        .await?;
        if let Some(thread) = recorded.thread_id {
            Self::remember_mode_in(
                conn,
                &core_threads::ThreadId::from_recorded(thread),
                kind,
                &settings.mode,
            )
            .await?;
        }
        if let Some(snapshot) = &snapshot {
            sqlx::query(
                "UPDATE agent_invocation SET usage_agent_slug=?,
                usage_provider_slug=?,usage_provider_name=?,usage_label=?,usage_preset=?
                WHERE operation_id=?",
            )
            .bind(&snapshot.agent_slug)
            .bind(&snapshot.provider_slug)
            .bind(&snapshot.provider_name)
            .bind(&snapshot.label)
            .bind(&snapshot.preset)
            .bind(operation)
            .execute(&mut *conn)
            .await?;
        }
        Ok(())
    }
    /// The CLI, the account's key and who began the turn; the empty key is unknown.
    pub(crate) async fn invocation_origin_in(
        conn: &mut SqliteConnection,
        operation: &str,
    ) -> Result<Option<(String, String, BegunBy)>, StorageError> {
        let row: Option<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT harness_kind, COALESCE(account, ''), begun_by
             FROM agent_invocation WHERE operation_id=?",
        )
        .bind(operation)
        .fetch_optional(conn)
        .await?;
        Ok(row.map(|(kind, account, by)| (kind, account, BegunBy::from_recorded(by.as_deref()))))
    }

    pub(crate) async fn observe_invocation_in(
        conn: &mut SqliteConnection,
        operation: &str,
        seen: &shadows_agent::events::TurnObservation,
    ) -> Result<(), StorageError> {
        let as_int = |v: Option<u64>| v.and_then(|n| i64::try_from(n).ok());
        sqlx::query(
            "UPDATE agent_invocation SET native_session_id=?, observed_model=?,
                context_used=?, context_window=? WHERE operation_id=?",
        )
        .bind(&seen.native_session_id)
        .bind(&seen.observed_model)
        .bind(as_int(seen.context_used))
        .bind(as_int(seen.context_window))
        .bind(operation)
        .execute(conn)
        .await?;
        Ok(())
    }
}

#[cfg(feature = "test-support")]
impl crate::Harness {
    pub async fn delete_invocation_for_test(
        conn: &mut SqliteConnection,
        operation: &str,
    ) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM agent_invocation WHERE operation_id=?")
            .bind(operation)
            .execute(conn)
            .await?;
        Ok(())
    }
    pub async fn set_invocation_pin_for_test(
        conn: &mut SqliteConnection,
        operation: &str,
        pin: Option<&str>,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE agent_invocation SET standards_additions_version_id=? WHERE operation_id=?",
        )
        .bind(pin)
        .bind(operation)
        .execute(conn)
        .await?;
        Ok(())
    }
}
