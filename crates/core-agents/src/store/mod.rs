//! Transactional SQL for agent identities.
mod readable;
use crate::{Agent, AgentInput, Agents, AgentsError};
use core_db::{CommandContext, Storage, StorageError};
use core_providers::{Providers, SlugBase};
use futures_core::future::BoxFuture;
use sqlx::{Row, SqliteConnection};
use std::path::PathBuf;
use std::sync::Arc;

/// The scope replays of configuration commands are classified under.
pub(super) const COMMAND_SCOPE: (&str, &str) = ("Profiles", "aylul");

fn agent_row(row: sqlx::sqlite::SqliteRow) -> Agent {
    Agent {
        slug: row.get("slug"),
        name: row.get("name"),
        provider: row.get::<Option<String>, _>("provider").unwrap_or_default(),
        default_model: row.get("default_model"),
        character_color: row.get("character_color"),
        description: row.get("description"),
        instructions: row
            .get::<Option<String>, _>("instructions")
            .unwrap_or_default(),
        outfit: row.get("outfit"),
        deleted: row.get::<Option<String>, _>("deleted_at").is_some(),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

/// The service's SQL, over the shared storage handle.
#[derive(Clone)]
pub(super) struct AgentsStore {
    storage: Arc<Storage>,
}

impl AgentsStore {
    pub(super) fn new(storage: Arc<Storage>) -> Self {
        Self { storage }
    }

    /// One write on the shared connection; the closure refuses with any owner's error.
    pub(super) async fn write<F, T>(&self, f: F) -> Result<T, AgentsError>
    where
        F: for<'a> FnOnce(&'a mut SqliteConnection) -> BoxFuture<'a, Result<T, AgentsError>>,
    {
        self.storage.write_txn_as(f).await
    }

    pub(super) async fn list(&self) -> Result<Vec<Agent>, AgentsError> {
        Ok(sqlx::query(
            "SELECT * FROM aylul_agent WHERE deleted_at IS NULL ORDER BY created_at, slug",
        )
        .fetch_all(self.storage.reader())
        .await?
        .into_iter()
        .map(agent_row)
        .collect())
    }

    pub(super) async fn get(&self, slug: &str) -> Result<Agent, AgentsError> {
        Ok(agent_row(
            sqlx::query("SELECT * FROM aylul_agent WHERE slug = ?")
                .bind(slug)
                .fetch_optional(self.storage.reader())
                .await?
                .ok_or_else(|| AgentsError::NotFound(slug.into()))?,
        ))
    }

    /// The stored instructions; `None` while the home file is not imported.
    pub(super) async fn instructions(&self, slug: &str) -> Result<Option<String>, AgentsError> {
        sqlx::query_scalar("SELECT instructions FROM aylul_agent WHERE slug = ?")
            .bind(slug)
            .fetch_optional(self.storage.reader())
            .await?
            .ok_or_else(|| AgentsError::NotFound(slug.into()))
    }

    /// Live agents whose home file was never imported, in slug order.
    pub(super) async fn unimported(&self) -> Result<Vec<String>, AgentsError> {
        Ok(sqlx::query_scalar(
            "SELECT slug FROM aylul_agent WHERE instructions IS NULL AND deleted_at IS NULL
             ORDER BY slug",
        )
        .fetch_all(self.storage.reader())
        .await?)
    }

    /// Stores imported text once; an agent that already has instructions is left alone.
    pub(super) async fn import_instructions(
        &self,
        slug: String,
        text: String,
    ) -> Result<(), AgentsError> {
        self.write(move |conn| {
            Box::pin(async move {
                sqlx::query(
                    "UPDATE aylul_agent SET instructions=? WHERE slug=? AND instructions IS NULL",
                )
                .bind(text)
                .bind(slug)
                .execute(conn)
                .await?;
                Ok(())
            })
        })
        .await
    }

    /// Whether the agent is live, read outside any write.
    pub(super) async fn require_live(&self, slug: &str) -> Result<(), AgentsError> {
        let mut conn = self.storage.reader().acquire().await?;
        Self::require_live_in(&mut conn, slug).await
    }

    pub(super) async fn require_live_in(
        conn: &mut SqliteConnection,
        slug: &str,
    ) -> Result<(), AgentsError> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM aylul_agent WHERE slug=? AND deleted_at IS NULL)",
        )
        .bind(slug)
        .fetch_one(conn)
        .await?;
        if exists {
            Ok(())
        } else {
            Err(AgentsError::NotFound(slug.into()))
        }
    }

    /// Refuses a provider change that leaves a live agent without its default model;
    /// `models` `None` refuses any live user.
    pub(super) async fn users_in(
        conn: &mut SqliteConnection,
        provider: &str,
        models: Option<&[String]>,
    ) -> Result<(), AgentsError> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT name, default_model FROM aylul_agent WHERE provider=? AND deleted_at IS NULL
             ORDER BY slug",
        )
        .bind(provider)
        .fetch_all(&mut *conn)
        .await?;
        let names: Vec<String> = rows
            .into_iter()
            .filter(|(_, model)| models.is_none_or(|models| !models.contains(model)))
            .map(|(name, _)| name)
            .collect();
        if names.is_empty() {
            Ok(())
        } else {
            Err(AgentsError::ProviderInUse(names.join(", ")))
        }
    }

    pub(super) async fn save(
        &self,
        command_id: String,
        existing: Option<String>,
        mut input: AgentInput,
        root: PathBuf,
    ) -> Result<String, AgentsError> {
        self.write(move |conn| {
            Box::pin(async move {
                Self::fill_absent_in(conn, existing.as_deref(), &mut input).await?;
                let command = match &existing {
                    Some(id) => CommandContext::user(
                        command_id,
                        "agent.update",
                        serde_json::json!({"slug":id,"input":input}),
                    ),
                    None => {
                        CommandContext::user(command_id, "agent.create", serde_json::json!(input))
                    }
                };
                if let Some(id) =
                    CommandContext::classify(conn, &command, COMMAND_SCOPE.0, COMMAND_SCOPE.1)
                        .await?
                {
                    return Ok(id);
                }
                let models = Providers::models_in(conn, &input.provider).await?;
                if !models.contains(&input.default_model) {
                    return Err(AgentsError::Invalid("default model is not offered".into()));
                }
                let id = match existing {
                    Some(id) => {
                        Self::require_live_in(conn, &id).await?;
                        id
                    }
                    None => Self::free_slug_in(conn, &SlugBase::new(&input.name, "agent")).await?,
                };
                Agents::seed_home(&root.join("profiles").join(&id))?;
                Self::upsert_in(conn, &id, &input).await?;
                Self::record_in(conn, &command, &id).await?;
                Ok(id)
            })
        })
        .await
    }

    /// Fills each absent profile field from the stored agent, or the create default, so
    /// the fingerprint covers what is written.
    async fn fill_absent_in(
        conn: &mut SqliteConnection,
        existing: Option<&str>,
        input: &mut AgentInput,
    ) -> Result<(), AgentsError> {
        let stored: Option<(String, String, Option<String>, String)> = match existing {
            Some(id) => sqlx::query_as(
                "SELECT character_color, description, instructions, outfit
                     FROM aylul_agent WHERE slug=?",
            )
            .bind(id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(StorageError::from)?,
            None => None,
        };
        let created = existing.is_none();
        let (color, description, instructions, outfit) = match stored {
            Some((c, d, i, o)) => (c, Some(d), i, o),
            None => (
                "purple".into(),
                None,
                created.then(String::new),
                "default".into(),
            ),
        };
        input.character_color.get_or_insert(color);
        if input.description.is_none() {
            input.description = Some(description.unwrap_or_default());
        }
        if input.instructions.is_none() {
            input.instructions = instructions;
        }
        input.outfit.get_or_insert(outfit);
        Ok(())
    }

    async fn free_slug_in(
        conn: &mut SqliteConnection,
        base: &SlugBase,
    ) -> Result<String, AgentsError> {
        let mut n = 1;
        loop {
            let candidate = base.candidate(n);
            let taken: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM aylul_agent WHERE slug=?)")
                    .bind(&candidate)
                    .fetch_one(&mut *conn)
                    .await?;
            if !taken {
                return Ok(candidate);
            }
            n += 1;
        }
    }

    async fn upsert_in(
        conn: &mut SqliteConnection,
        id: &str,
        input: &AgentInput,
    ) -> Result<(), AgentsError> {
        let ts = Storage::now();
        sqlx::query(
            "INSERT INTO aylul_agent
            (slug,name,provider,default_model,created_at,updated_at,character_color,
             description,instructions,outfit)
            VALUES (?,?,?,?,?,?,?,?,?,?)
            ON CONFLICT(slug) DO UPDATE SET name=excluded.name, provider=excluded.provider,
            default_model=excluded.default_model, updated_at=excluded.updated_at,
            character_color=excluded.character_color, description=excluded.description,
            instructions=excluded.instructions, outfit=excluded.outfit",
        )
        .bind(id)
        .bind(&input.name)
        .bind(&input.provider)
        .bind(&input.default_model)
        .bind(&ts)
        .bind(&ts)
        .bind(&input.character_color)
        .bind(&input.description)
        .bind(&input.instructions)
        .bind(&input.outfit)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    pub(super) async fn tombstone_in(
        conn: &mut SqliteConnection,
        slug: &str,
    ) -> Result<(), AgentsError> {
        let ts = Storage::now();
        sqlx::query("UPDATE aylul_agent SET deleted_at=?, updated_at=? WHERE slug=?")
            .bind(&ts)
            .bind(&ts)
            .bind(slug)
            .execute(conn)
            .await?;
        Ok(())
    }

    pub(super) async fn record_in(
        conn: &mut SqliteConnection,
        command: &CommandContext,
        id: &str,
    ) -> Result<(), StorageError> {
        let (scope, key) = COMMAND_SCOPE;
        CommandContext::record_command(conn, command, scope, key, "Profile", id, &Storage::now())
            .await
    }

    /// What a change to a note did, when this very command already made it.
    pub(super) async fn recorded_note(
        &self,
        command: &CommandContext,
    ) -> Result<Option<String>, AgentsError> {
        let mut conn = self.storage.reader().acquire().await?;
        let (scope, key) = COMMAND_SCOPE;
        Ok(CommandContext::classify(&mut conn, command, scope, key).await?)
    }

    /// The file is changed by then; without this record the same command finds it so.
    pub(super) async fn record_note(
        &self,
        command: CommandContext,
        outcome: String,
    ) -> Result<(), AgentsError> {
        self.write(move |conn| {
            Box::pin(async move { Ok(Self::record_in(conn, &command, &outcome).await?) })
        })
        .await
    }
}
