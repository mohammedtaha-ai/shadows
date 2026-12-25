//! SQL for what each item's own check answered on this computer.
use super::{COMMAND_SCOPE, ExtensionsStore};
use crate::{ExtensionKind, ExtensionsError, NotRun, TriedState};
use core_db::CommandContext;
use sqlx::Row;

/// One check's answer, by the content it ran over.
#[derive(Clone)]
pub(crate) struct TrialResult {
    pub(crate) kind: ExtensionKind,
    pub(crate) name: String,
    pub(crate) digest: String,
    pub(crate) outcome: TriedState,
    pub(crate) reason: Option<NotRun>,
    pub(crate) output: Option<String>,
    pub(crate) system: String,
    pub(crate) started_at: String,
    pub(crate) took_ms: i64,
}

fn outcome(state: TriedState) -> Result<&'static str, ExtensionsError> {
    match state {
        TriedState::Passed => Ok("passed"),
        TriedState::Failed => Ok("failed"),
        TriedState::CouldNotRun => Ok("could_not_run"),
        // It is read from two contents, never the answer of one check.
        TriedState::EarlierVersion => Err(ExtensionsError::Invalid("not an outcome".into())),
    }
}

impl ExtensionsStore {
    /// A plugin's or a skill's name; an MCP server holds no files to try.
    pub(crate) async fn item_name(
        &self,
        kind: ExtensionKind,
        id: &str,
    ) -> Result<String, ExtensionsError> {
        sqlx::query_scalar("SELECT name FROM aylul_extension WHERE id = ? AND kind = ?")
            .bind(id)
            .bind(kind.as_str())
            .fetch_optional(self.storage.reader())
            .await?
            .ok_or(ExtensionsError::NotFound)
    }

    /// The answers of one item, or of every item: an item's newest first.
    pub(crate) async fn trials(
        &self,
        item: Option<(ExtensionKind, &str)>,
    ) -> Result<Vec<TrialResult>, ExtensionsError> {
        let rows = sqlx::query(
            "SELECT * FROM extension_trial
             WHERE ?1 IS NULL OR (kind = ?1 AND name = ?2)
             ORDER BY kind, name, started_at DESC, digest",
        )
        .bind(item.map(|(kind, _)| kind.as_str()))
        .bind(item.map(|(_, name)| name))
        .fetch_all(self.storage.reader())
        .await?;
        rows.into_iter()
            .map(|row| {
                Ok(TrialResult {
                    kind: match row.get::<&str, _>("kind") {
                        "plugin" => ExtensionKind::Plugin,
                        _ => ExtensionKind::Skill,
                    },
                    name: row.get("name"),
                    digest: row.get("digest"),
                    outcome: match row.get::<&str, _>("outcome") {
                        "passed" => TriedState::Passed,
                        "failed" => TriedState::Failed,
                        _ => TriedState::CouldNotRun,
                    },
                    reason: row
                        .get::<Option<&str>, _>("reason_json")
                        .map(serde_json::from_str)
                        .transpose()?,
                    output: row.get("output"),
                    system: row.get("system"),
                    started_at: row.get("started_at"),
                    took_ms: row.get("took_ms"),
                })
            })
            .collect()
    }

    pub(crate) async fn trial_replays(
        &self,
        command: &CommandContext,
    ) -> Result<bool, ExtensionsError> {
        let mut read = self.storage.reader().acquire().await?;
        let (scope, key) = COMMAND_SCOPE;
        let recorded = CommandContext::classify(&mut read, command, scope, key).await?;
        Ok(recorded.is_some())
    }

    /// Records the command, with the answer when it is the one that ran the check.
    pub(crate) async fn save_trial(
        &self,
        command: CommandContext,
        result: Option<TrialResult>,
    ) -> Result<(), ExtensionsError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let (scope, key) = COMMAND_SCOPE;
                    if CommandContext::classify(conn, &command, scope, key)
                        .await?
                        .is_some()
                    {
                        return Ok(());
                    }
                    if let Some(result) = result {
                        let reason = result.reason.as_ref().map(serde_json::to_string);
                        sqlx::query(
                            "INSERT OR REPLACE INTO extension_trial
                               (kind, name, digest, outcome, reason_json, output, system,
                                started_at, took_ms)
                             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                        )
                        .bind(result.kind.as_str())
                        .bind(result.name)
                        .bind(result.digest)
                        .bind(outcome(result.outcome)?)
                        .bind(reason.transpose()?)
                        .bind(result.output)
                        .bind(result.system)
                        .bind(result.started_at)
                        .bind(result.took_ms)
                        .execute(&mut *conn)
                        .await?;
                    }
                    Ok(Self::record(conn, &command, "tried").await?)
                })
            })
            .await
    }
}
