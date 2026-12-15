use super::ExtensionsStore;
use crate::native_access::{AccessBatch, AccessSaved, StoredGrant, StoredOff};
use crate::{ExtensionsError, NativeCli};
use core_db::{CommandContext, Storage, StorageError};
use core_projects::{ProjectId, Projects};
use sqlx::{Row, SqliteConnection};
use std::collections::HashMap;

const SCOPE: &str = "Project";

impl ExtensionsStore {
    pub(crate) async fn require_project(&self, project: &ProjectId) -> Result<(), ExtensionsError> {
        let mut conn = self.storage.reader().acquire().await?;
        Self::require_project_in(&mut conn, project).await
    }

    /// A live project's folder, as Projects stores it; NotFound otherwise.
    pub(crate) async fn project_directory(
        &self,
        project: &ProjectId,
    ) -> Result<Option<String>, ExtensionsError> {
        let mut conn = self.storage.reader().acquire().await?;
        match Projects::get_in(&mut conn, project).await {
            Ok(project) => Ok(project.directory),
            Err(StorageError::NotFound(_)) => Err(ExtensionsError::NotFound),
            Err(error) => Err(error.into()),
        }
    }

    async fn require_project_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<(), ExtensionsError> {
        match Projects::require_live_in(conn, project).await {
            Ok(()) => Ok(()),
            Err(StorageError::NotFound(_)) => Err(ExtensionsError::NotFound),
            Err(error) => Err(error.into()),
        }
    }

    /// The committed revision, every enabled decision and every skill turned off
    /// inside a granted plugin, in one snapshot.
    pub(crate) async fn access(
        &self,
        project: &ProjectId,
        cli: NativeCli,
        profile: &str,
    ) -> Result<(i64, Vec<StoredGrant>, Vec<StoredOff>), ExtensionsError> {
        let mut snapshot = self.storage.reader().begin().await?;
        let revision: Option<i64> = sqlx::query_scalar(
            "SELECT revision FROM native_access_revision
             WHERE project_id=? AND cli=? AND profile_id=?",
        )
        .bind(project.as_str())
        .bind(cli.tag())
        .bind(profile)
        .fetch_optional(&mut *snapshot)
        .await?;
        let rows = sqlx::query(
            "SELECT item_key,role,item_revision,package_key,generation
             FROM native_extension_access
             WHERE project_id=? AND cli=? AND profile_id=? ORDER BY item_key,role",
        )
        .bind(project.as_str())
        .bind(cli.tag())
        .bind(profile)
        .fetch_all(&mut *snapshot)
        .await?;
        let off_rows = sqlx::query(
            "SELECT skill_key,role,skill_revision,plugin_key
             FROM native_access_skill_off
             WHERE project_id=? AND cli=? AND profile_id=? ORDER BY plugin_key,skill_key,role",
        )
        .bind(project.as_str())
        .bind(cli.tag())
        .bind(profile)
        .fetch_all(&mut *snapshot)
        .await?;
        snapshot.commit().await?;
        let mut off = Vec::with_capacity(off_rows.len());
        for row in off_rows {
            off.push(StoredOff {
                skill_key: row.get("skill_key"),
                skill_revision: row.get("skill_revision"),
                role: serde_json::from_value(serde_json::Value::String(row.get("role")))?,
                plugin_key: row.get("plugin_key"),
            });
        }
        let mut saved = Vec::with_capacity(rows.len());
        for row in rows {
            saved.push(StoredGrant {
                item_key: row.get("item_key"),
                item_revision: row.get("item_revision"),
                role: serde_json::from_value(serde_json::Value::String(row.get("role")))?,
                package_key: row.get("package_key"),
                generation: row.get("generation"),
            });
        }
        Ok((revision.unwrap_or(0), saved, off))
    }

    /// The generation each package reached through a recorded provider change; a
    /// package without one is at its first generation.
    pub(crate) async fn generations(
        &self,
        cli: NativeCli,
        profile: &str,
        packages: &[String],
    ) -> Result<HashMap<String, i64>, ExtensionsError> {
        let mut out = HashMap::new();
        for package in packages {
            if out.contains_key(package) {
                continue;
            }
            let generation: Option<i64> = sqlx::query_scalar(
                "SELECT generation FROM native_package_generation
                 WHERE cli=? AND profile_id=? AND package_key=?",
            )
            .bind(cli.tag())
            .bind(profile)
            .bind(package)
            .fetch_optional(self.storage.reader())
            .await?;
            out.insert(package.clone(), generation.unwrap_or(0));
        }
        Ok(out)
    }

    pub(crate) async fn access_replay(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
    ) -> Result<Option<String>, ExtensionsError> {
        let mut conn = self.storage.reader().acquire().await?;
        Ok(CommandContext::classify(&mut conn, ctx, SCOPE, project.as_str()).await?)
    }

    /// Commits one batch: the optimistic revision, every deletion and every
    /// enable's package generation are rechecked in this single write. Revoking
    /// a plugin clears the skills turned off inside it for that role.
    pub(crate) async fn save_access(
        &self,
        ctx: CommandContext,
        project: ProjectId,
        cli: NativeCli,
        profile: String,
        expected_revision: i64,
        batch: AccessBatch,
    ) -> Result<AccessSaved, ExtensionsError> {
        let AccessBatch {
            enables,
            disables,
            turn_off,
            turn_on,
        } = batch;
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    if let Some(outcome) =
                        CommandContext::classify(tx, &ctx, SCOPE, project.as_str()).await?
                    {
                        return Ok(serde_json::from_str(&outcome)?);
                    }
                    Self::require_project_in(tx, &project).await?;
                    let revision: Option<i64> = sqlx::query_scalar(
                        "SELECT revision FROM native_access_revision
                         WHERE project_id=? AND cli=? AND profile_id=?",
                    )
                    .bind(project.as_str())
                    .bind(cli.tag())
                    .bind(&profile)
                    .fetch_optional(&mut *tx)
                    .await?;
                    if revision.unwrap_or(0) != expected_revision {
                        return Err(ExtensionsError::NativeConflict);
                    }
                    for grant in &enables {
                        let generation: Option<i64> = sqlx::query_scalar(
                            "SELECT generation FROM native_package_generation
                             WHERE cli=? AND profile_id=? AND package_key=?",
                        )
                        .bind(cli.tag())
                        .bind(&profile)
                        .bind(&grant.package_key)
                        .fetch_optional(&mut *tx)
                        .await?;
                        if generation.unwrap_or(0) != grant.generation {
                            return Err(ExtensionsError::NativeConflict);
                        }
                    }
                    for change in &disables {
                        let removed = sqlx::query(
                            "DELETE FROM native_extension_access WHERE project_id=? AND cli=?
                             AND profile_id=? AND item_key=? AND role=? AND item_revision=?",
                        )
                        .bind(project.as_str())
                        .bind(cli.tag())
                        .bind(&profile)
                        .bind(&change.item_key)
                        .bind(change.role.tag())
                        .bind(&change.item_revision)
                        .execute(&mut *tx)
                        .await?;
                        if removed.rows_affected() != 1 {
                            return Err(ExtensionsError::NativeConflict);
                        }
                        sqlx::query(
                            "DELETE FROM native_access_skill_off WHERE project_id=? AND cli=?
                             AND profile_id=? AND plugin_key=? AND role=?",
                        )
                        .bind(project.as_str())
                        .bind(cli.tag())
                        .bind(&profile)
                        .bind(&change.item_key)
                        .bind(change.role.tag())
                        .execute(&mut *tx)
                        .await?;
                    }
                    for change in &turn_on {
                        let removed = sqlx::query(
                            "DELETE FROM native_access_skill_off WHERE project_id=? AND cli=?
                             AND profile_id=? AND skill_key=? AND role=? AND skill_revision=?",
                        )
                        .bind(project.as_str())
                        .bind(cli.tag())
                        .bind(&profile)
                        .bind(&change.item_key)
                        .bind(change.role.tag())
                        .bind(&change.item_revision)
                        .execute(&mut *tx)
                        .await?;
                        if removed.rows_affected() != 1 {
                            return Err(ExtensionsError::NativeConflict);
                        }
                    }
                    for off in &turn_off {
                        // The plugin grant the skill is turned off inside must
                        // still be the one the batch was verified against.
                        let granted: Option<String> = sqlx::query_scalar(
                            "SELECT item_revision FROM native_extension_access WHERE project_id=?
                             AND cli=? AND profile_id=? AND item_key=? AND role=?",
                        )
                        .bind(project.as_str())
                        .bind(cli.tag())
                        .bind(&profile)
                        .bind(&off.plugin_key)
                        .bind(off.role.tag())
                        .fetch_optional(&mut *tx)
                        .await?;
                        if granted.is_none() {
                            return Err(ExtensionsError::NativeConflict);
                        }
                        let added = sqlx::query(
                            "INSERT INTO native_access_skill_off
                             (project_id,cli,profile_id,skill_key,role,skill_revision,plugin_key)
                             VALUES(?,?,?,?,?,?,?) ON CONFLICT DO NOTHING",
                        )
                        .bind(project.as_str())
                        .bind(cli.tag())
                        .bind(&profile)
                        .bind(&off.skill_key)
                        .bind(off.role.tag())
                        .bind(&off.skill_revision)
                        .bind(&off.plugin_key)
                        .execute(&mut *tx)
                        .await?;
                        if added.rows_affected() != 1 {
                            return Err(ExtensionsError::NativeConflict);
                        }
                    }
                    for grant in &enables {
                        sqlx::query(
                            "INSERT INTO native_extension_access
                             (project_id,cli,profile_id,item_key,role,item_revision,package_key,
                              generation)
                             VALUES(?,?,?,?,?,?,?,?)
                             ON CONFLICT(project_id,cli,profile_id,item_key,role) DO UPDATE SET
                              item_revision=excluded.item_revision,
                              package_key=excluded.package_key,generation=excluded.generation",
                        )
                        .bind(project.as_str())
                        .bind(cli.tag())
                        .bind(&profile)
                        .bind(&grant.item_key)
                        .bind(grant.role.tag())
                        .bind(&grant.item_revision)
                        .bind(&grant.package_key)
                        .bind(grant.generation)
                        .execute(&mut *tx)
                        .await?;
                    }
                    let revision = expected_revision + 1;
                    sqlx::query(
                        "INSERT INTO native_access_revision(project_id,cli,profile_id,revision)
                         VALUES(?,?,?,?)
                         ON CONFLICT(project_id,cli,profile_id)
                         DO UPDATE SET revision=excluded.revision",
                    )
                    .bind(project.as_str())
                    .bind(cli.tag())
                    .bind(&profile)
                    .bind(revision)
                    .execute(&mut *tx)
                    .await?;
                    let saved = AccessSaved {
                        project_id: project.clone(),
                        cli,
                        profile_id: profile,
                        revision,
                    };
                    let outcome = serde_json::to_string(&saved)?;
                    CommandContext::record_command(
                        tx,
                        &ctx,
                        SCOPE,
                        project.as_str(),
                        "AccessSaved",
                        &outcome,
                        &Storage::now(),
                    )
                    .await?;
                    Ok(saved)
                })
            })
            .await
    }
}
