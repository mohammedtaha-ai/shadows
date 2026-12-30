//! Test-only committed-write observation on one retained SQLite connection.
use super::{Storage, StorageError};
use sqlx::{Sqlite, pool::PoolConnection};

pub struct DatabaseWrites {
    conn: PoolConnection<Sqlite>,
}

impl DatabaseWrites {
    pub async fn observe(storage: &Storage) -> Result<DatabaseWrites, StorageError> {
        Ok(DatabaseWrites {
            conn: storage.reader().acquire().await?,
        })
    }

    pub async fn version(&mut self) -> Result<i64, StorageError> {
        Ok(sqlx::query_scalar("PRAGMA data_version")
            .fetch_one(&mut *self.conn)
            .await?)
    }
}

/// Pauses the next serialized write between commit and announcement, still holding
/// the write lock. The test can cancel the writer in that gap or let it continue.
#[derive(Clone, Default)]
pub struct CommitPause {
    committed: std::sync::Arc<tokio::sync::Notify>,
    resume: std::sync::Arc<tokio::sync::Notify>,
}

impl CommitPause {
    /// Waits until the paused write has committed.
    pub async fn committed(&self) {
        self.committed.notified().await;
    }

    pub fn resume(self) {
        self.resume.notify_one();
    }
}

impl Storage {
    pub fn pause_after_commit(&self) -> CommitPause {
        let pause = CommitPause::default();
        *self.pause.lock().expect("commit pause") = Some(pause.clone());
        pause
    }

    pub(crate) async fn hold_if_paused(&self) {
        let paused = self.pause.lock().expect("commit pause").take();
        if let Some(pause) = paused {
            pause.committed.notify_one();
            pause.resume.notified().await;
        }
    }
}
