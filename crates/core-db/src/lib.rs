//! Shared SQLite lifetime and serialized persistence.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use futures_core::future::BoxFuture;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Connection, SqliteConnection, SqlitePool};
use tokio::sync::{Mutex, watch};

mod command;
mod derive;
mod embedded_migrations;
mod error;
mod id;
mod journal;
#[cfg(feature = "test-support")]
mod ready_database;
#[cfg(feature = "test-support")]
mod write_observer;

pub use error::StorageError;
#[cfg(feature = "test-support")]
pub use write_observer::{CommitPause, DatabaseWrites};

/// The SQLx connection borrowed by one serialized write.
pub type Tx = SqliteConnection;

pub use command::CommandContext;
pub use derive::Anchor;
pub use journal::{Actor, Causation, JournalEntry};

const MAX_SEQ: &str = "SELECT MAX(seq) FROM durable_event";

/// One serialized BEGIN IMMEDIATE writer plus a WAL reader pool.
pub struct Storage {
    read: SqlitePool,
    write: Arc<Mutex<Option<SqliteConnection>>>,
    committed: Arc<watch::Sender<i64>>,
    #[cfg(feature = "test-support")]
    pause: std::sync::Mutex<Option<CommitPause>>,
}

impl Storage {
    /// The time a row records, in UTC with all nine fraction digits: fixed width, so readers
    /// may order and compare these strings as text.
    pub fn now() -> String {
        Self::format_time(time::OffsetDateTime::now_utc())
    }

    /// `at` spelled as [`Storage::now`] spells it.
    pub fn format_time(at: time::OffsetDateTime) -> String {
        let fixed = time::macros::format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:9]Z"
        );
        at.to_offset(time::UtcOffset::UTC)
            .format(&fixed)
            .expect("a UTC time always formats")
    }

    /// A stored RFC3339 time as nanoseconds since the Unix epoch, whatever its fraction
    /// width: rows written before the fixed width trim trailing zeros, so compare these.
    pub fn instant(text: &str) -> Result<i128, StorageError> {
        time::OffsetDateTime::parse(text, &time::format_description::well_known::Rfc3339)
            .map(time::OffsetDateTime::unix_timestamp_nanos)
            .map_err(|_| StorageError::Unavailable(format!("stored time is unreadable: {text}")))
    }

    /// The folder that holds the database, and the files services keep beside it.
    pub fn data_dir(&self) -> std::path::PathBuf {
        self.reader()
            .connect_options()
            .get_filename()
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    }

    pub async fn open(db_path: &Path) -> Result<Self, StorageError> {
        #[cfg(feature = "test-support")]
        ready_database::place(db_path).await?;
        // The path as given: a URL would percent-decode it and stop at a `?`.
        let opts = SqliteConnectOptions::new()
            .filename(db_path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_millis(5000));
        // A test's database need not outlive a power cut.
        #[cfg(feature = "test-support")]
        let opts = opts.synchronous(sqlx::sqlite::SqliteSynchronous::Off);

        // A page of a grown project reads some thousand database pages again and again; 16 MB
        // keeps them in memory (SQLite's own default is 2).
        let read = SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(opts.clone().pragma("cache_size", "-16000"))
            .await?;

        embedded_migrations::EmbeddedMigrations::for_database(&read)
            .await?
            .run(&read)
            .await?;

        let write = SqliteConnection::connect_with(&opts).await?;
        let highest: Option<i64> = sqlx::query_scalar(MAX_SEQ).fetch_one(&read).await?;

        Ok(Self {
            read,
            write: Arc::new(Mutex::new(Some(write))),
            committed: Arc::new(watch::channel(highest.unwrap_or(0)).0),
            #[cfg(feature = "test-support")]
            pause: std::sync::Mutex::new(None),
        })
    }

    pub fn reader(&self) -> &SqlitePool {
        &self.read
    }

    /// Releases every database connection before its directory can be removed.
    pub async fn close(&self) -> Result<(), StorageError> {
        let result = {
            let mut writer = self.write.lock().await;
            match writer.take() {
                Some(connection) => connection.close().await.map_err(StorageError::from),
                None => Ok(()),
            }
        };
        // Reader holders may still attempt writes before returning their connection.
        // Release the writer lock so those attempts can observe closed storage.
        self.read.close().await;
        result
    }

    pub fn watch_committed(&self) -> watch::Receiver<i64> {
        self.committed.subscribe()
    }

    // Publish while retaining the write lock: the announced sequence belongs to
    // a completed commit, and concurrent writers cannot overtake its notification.
    // False when the sequence could not be read.
    async fn publish_committed(
        committed: &watch::Sender<i64>,
        conn: &mut SqliteConnection,
    ) -> bool {
        match sqlx::query_scalar::<_, Option<i64>>(MAX_SEQ)
            .fetch_one(&mut *conn)
            .await
        {
            Ok(Some(seq)) => {
                committed.send_if_modified(|current| {
                    let raised = seq > *current;
                    if raised {
                        *current = seq;
                    }
                    raised
                });
                true
            }
            Ok(None) => true,
            Err(error) => {
                tracing::warn!(
                    %error,
                    "storage.publish_committed_failed: a committed write was not signalled live"
                );
                false
            }
        }
    }

    pub async fn write_txn<F, T>(&self, f: F) -> Result<T, StorageError>
    where
        F: for<'a> FnOnce(&'a mut Tx) -> BoxFuture<'a, Result<T, StorageError>>,
    {
        self.write_txn_as(f).await
    }

    pub async fn write_txn_as<F, T, E>(&self, f: F) -> Result<T, E>
    where
        F: for<'a> FnOnce(&'a mut Tx) -> BoxFuture<'a, Result<T, E>>,
        E: From<StorageError>,
    {
        let mut guard = self.write.lock().await;
        let guard = guard
            .as_mut()
            .ok_or_else(|| StorageError::Unavailable("storage is closed".into()))
            .map_err(E::from)?;
        // SQLx queues rollback when the guard is dropped, including cancellation.
        // Its worker also cleans up BEGIN if the waiting future disappears.
        let mut transaction = guard
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(StorageError::from)?;

        match f(&mut transaction).await {
            Ok(v) => {
                // Armed until the commit is announced: a caller dropped in between, or a
                // failed read of the sequence, leaves the announcement to `Unannounced`.
                let mut unannounced = Unannounced {
                    write: Some(self.write.clone()),
                    committed: self.committed.clone(),
                };
                transaction.commit().await.map_err(StorageError::from)?;
                #[cfg(feature = "test-support")]
                self.hold_if_paused().await;
                if Self::publish_committed(&self.committed, guard).await {
                    unannounced.write = None;
                }
                Ok(v)
            }
            Err(e) => {
                if let Err(rollback_err) = transaction.rollback().await {
                    tracing::error!(
                        error = %rollback_err,
                        "rollback failed after a write_txn error; the write \
                         connection may be poisoned"
                    );
                }
                Err(e)
            }
        }
    }
}

/// A write that committed but was not yet announced. Dropped while armed, it announces the
/// durable sequence from a spawned task: that task takes the writer after the dropped write
/// released it, so SQLx has settled the commit, and reads the sequence on that connection.
struct Unannounced {
    write: Option<Arc<Mutex<Option<SqliteConnection>>>>,
    committed: Arc<watch::Sender<i64>>,
}

impl Drop for Unannounced {
    fn drop(&mut self) {
        let Some(write) = self.write.take() else {
            return;
        };
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let committed = self.committed.clone();
        runtime.spawn(async move {
            let mut writer = write.lock().await;
            if let Some(conn) = writer.as_mut() {
                Storage::publish_committed(&committed, conn).await;
            }
        });
    }
}
