use super::ExtensionsStore;
use crate::{ChangeState, ExtensionsError, NativeChange, NativeCli, NativeReceipt};
use core_db::{CommandContext, Storage, Tx};
use sqlx::Row;

const SCOPE: &str = "NativeExtensions";
const KEY: &str = "global";

impl ExtensionsStore {
    pub(crate) async fn recover_native(&self) -> Result<(), ExtensionsError> {
        self.storage
            .write_txn_as(|tx| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE native_extension_change SET state='unknown',updated_at=?,
                reason='Interrupted. Check installed state.' WHERE state='running'",
                    )
                    .bind(Storage::now())
                    .execute(tx)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    pub(crate) async fn receipt(
        &self,
        cli: NativeCli,
        id: &str,
    ) -> Result<(NativeReceipt, String), ExtensionsError> {
        let row = sqlx::query(
            "SELECT profile_id,action,item_key,state,reason
            FROM native_extension_change WHERE command_id=? AND cli=?",
        )
        .bind(id)
        .bind(cli.tag())
        .fetch_optional(self.storage.reader())
        .await?
        .ok_or(ExtensionsError::NotFound)?;
        let action = serde_json::from_value(serde_json::Value::String(row.get("action")))?;
        let state = serde_json::from_value(serde_json::Value::String(row.get("state")))?;
        Ok((
            NativeReceipt {
                command_id: id.into(),
                cli,
                action,
                item_key: row.get("item_key"),
                state,
                reason: row.get("reason"),
            },
            row.get("profile_id"),
        ))
    }

    pub(crate) async fn native_replay(
        &self,
        ctx: &CommandContext,
    ) -> Result<Option<String>, ExtensionsError> {
        let mut conn = self.storage.reader().acquire().await?;
        Ok(CommandContext::classify(&mut conn, ctx, SCOPE, KEY).await?)
    }

    pub(crate) async fn claim_native(
        &self,
        cli: NativeCli,
        req: NativeChange,
        ctx: CommandContext,
    ) -> Result<bool, ExtensionsError> {
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    if CommandContext::classify(tx, &ctx, SCOPE, KEY)
                        .await?
                        .is_some()
                    {
                        return Ok(false);
                    }
                    let ts = Storage::now();
                    let added = sqlx::query(
                        "INSERT INTO native_extension_change
                (command_id,cli,profile_id,item_key,action,expected_revision,state,
                 created_at,updated_at)
                VALUES(?,?,?,?,?,?,'running',?,?) ON CONFLICT DO NOTHING",
                    )
                    .bind(&req.command_id)
                    .bind(cli.tag())
                    .bind(&req.expected_profile)
                    .bind(req.item_key)
                    .bind(req.action.tag())
                    .bind(req.expected_revision)
                    .bind(&ts)
                    .bind(&ts)
                    .execute(&mut *tx)
                    .await?;
                    if added.rows_affected() != 1 {
                        return Err(ExtensionsError::NativeConflict);
                    }
                    Self::record_native(tx, &ctx, &req.command_id).await?;
                    Ok(true)
                })
            })
            .await
    }

    async fn record_native(
        tx: &mut Tx,
        ctx: &CommandContext,
        out: &str,
    ) -> Result<(), ExtensionsError> {
        CommandContext::record_command(tx, ctx, SCOPE, KEY, "NativeChange", out, &Storage::now())
            .await?;
        Ok(())
    }

    pub(crate) async fn finish_native(
        &self,
        id: String,
        state: ChangeState,
        observation: Option<CommandContext>,
    ) -> Result<(), ExtensionsError> {
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    let previous = if let Some(ctx) = &observation {
                        if CommandContext::classify(tx, ctx, SCOPE, KEY)
                            .await?
                            .is_some()
                        {
                            return Ok(());
                        }
                        "unknown"
                    } else {
                        "running"
                    };
                    let reason = (state == ChangeState::Unknown)
                        .then_some("Could not confirm the change. Check installed state.");
                    let affected = sqlx::query(
                        "UPDATE native_extension_change
                SET state=?,reason=?,updated_at=? WHERE command_id=? AND state=?",
                    )
                    .bind(state.tag())
                    .bind(reason)
                    .bind(Storage::now())
                    .bind(&id)
                    .bind(previous)
                    .execute(&mut *tx)
                    .await?;
                    if affected.rows_affected() != 1 {
                        return Err(ExtensionsError::NativeConflict);
                    }
                    // The installed identity of the package may have changed: a later
                    // grant must be approved against what the provider shows now.
                    if matches!(
                        state,
                        ChangeState::Succeeded
                            | ChangeState::ObservedPresent
                            | ChangeState::ObservedAbsent
                    ) {
                        let (cli, profile, package): (String, String, String) = sqlx::query_as(
                            "SELECT cli,profile_id,item_key FROM native_extension_change
                             WHERE command_id=?",
                        )
                        .bind(&id)
                        .fetch_one(&mut *tx)
                        .await?;
                        sqlx::query(
                            "INSERT INTO native_package_generation
                             (cli,profile_id,package_key,generation) VALUES(?,?,?,1)
                             ON CONFLICT(cli,profile_id,package_key)
                             DO UPDATE SET generation=generation+1",
                        )
                        .bind(cli)
                        .bind(profile)
                        .bind(package)
                        .execute(&mut *tx)
                        .await?;
                    }
                    if let Some(ctx) = observation {
                        Self::record_native(tx, &ctx, &id).await?
                    }
                    Ok(())
                })
            })
            .await
    }
}
