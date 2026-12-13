use super::ExtensionsStore;
use crate::native_access::{AccessChange, AccessSaved, StoredGrant, VerifiedGrant};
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

    /// The committed revision and every enabled decision, in one snapshot.
    pub(crate) async fn access(
        &self,
        project: &ProjectId,
        cli: NativeCli,
        profile: &str,
    ) -> Result<(i64, Vec<StoredGrant>), ExtensionsError> {
        let revision: Option<i64> = sqlx::query_scalar(
            "SELECT revision FROM native_access_revision
             WHERE project_id=? AND cli=? AND profile_id=?",
        )
        .bind(project.as_str())
        .bind(cli.tag())
        .bind(profile)
        .fetch_optional(self.storage.reader())
        .await?;
        let rows = sqlx::query(
            "SELECT item_key,role,item_revision,package_key,generation
             FROM native_extension_access
             WHERE project_id=? AND cli=? AND profile_id=? ORDER BY item_key,role",
        )
        .bind(project.as_str())
        .bind(cli.tag())
        .bind(profile)
        .fetch_all(self.storage.reader())
        .await?;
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
        Ok((revision.unwrap_or(0), saved))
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
    /// enable's package generation are rechecked in this single write.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn save_access(
        &self,
        ctx: CommandContext,
        project: ProjectId,
        cli: NativeCli,
        profile: String,
        expected_revision: i64,
        enables: Vec<VerifiedGrant>,
        disables: Vec<AccessChange>,
    ) -> Result<AccessSaved, ExtensionsError> {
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
