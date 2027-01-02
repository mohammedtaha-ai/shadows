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
        sqlx::query(
            "INSERT INTO agent_invocation
               (id, operation_id, role, harness_kind, harness_path, harness_version,
                agent_path, agent_version, requested_model, requested_mode,
                requested_effort, prompt_version,
                planner_instructions_version_id, standards_version,
                standards_additions_version_id, account, begun_by, created_at)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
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
        .bind(versions.standards)
        .bind(&versions.additions)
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
    /// Records `operation`'s invocation as `before`'s: the same CLI, model and settings, for
    /// whom that one acted.
    pub(crate) async fn repeat_invocation_in(
        conn: &mut SqliteConnection,
        before: &str,
        operation: &str,
        ts: &str,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO agent_invocation
               (id, operation_id, created_at, role, harness_kind, harness_path, harness_version,
                agent_path, agent_version, requested_model, requested_mode, requested_effort,
                prompt_version, planner_instructions_version_id, standards_version,
                standards_additions_version_id, account, begun_by, usage_agent_slug,
                usage_provider_slug, usage_provider_name, usage_label, usage_preset)
             SELECT ?, ?, ?, role, harness_kind, harness_path, harness_version,
                agent_path, agent_version, requested_model, requested_mode, requested_effort,
                prompt_version, planner_instructions_version_id, standards_version,
                standards_additions_version_id, account, begun_by, usage_agent_slug,
                usage_provider_slug, usage_provider_name, usage_label, usage_preset
             FROM agent_invocation WHERE operation_id=? ORDER BY created_at DESC, id DESC LIMIT 1",
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(operation)
        .bind(ts)
        .bind(before)
        .execute(conn)
        .await?;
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

    pub(crate) async fn record_spent_in(
        conn: &mut SqliteConnection,
        operation: &str,
        usage: &shadows_agent::events::TurnUsage,
    ) -> Result<(), StorageError> {
        let count = |n: u64| i64::try_from(n).unwrap_or(i64::MAX);
        // Codex counts what came from the cache in its input; Claude does not.
        sqlx::query(
            "UPDATE agent_invocation SET
                input_tokens = CASE harness_kind WHEN 'codex' THEN MAX(?1 - ?3, 0) ELSE ?1 END,
                output_tokens = ?2, cache_read_tokens = ?3, cache_write_tokens = ?4
              WHERE operation_id = ?5",
        )
        .bind(count(usage.input_tokens))
        .bind(count(usage.output_tokens))
        .bind(count(usage.cached_read_tokens))
        .bind(count(usage.cached_write_tokens))
        .bind(operation)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub(crate) async fn spent_in(
        conn: &mut SqliteConnection,
        operation: &str,
    ) -> Result<Option<shadows_agent::Tokens>, StorageError> {
        let row: Option<(i64, i64, i64, i64)> = sqlx::query_as(
            "SELECT input_tokens, output_tokens, cache_read_tokens, cache_write_tokens
               FROM agent_invocation WHERE operation_id = ? AND output_tokens IS NOT NULL",
        )
        .bind(operation)
        .fetch_optional(conn)
        .await?;
        let count = |n: i64| u64::try_from(n).unwrap_or_default();
        Ok(row.map(
            |(input, output, cache_read, cache_write)| shadows_agent::Tokens {
                input: count(input),
                output: count(output),
                cache_read: count(cache_read),
                cache_write: count(cache_write),
            },
        ))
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
