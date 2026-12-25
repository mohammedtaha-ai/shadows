//! One job: the database as it was, copied beside itself before a newer program changes its shape.
//!
//! A migration has no way back, and a program older than the database refuses to open it. The
//! copy is what the person returns to.

use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use sqlx::migrate::Migrator;

use crate::StorageError;

/// How many copies stay, the latest made: each is as large as the database.
const KEPT: usize = 3;

pub(super) struct BeforeUpgrade<'a> {
    pub(super) db_path: &'a Path,
}

impl BeforeUpgrade<'_> {
    /// Copies the database when `migrations` holds one it has not had. An upgrade that cannot
    /// be copied first is refused, with nothing changed.
    pub(super) async fn keep(
        &self,
        pool: &SqlitePool,
        migrations: &Migrator,
    ) -> Result<(), StorageError> {
        let Some(version) = Self::behind(pool, migrations).await? else {
            return Ok(());
        };
        let copy = self.beside(&format!(".at-{version:04}"));
        self.copy(pool, &copy).await.map_err(|reason| {
            StorageError::Unavailable(format!(
                "this program upgrades the database, and a copy of it could not be written to \
                 {} first, so nothing was changed: {reason}",
                copy.display()
            ))
        })?;
        tracing::info!(copy = %copy.display(), version, "storage.copied_before_upgrade");
        if let Err(error) = self.let_go_of_older() {
            tracing::warn!(%error, "storage.older_copy_stays");
        }
        Ok(())
    }

    /// The migration the database stands at, or `None` when it is new or has every one.
    async fn behind(pool: &SqlitePool, migrations: &Migrator) -> Result<Option<i64>, StorageError> {
        let recorded: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema
             WHERE type = 'table' AND name = '_sqlx_migrations')",
        )
        .fetch_one(pool)
        .await?;
        if !recorded {
            return Ok(None);
        }
        let had: Vec<i64> =
            sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY version")
                .fetch_all(pool)
                .await?;
        let upgrade = migrations.iter().any(|one| !had.contains(&one.version));
        Ok(had.last().copied().filter(|_| upgrade))
    }

    /// SQLite writes the copy itself, so what the write-ahead log still holds is in it. It gets
    /// its name only once it is whole and on the disk, which `VACUUM INTO` leaves to its caller.
    async fn copy(&self, pool: &SqlitePool, copy: &Path) -> Result<(), String> {
        let unfinished = self.beside(".at-unfinished");
        match std::fs::remove_file(&unfinished) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(error.to_string());
            }
            _ => {}
        }
        let into = unfinished
            .to_str()
            .ok_or("its folder's name is unreadable")?;
        sqlx::query("VACUUM INTO ?")
            .bind(into)
            .execute(pool)
            .await
            .map_err(|error| error.to_string())?;
        std::fs::File::options()
            .write(true)
            .open(&unfinished)
            .and_then(|file| file.sync_all())
            .and_then(|()| std::fs::rename(&unfinished, copy))
            .map_err(|error| error.to_string())
    }

    fn let_go_of_older(&self) -> std::io::Result<()> {
        let folder = self
            .db_path
            .parent()
            .filter(|path| !path.as_os_str().is_empty());
        let mut copies = Vec::new();
        for entry in std::fs::read_dir(folder.unwrap_or_else(|| Path::new(".")))? {
            let entry = entry?;
            if self.is_copy(&entry.file_name().to_string_lossy()) {
                copies.push((entry.metadata()?.modified()?, entry.path()));
            }
        }
        copies.sort_unstable();
        let extra = copies.len().saturating_sub(KEPT);
        copies
            .drain(..extra)
            .try_for_each(|(_, older)| std::fs::remove_file(older))
    }

    fn is_copy(&self, name: &str) -> bool {
        let own = self
            .db_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        name.strip_prefix(&*own)
            .and_then(|rest| rest.strip_prefix(".at-"))
            .is_some_and(|version| version.bytes().all(|byte| byte.is_ascii_digit()))
    }

    /// The database's own name and `ending`, in its folder.
    fn beside(&self, ending: &str) -> PathBuf {
        let mut name = self.db_path.file_name().unwrap_or_default().to_os_string();
        name.push(ending);
        self.db_path.with_file_name(name)
    }
}
