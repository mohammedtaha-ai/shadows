//! One job, for tests only: a new database is a copy of one already migrated. Every test
//! opens its own, and applying each migration again took longer than most of the tests.

use std::path::Path;
use std::time::Duration;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

use crate::{StorageError, embedded_migrations::EmbeddedMigrations};

static READY: tokio::sync::OnceCell<Vec<u8>> = tokio::sync::OnceCell::const_new();

/// Writes the migrated database to `path` when nothing is there; one that exists is left alone.
pub(crate) async fn place(path: &Path) -> Result<(), StorageError> {
    if path.exists() {
        return Ok(());
    }
    let ready = READY.get_or_try_init(migrated).await?;
    // A folder that is missing is for the real opening to report.
    let _ = tokio::fs::write(path, ready).await;
    Ok(())
}

async fn migrated() -> Result<Vec<u8>, StorageError> {
    let path = std::env::temp_dir().join(format!("shadows-ready-{}.sqlite3", uuid::Uuid::new_v4()));
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true)
        // One file holds it all, with no log beside it.
        .journal_mode(SqliteJournalMode::Delete)
        .synchronous(SqliteSynchronous::Off)
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;
    EmbeddedMigrations::for_database(&pool)
        .await?
        .run(&pool)
        .await?;
    pool.close().await;
    let bytes = tokio::fs::read(&path).await;
    let _ = tokio::fs::remove_file(&path).await;
    bytes.map_err(|error| StorageError::Unavailable(format!("the ready test database: {error}")))
}
