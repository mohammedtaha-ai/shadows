//! SQL for the person's live call keys. Their values are core-secrets'.
use super::{SCOPE, SpeechStore};
use crate::SpeechError;
use crate::live_keys::{LiveKeyState, MOST_KEYS, StoredKey};
use core_db::{CommandContext, Storage, StorageError, Tx};
use core_secrets::{EnvRemoval, EnvWrite, Secrets};
use futures_core::future::BoxFuture;
use sqlx::Row;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

fn instant(text: &str) -> Result<OffsetDateTime, SpeechError> {
    OffsetDateTime::parse(text, &Rfc3339)
        .map_err(|_| StorageError::Unavailable("a stored time is not RFC 3339".into()).into())
}

fn gone() -> SpeechError {
    StorageError::NotFound("live key").into()
}

impl SpeechStore {
    pub(crate) async fn live_keys(&self) -> Result<Vec<StoredKey>, SpeechError> {
        let rows = sqlx::query(
            "SELECT id, name, secret_scope, state, limited_until, state_at, revision
             FROM live_key ORDER BY position, id",
        )
        .fetch_all(self.storage.reader())
        .await?;
        rows.into_iter()
            .map(|row| {
                let until: Option<String> = row.get("limited_until");
                Ok(StoredKey {
                    id: row.get("id"),
                    name: row.get("name"),
                    secret_scope: row.get("secret_scope"),
                    state: LiveKeyState::parse(row.get("state")),
                    limited_until: until.as_deref().map(instant).transpose()?,
                    state_at: instant(row.get("state_at"))?,
                    revision: row.get("revision"),
                })
            })
            .collect()
    }

    /// Runs `write` once for `command`; the same command again changes nothing.
    async fn once<F>(
        &self,
        command: CommandContext,
        outcome: String,
        write: F,
    ) -> Result<(), SpeechError>
    where
        F: for<'a> FnOnce(&'a mut Tx) -> BoxFuture<'a, Result<(), SpeechError>> + Send + 'static,
    {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if CommandContext::classify(conn, &command, SCOPE.0, SCOPE.1)
                        .await?
                        .is_some()
                    {
                        return Ok(());
                    }
                    write(conn).await?;
                    CommandContext::record_command(
                        conn,
                        &command,
                        SCOPE.0,
                        SCOPE.1,
                        "Speech",
                        &outcome,
                        &Storage::now(),
                    )
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// Adds a key after the others, with its value.
    pub(crate) async fn add_live_key(
        &self,
        command: CommandContext,
        id: String,
        name: String,
        secret_scope: String,
        value: EnvWrite,
    ) -> Result<(), SpeechError> {
        self.once(command, id.clone(), move |conn| {
            Box::pin(async move {
                let held: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM live_key")
                    .fetch_one(&mut *conn)
                    .await?;
                if usize::try_from(held).unwrap_or(MOST_KEYS) >= MOST_KEYS {
                    return Err(SpeechError::Invalid(format!(
                        "At most {MOST_KEYS} keys are kept."
                    )));
                }
                name_is_free(conn, &id, &name).await?;
                sqlx::query(
                    "INSERT INTO live_key
                     (id, name, secret_scope, position, state, state_at, revision)
                     SELECT ?, ?, ?, COALESCE(MAX(position) + 1, 0), 'untried', ?, 0
                     FROM live_key",
                )
                .bind(&id)
                .bind(&name)
                .bind(&secret_scope)
                .bind(Storage::now())
                .execute(&mut *conn)
                .await?;
                Secrets::put_in(conn, value).await?;
                Ok(())
            })
        })
        .await
    }

    /// Renames a key and, with `value`, replaces what it holds: that one was never tried.
    pub(crate) async fn change_live_key(
        &self,
        command: CommandContext,
        id: String,
        name: String,
        value: Option<EnvWrite>,
    ) -> Result<(), SpeechError> {
        self.once(command, id.clone(), move |conn| {
            Box::pin(async move {
                name_is_free(conn, &id, &name).await?;
                let changed = sqlx::query("UPDATE live_key SET name = ? WHERE id = ?")
                    .bind(&name)
                    .bind(&id)
                    .execute(&mut *conn)
                    .await?;
                if changed.rows_affected() == 0 {
                    return Err(gone());
                }
                if let Some(value) = value {
                    sqlx::query(
                        "UPDATE live_key SET state = 'untried', limited_until = NULL,
                         state_at = ?, revision = revision + 1 WHERE id = ?",
                    )
                    .bind(Storage::now())
                    .bind(&id)
                    .execute(&mut *conn)
                    .await?;
                    Secrets::put_in(conn, value).await?;
                }
                Ok(())
            })
        })
        .await
    }

    pub(crate) async fn remove_live_key(
        &self,
        command: CommandContext,
        id: String,
        value: Option<EnvRemoval>,
    ) -> Result<(), SpeechError> {
        self.once(command, id.clone(), move |conn| {
            Box::pin(async move {
                let removed = sqlx::query("DELETE FROM live_key WHERE id = ?")
                    .bind(&id)
                    .execute(&mut *conn)
                    .await?;
                match value {
                    Some(value) if removed.rows_affected() > 0 => {
                        Ok(Secrets::remove_in(conn, value).await?)
                    }
                    _ => Err(gone()),
                }
            })
        })
        .await
    }

    /// Puts the keys in the order of `ids`, which names every key once.
    pub(crate) async fn order_live_keys(
        &self,
        command: CommandContext,
        ids: Vec<String>,
    ) -> Result<(), SpeechError> {
        self.once(command, "order".into(), move |conn| {
            Box::pin(async move {
                let mut held: Vec<String> =
                    sqlx::query_scalar("SELECT id FROM live_key ORDER BY id")
                        .fetch_all(&mut *conn)
                        .await?;
                let mut named = ids.clone();
                named.sort();
                held.sort();
                if named != held {
                    return Err(SpeechError::Invalid(
                        "The keys have changed. Look at the list again.".into(),
                    ));
                }
                for (position, id) in (0_i64..).zip(&ids) {
                    sqlx::query("UPDATE live_key SET position = ? WHERE id = ?")
                        .bind(position)
                        .bind(id)
                        .execute(&mut *conn)
                        .await?;
                }
                Ok(())
            })
        })
        .await
    }

    /// Keeps what the provider's answer said about `key`, unless its value was replaced since.
    pub(crate) async fn note_live_key(
        &self,
        key: &StoredKey,
        state: LiveKeyState,
        until: Option<OffsetDateTime>,
    ) -> Result<(), SpeechError> {
        let (id, revision) = (key.id.clone(), key.revision);
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE live_key SET state = ?, limited_until = ?, state_at = ?
                         WHERE id = ? AND revision = ?",
                    )
                    .bind(state.as_str())
                    .bind(until.map(Storage::format_time))
                    .bind(Storage::now())
                    .bind(&id)
                    .bind(revision)
                    .execute(conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }
}

/// Keys are told apart by their names, in every message about them.
async fn name_is_free(conn: &mut Tx, id: &str, name: &str) -> Result<(), SpeechError> {
    let others: Vec<String> =
        sqlx::query_scalar("SELECT name FROM live_key WHERE id <> ? ORDER BY position, id")
            .bind(id)
            .fetch_all(conn)
            .await?;
    if (others.iter()).any(|other| other.to_lowercase() == name.to_lowercase()) {
        return Err(SpeechError::Invalid("Another key has this name.".into()));
    }
    Ok(())
}
