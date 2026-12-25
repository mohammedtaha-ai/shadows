//! Encrypted environment values for trusted provider probes and harness openings.
mod crypto;
#[cfg(test)]
#[path = "../tests/crypto/invariants.rs"]
mod crypto_tests;
mod error;
mod master_key;
mod model;
mod redact;
mod store;
mod token_shape;

use std::sync::Arc;

use core_db::{CommandContext, Storage};
use crypto::{Keys, Sealed};
pub use error::SecretsError;
pub use model::{EnvEntry, SecretKey};
pub use redact::Redactor;

#[derive(Clone)]
pub enum KeySource {
    Os,
    Given(Option<SecretKey>),
}

pub struct Secrets {
    store: store::SecretsStore,
    keys: Option<Keys>,
}

/// A value sealed for one profile and name. Its fields are private, so the
/// row it is stored in is the one its associated data names.
pub struct SealedEnv {
    profile: String,
    name: String,
    sealed: Sealed,
    value_mac: String,
}

impl SealedEnv {
    /// The keyed fingerprint of the clear value, for a command record.
    fn value_mac(&self) -> &str {
        &self.value_mac
    }
}

/// One sealed value under its user command, ready for a write transaction.
pub struct EnvWrite {
    command: CommandContext,
    value: SealedEnv,
}

impl EnvWrite {
    /// The keyed value fingerprint for an owning command's replay record.
    pub fn value_mac(&self) -> &str {
        self.value.value_mac()
    }
}

/// A provider key that passed its checks and is not sealed yet: a seal binds the
/// provider's slug, and a new provider's slug is chosen inside the write.
pub struct ProviderKey {
    value: String,
    value_mac: String,
}

impl ProviderKey {
    /// The keyed value fingerprint for the owning command's replay record.
    pub fn value_mac(&self) -> &str {
        &self.value_mac
    }
}

/// One removal under its user command, ready for a write transaction.
pub struct EnvRemoval {
    command: CommandContext,
    profile: String,
    name: String,
}

impl std::fmt::Debug for Secrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secrets(..)")
    }
}

impl Secrets {
    /// Validate agent variable names before encryption: reserved names are refused.
    pub fn validate_env_name(name: &str) -> Result<(), SecretsError> {
        if Self::reserved_env_name(name) {
            return Err(SecretsError::NameReserved(name.into()));
        }
        validate_env_format(name)
    }
}

/// The name's shape alone. Removal accepts reserved names so a stored value
/// refused during opening can still be removed.
fn validate_env_format(name: &str) -> Result<(), SecretsError> {
    let bytes = name.as_bytes();
    let valid = (1..=128).contains(&bytes.len())
        && (bytes[0].is_ascii_uppercase() || bytes[0] == b'_')
        && bytes
            .iter()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_');
    if valid {
        Ok(())
    } else {
        Err(SecretsError::NameInvalid(name.into()))
    }
}

impl Secrets {
    pub fn reserved_env_name(name: &str) -> bool {
        matches!(
            name,
            "CLAUDE_CONFIG_DIR"
                | "ANTHROPIC_API_KEY"
                | "ANTHROPIC_AUTH_TOKEN"
                | "ANTHROPIC_BASE_URL"
                | "ANTHROPIC_MODEL"
                | "ANTHROPIC_DEFAULT_OPUS_MODEL"
                | "ANTHROPIC_DEFAULT_SONNET_MODEL"
                | "ANTHROPIC_DEFAULT_HAIKU_MODEL"
                | "ANTHROPIC_SMALL_FAST_MODEL"
                | "ANTHROPIC_CUSTOM_MODEL_OPTION"
                | "CLAUDE_CODE_MAX_CONTEXT_TOKENS"
                | "CLAUDE_CODE_AUTO_COMPACT_WINDOW"
        )
    }
}

impl Secrets {
    /// An MCP name: 1..=128 of A-Z a-z 0-9 - _, and never a reserved environment name.
    /// Public so an owner can refuse a name whose stored value it keeps unsent.
    pub fn validate_mcp_name(name: &str) -> Result<(), SecretsError> {
        if Self::reserved_env_name(name) {
            return Err(SecretsError::NameReserved(name.into()));
        }
        validate_mcp_format(name)
    }
}

fn validate_mcp_format(name: &str) -> Result<(), SecretsError> {
    let valid = (1..=128).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if valid {
        Ok(())
    } else {
        Err(SecretsError::NameInvalid(name.into()))
    }
}

/// An MCP server's values live in the scope `mcp/{id}`.
const MCP_SCOPE_PREFIX: &str = "mcp/";

/// A project's secrets live in the scope `project/{id}`.
const PROJECT_SCOPE_PREFIX: &str = "project/";

/// A provider key lives in the scope `provider/{slug}` under one fixed name.
const PROVIDER_SCOPE_PREFIX: &str = "provider/";
const PROVIDER_KEY_NAME: &str = "PROVIDER_API_KEY";

/// A project's variables are its programs' own, so any case and any name is taken: whoever
/// starts an agent leaves out the ones that would redirect it.
fn validate_project_format(name: &str) -> Result<(), SecretsError> {
    let bytes = name.as_bytes();
    let valid = (1..=128).contains(&bytes.len())
        && !bytes[0].is_ascii_digit()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    if valid {
        Ok(())
    } else {
        Err(SecretsError::NameInvalid(name.into()))
    }
}

fn validate_value(name: &str, value: &str) -> Result<(), SecretsError> {
    if value.is_empty() || value.len() > 32768 || value.contains('\0') {
        return Err(SecretsError::ValueInvalid(name.into()));
    }
    Ok(())
}

fn holds_provider_key(entries: &[EnvEntry]) -> bool {
    entries.iter().any(|entry| entry.name == PROVIDER_KEY_NAME)
}

fn aad(profile: &str, name: &str) -> Vec<u8> {
    format!("{profile}\0{name}").into_bytes()
}

impl Secrets {
    pub fn new(storage: Arc<Storage>, key: Option<SecretKey>) -> Arc<Self> {
        Arc::new(Self {
            store: store::SecretsStore::new(storage),
            keys: key.as_ref().map(Keys::derive),
        })
    }

    /// The scope a provider key is stored under.
    pub fn provider_scope(provider: &str) -> String {
        format!("{PROVIDER_SCOPE_PREFIX}{provider}")
    }

    /// Checks the key, the name and the value, then encrypts the value for
    /// `profile`/`name`. Runs before the write transaction, so a refused value
    /// never reaches one and the transaction sees only database failures.
    pub fn seal(&self, profile: &str, name: &str, value: &str) -> Result<SealedEnv, SecretsError> {
        self.seal_named(profile, name, value, Self::validate_env_name)
    }

    /// `seal` with the name rule of the scope's kind.
    fn seal_named(
        &self,
        profile: &str,
        name: &str,
        value: &str,
        check_name: fn(&str) -> Result<(), SecretsError>,
    ) -> Result<SealedEnv, SecretsError> {
        let keys = self.keys()?;
        check_name(name)?;
        validate_value(name, value)?;
        let sealed = keys
            .aead
            .seal(&aad(profile, name), value)
            .map_err(|_| SecretsError::Unavailable)?;
        Ok(SealedEnv {
            profile: profile.into(),
            name: name.into(),
            sealed,
            value_mac: keys.value_mac(value),
        })
    }

    /// Seals `value` for `profile`/`name` under its `secret_env.set` command, before
    /// any transaction, so a refused value never reaches one.
    pub fn env_write(
        &self,
        command_id: String,
        profile: &str,
        name: &str,
        value: &str,
    ) -> Result<EnvWrite, SecretsError> {
        let value = self.seal(profile, name, value)?;
        Ok(Self::write_command(command_id, profile, name, value))
    }

    fn write_command(command_id: String, profile: &str, name: &str, value: SealedEnv) -> EnvWrite {
        let command = CommandContext::user(
            command_id,
            "secret_env.set",
            serde_json::json!({
                "profile": profile, "name": name, "value_mac": value.value_mac(),
            }),
        );
        EnvWrite { command, value }
    }

    /// The scope an MCP server's header and environment values are stored under.
    pub fn mcp_scope(id: &str) -> String {
        format!("{MCP_SCOPE_PREFIX}{id}")
    }

    /// Seals one MCP value under its server's scope, with the MCP name rule.
    pub fn mcp_value_write(
        &self,
        command_id: String,
        id: &str,
        name: &str,
        value: &str,
    ) -> Result<EnvWrite, SecretsError> {
        let scope = Self::mcp_scope(id);
        let value = self.seal_named(&scope, name, value, Self::validate_mcp_name)?;
        Ok(Self::write_command(command_id, &scope, name, value))
    }

    /// The removal of one MCP value; the name's shape alone is checked, as for variables.
    pub fn mcp_value_removal(
        &self,
        command_id: String,
        id: &str,
        name: &str,
    ) -> Result<EnvRemoval, SecretsError> {
        self.keys()?;
        validate_mcp_format(name)?;
        Ok(Self::removal_command(
            command_id,
            &Self::mcp_scope(id),
            name,
        ))
    }

    /// The scope a project's secrets are stored under.
    pub fn project_scope(project: &str) -> String {
        format!("{PROJECT_SCOPE_PREFIX}{project}")
    }

    /// Checks a project variable's name, secret or plain.
    pub fn validate_project_name(name: &str) -> Result<(), SecretsError> {
        validate_project_format(name)
    }

    /// Whether this Core can store and read secrets at all.
    pub fn available(&self) -> bool {
        self.keys.is_some()
    }

    /// Seals one project secret under its project's scope.
    pub fn project_secret_write(
        &self,
        command_id: String,
        project: &str,
        name: &str,
        value: &str,
    ) -> Result<EnvWrite, SecretsError> {
        let scope = Self::project_scope(project);
        let value = self.seal_named(&scope, name, value, validate_project_format)?;
        Ok(Self::write_command(command_id, &scope, name, value))
    }

    pub fn project_secret_removal(
        &self,
        command_id: String,
        project: &str,
        name: &str,
    ) -> Result<EnvRemoval, SecretsError> {
        validate_project_format(name)?;
        Ok(Self::removal_command(
            command_id,
            &Self::project_scope(project),
            name,
        ))
    }

    /// The names of a project's secrets and when each was last set, never a value. They are
    /// listed without a master key too, so a person sees what this Core cannot read.
    pub async fn project_secrets(&self, project: &str) -> Result<Vec<EnvEntry>, SecretsError> {
        Ok(self.store.list(&Self::project_scope(project)).await?)
    }

    /// A project's secrets in clear, for the processes started for that project only.
    pub async fn resolve_project(
        &self,
        project: &str,
    ) -> Result<Vec<(String, String)>, SecretsError> {
        let scope = Self::project_scope(project);
        let rows = self.store.rows(&scope).await?;
        // A project without secrets needs no master key.
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        Self::open_rows(self.keys()?, &scope, rows)
    }

    /// The provider key write: its scope and name are this service's.
    pub fn provider_key_write(
        &self,
        command_id: String,
        provider: &str,
        value: &str,
    ) -> Result<EnvWrite, SecretsError> {
        let scope = Self::provider_scope(provider);
        self.env_write(command_id, &scope, PROVIDER_KEY_NAME, value)
    }

    /// Checks the master key and the value before any transaction, so a refused key never
    /// reaches one.
    pub fn provider_key(&self, value: String) -> Result<ProviderKey, SecretsError> {
        let keys = self.keys()?;
        validate_value(PROVIDER_KEY_NAME, &value)?;
        Ok(ProviderKey {
            value_mac: keys.value_mac(&value),
            value,
        })
    }

    /// Seals `key` for `provider` and stores it inside the caller's write. The caller's own
    /// command is its only record, so that command names the key by `value_mac`.
    pub async fn put_provider_key_in(
        &self,
        conn: &mut sqlx::SqliteConnection,
        provider: &str,
        key: &ProviderKey,
    ) -> Result<(), SecretsError> {
        let scope = Self::provider_scope(provider);
        let sealed = self.seal(&scope, PROVIDER_KEY_NAME, &key.value)?;
        store::SecretsStore::upsert(conn, &sealed, &Storage::now()).await?;
        Ok(())
    }

    /// Checks the key and the name's shape, and builds the `secret_env.remove` command.
    pub fn env_removal(
        &self,
        command_id: String,
        profile: &str,
        name: &str,
    ) -> Result<EnvRemoval, SecretsError> {
        self.keys()?;
        validate_env_format(name)?;
        Ok(Self::removal_command(command_id, profile, name))
    }

    fn removal_command(command_id: String, profile: &str, name: &str) -> EnvRemoval {
        let command = CommandContext::user(
            command_id,
            "secret_env.remove",
            serde_json::json!({
                "profile": profile, "name": name,
            }),
        );
        EnvRemoval {
            command,
            profile: profile.into(),
            name: name.into(),
        }
    }

    /// The provider key removal.
    pub fn provider_key_removal(
        &self,
        command_id: String,
        provider: &str,
    ) -> Result<EnvRemoval, SecretsError> {
        let scope = Self::provider_scope(provider);
        self.env_removal(command_id, &scope, PROVIDER_KEY_NAME)
    }

    /// The recorded entry when `write` replays a command, inside the caller's write.
    /// A replay answers before the caller checks its owner, so removal cannot change it.
    pub async fn replayed_write_in(
        conn: &mut sqlx::SqliteConnection,
        write: &EnvWrite,
    ) -> Result<Option<EnvEntry>, core_db::StorageError> {
        let scope = format!("{}/{}", write.value.profile, write.value.name);
        store::SecretsStore::replayed_in(conn, &write.command, &scope)
            .await?
            .map(|outcome| {
                serde_json::from_str(&outcome).map_err(|_| {
                    core_db::StorageError::Unavailable("invalid secret outcome".into())
                })
            })
            .transpose()
    }

    /// Stores one sealed value and records its command inside the caller's write. The
    /// caller asked `replayed_write_in` and checked the scope's owner first.
    pub async fn put_in(
        conn: &mut sqlx::SqliteConnection,
        write: EnvWrite,
    ) -> Result<EnvEntry, core_db::StorageError> {
        store::SecretsStore::put_in(conn, &write.command, write.value).await
    }

    /// Whether `removal` replays a command, inside the caller's write.
    pub async fn replayed_removal_in(
        conn: &mut sqlx::SqliteConnection,
        removal: &EnvRemoval,
    ) -> Result<bool, core_db::StorageError> {
        let scope = format!("{}/{}", removal.profile, removal.name);
        Ok(
            store::SecretsStore::replayed_in(conn, &removal.command, &scope)
                .await?
                .is_some(),
        )
    }

    /// Removes one value and records its command inside the caller's write. The caller
    /// asked `replayed_removal_in` and checked the scope's owner first.
    pub async fn remove_in(
        conn: &mut sqlx::SqliteConnection,
        removal: EnvRemoval,
    ) -> Result<(), core_db::StorageError> {
        let EnvRemoval {
            command,
            profile,
            name,
        } = removal;
        store::SecretsStore::delete_in(conn, &command, &profile, &name).await
    }

    /// Removes every value of one scope inside the caller's transaction.
    pub async fn remove_scope_in(
        &self,
        conn: &mut sqlx::SqliteConnection,
        scope: &str,
    ) -> Result<(), core_db::StorageError> {
        store::SecretsStore::remove_scope_in(conn, scope).await
    }

    /// A provider's key in clear, inside the caller's read snapshot, so the caller can read
    /// the address it belongs to from the same one. `None` when unset or empty.
    pub async fn resolve_provider_key_in(
        &self,
        conn: &mut sqlx::SqliteConnection,
        provider: &str,
    ) -> Result<Option<String>, SecretsError> {
        let keys = self.keys()?;
        let scope = Self::provider_scope(provider);
        let rows = store::SecretsStore::rows_in(conn, &scope).await?;
        Ok(Self::open_env(keys, &scope, rows)?
            .into_iter()
            .find(|(name, _)| name == PROVIDER_KEY_NAME)
            .map(|(_, key)| key)
            .filter(|key| !key.is_empty()))
    }

    fn keys(&self) -> Result<&Keys, SecretsError> {
        self.keys.as_ref().ok_or(SecretsError::Unavailable)
    }

    pub async fn list_env(&self, profile: &str) -> Result<Vec<EnvEntry>, SecretsError> {
        self.keys()?;
        Ok(self.store.list(profile).await?)
    }

    /// Stores one value of any scope. Owner checks belong to the scope's owner, which
    /// writes through `put_in` instead.
    pub async fn set_env(
        &self,
        command_id: String,
        profile: &str,
        name: &str,
        value: &str,
    ) -> Result<EnvEntry, SecretsError> {
        let write = self.env_write(command_id, profile, name, value)?;
        Ok(self
            .store
            .write(move |conn| {
                Box::pin(async move {
                    if let Some(entry) = Self::replayed_write_in(conn, &write).await? {
                        return Ok(entry);
                    }
                    Self::put_in(conn, write).await
                })
            })
            .await?)
    }

    /// Removes one value of any scope; a replay removes nothing again.
    pub async fn remove_env(
        &self,
        command_id: String,
        profile: &str,
        name: &str,
    ) -> Result<(), SecretsError> {
        let removal = self.env_removal(command_id, profile, name)?;
        Ok(self
            .store
            .write(move |conn| {
                Box::pin(async move {
                    if Self::replayed_removal_in(conn, &removal).await? {
                        return Ok(());
                    }
                    Self::remove_in(conn, removal).await
                })
            })
            .await?)
    }

    pub async fn provider_key_set(&self, provider: &str) -> Result<bool, SecretsError> {
        let stored = self.store.list(&Self::provider_scope(provider)).await?;
        Ok(holds_provider_key(&stored))
    }

    /// `provider_key_set` inside the caller's write, so no key lands between the answer and
    /// what the caller does with it.
    pub async fn provider_key_set_in(
        conn: &mut sqlx::SqliteConnection,
        provider: &str,
    ) -> Result<bool, core_db::StorageError> {
        let scope = Self::provider_scope(provider);
        let stored = store::SecretsStore::list_in(conn, &scope).await?;
        Ok(holds_provider_key(&stored))
    }

    pub async fn resolve_env(&self, profile: &str) -> Result<Vec<(String, String)>, SecretsError> {
        let keys = self.keys()?;
        let rows = self.store.rows(profile).await?;
        Self::open_env(keys, profile, rows)
    }

    /// For the words an agent writes, or is told: `given` are the scopes whose values it may
    /// have been given, such as its project's and its profile's. It fails when one of those
    /// values cannot be read, rather than pass a text that may hold it. A value of any other
    /// scope is looked for only when it is long and random, and goes without its name, so that
    /// nobody learns of another project's by guessing. One of those that cannot be read stops
    /// nothing.
    pub async fn redactor(&self, given: &[String]) -> Result<Redactor, SecretsError> {
        let rows = self.store.all_rows().await?;
        self.redactor_over(rows, |scope| given.iter().any(|given| given == scope))
    }

    /// `text` without the saved values of every scope, for what a program printed that only the
    /// person reads.
    pub async fn hide_saved(&self, text: &str) -> Result<String, SecretsError> {
        let rows = self.store.all_rows().await?;
        Ok(self.redactor_over(rows, |_| true)?.text(text))
    }

    fn redactor_over(
        &self,
        rows: Vec<(String, String, Sealed)>,
        given: impl Fn(&str) -> bool,
    ) -> Result<Redactor, SecretsError> {
        let (mut named, mut others) = (Vec::new(), Vec::new());
        for (scope, name, sealed) in rows {
            let value = self
                .keys()
                .and_then(|keys| Self::open_rows(keys, &scope, vec![(name, sealed)]));
            match value {
                Ok(value) if given(&scope) => named.extend(value),
                Ok(value) => others.extend(value.into_iter().map(|(_, value)| value)),
                Err(_) if !given(&scope) => {}
                Err(SecretsError::Unreadable(name)) if scope.starts_with(PROJECT_SCOPE_PREFIX) => {
                    return Err(SecretsError::ProjectUnreadable(name));
                }
                Err(error) => return Err(error),
            }
        }
        Ok(Redactor::for_text(&named, &others))
    }

    /// Which of a project's secrets cannot be read any more, so that the person saves them again.
    pub async fn unreadable_of_project(&self, project: &str) -> Result<Vec<String>, SecretsError> {
        let scope = Self::project_scope(project);
        let rows = self.store.rows(&scope).await?;
        let Ok(keys) = self.keys() else {
            return Ok(Vec::new());
        };
        let names = rows.into_iter().filter_map(|(name, sealed)| {
            let read = Self::open_rows(keys, &scope, vec![(name.clone(), sealed)]);
            read.is_err().then_some(name)
        });
        Ok(names.collect())
    }

    /// `open_rows` for a scope whose names reach an agent's environment.
    fn open_env(
        keys: &Keys,
        scope: &str,
        rows: Vec<(String, Sealed)>,
    ) -> Result<Vec<(String, String)>, SecretsError> {
        // Before any value opens: a row moved onto a routing name no longer decrypts, and the
        // refusal names the rule it breaks, not the damage.
        if let Some((name, _)) = rows.iter().find(|(name, _)| Self::reserved_env_name(name)) {
            return Err(SecretsError::NameReserved(name.clone()));
        }
        Self::open_rows(keys, scope, rows)
    }

    fn open_rows(
        keys: &Keys,
        scope: &str,
        rows: Vec<(String, Sealed)>,
    ) -> Result<Vec<(String, String)>, SecretsError> {
        rows.into_iter()
            .map(|(name, sealed)| {
                let value = keys
                    .aead
                    .open(&aad(scope, &name), &sealed)
                    .map_err(|_| SecretsError::Unreadable(name.clone()))?;
                Ok((name, value))
            })
            .collect()
    }
}
