//! One job: the migrated database a test starts from, made once for each test program and copied.
//!
//! Running every migration takes seconds in a debug build, and each of several hundred tests opens
//! a database of its own. The copy still goes through `Storage::open`, which checks every migration.

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use tokio::sync::Mutex;

use crate::StorageError;
use crate::embedded_migrations::EmbeddedMigrations;

static MADE: Mutex<Option<Vec<u8>>> = Mutex::const_new(None);

pub(super) struct Template;

impl Template {
    /// Puts a migrated database at `db_path` when nothing is there yet. A path that cannot be
    /// written is left to the open that follows, which says why.
    pub(super) async fn place(db_path: &Path) -> Result<(), StorageError> {
        let mut made = MADE.lock().await;
        let writable = db_path.parent().is_some_and(Path::is_dir);
        if db_path.exists() || !writable {
            return Ok(());
        }
        if made.is_none() {
            *made = Some(Self::make().await?);
        }
        let bytes = made.as_deref().unwrap_or_default();
        std::fs::write(db_path, bytes).map_err(Self::unavailable)
    }

    async fn make() -> Result<Vec<u8>, StorageError> {
        let folder =
            std::env::temp_dir().join(format!("shadows-template-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).map_err(Self::unavailable)?;
        let path = folder.join("template.sqlite3");
        let options = SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;
        EmbeddedMigrations::for_database(&pool)
            .await?
            .run(&pool)
            .await?;
        // The last connection to close moves the write-ahead log into the file.
        pool.close().await;
        let bytes = std::fs::read(&path).map_err(Self::unavailable)?;
        // A leftover folder is only clutter in the build cache's own temp folder.
        let _ = std::fs::remove_dir_all(&folder);
        Ok(bytes)
    }

    fn unavailable(error: std::io::Error) -> StorageError {
        StorageError::Unavailable(format!("test database template: {error}"))
    }
}
