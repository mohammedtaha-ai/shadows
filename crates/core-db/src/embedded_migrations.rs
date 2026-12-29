//! Validate embedded migrations against the recorded SQLite catalog.
use sqlx::migrate::{Migration, Migrator};
use sqlx::{AssertSqlSafe, SqlSafeStr, SqlitePool};

pub(super) struct EmbeddedMigrations;

impl EmbeddedMigrations {
    pub(super) async fn for_database(pool: &SqlitePool) -> Result<Migrator, sqlx::Error> {
        let canonical = sqlx::migrate!("./migrations");
        let recorded: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema
         WHERE type = 'table' AND name = '_sqlx_migrations')",
        )
        .fetch_one(pool)
        .await?;
        if !recorded {
            return Ok(canonical);
        }
        // RC14 and upstream assigned different meanings to subsequent versions.
        let rc14: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM _sqlx_migrations
             WHERE version=123 AND description='workspaces')",
        )
        .fetch_one(pool)
        .await?;
        if rc14 {
            return Err(sqlx::Error::Protocol(
                "Elon RC14 database detected. Keep this \
                database with RC14 and use a separate Shadows database. No automatic \
                conversion is available."
                    .into(),
            ));
        }
        let applied: Option<Vec<u8>> =
            sqlx::query_scalar("SELECT checksum FROM _sqlx_migrations WHERE version = 29")
                .fetch_optional(pool)
                .await?;
        let Some(applied) = applied else {
            return Ok(canonical);
        };
        let profiles = canonical
            .iter()
            .find(|migration| migration.version == 29)
            .expect("embedded profiles migration exists");
        // Only newline conversion of this embedded SQL is accepted. SQLx still checks
        // every checksum and dirty migration; no applied record or user row is changed.
        let windows_sql = profiles
            .sql
            .as_str()
            .replace("\r\n", "\n")
            .replace('\n', "\r\n");
        let windows = Migration::new(
            profiles.version,
            profiles.description.clone(),
            profiles.migration_type,
            AssertSqlSafe(windows_sql).into_sql_str(),
            profiles.no_tx,
        );
        if windows.checksum.as_ref() != applied.as_slice() {
            return Ok(canonical);
        }
        Ok(Migrator::with_migrations(
            canonical
                .iter()
                .map(|migration| {
                    if migration.version == 29 {
                        windows.clone()
                    } else {
                        migration.clone()
                    }
                })
                .collect(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn rc14_history_is_left_alone() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        EmbeddedMigrations::for_database(&pool)
            .await
            .unwrap()
            .run(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time)
             VALUES(123,'workspaces',true,x'00',0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let Err(error) = EmbeddedMigrations::for_database(&pool).await else {
            panic!("RC14 accepted")
        };
        assert!(error.to_string().contains("Elon RC14"));
        assert_eq!(
            sqlx::query_scalar::<_, String>(
                "SELECT description FROM _sqlx_migrations WHERE version=123"
            )
            .fetch_one(&pool)
            .await
            .unwrap(),
            "workspaces"
        );
    }
}
