//! Where a project may break its structure, as the person allowed: a file or a
//! folder, the layer it may use, and why. An agent asks; only the person grants.

use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_projects::{ProjectId, Projects};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use super::{EffectiveStandards, Standards, StandardsError};

/// What Shadows does with an import a report adds against the structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Enforce {
    Refuse,
    Warn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExceptionState {
    Asked,
    Granted,
    Declined,
    Withdrawn,
}

/// One file or folder that may use a layer its own layer may not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureException {
    pub id: String,
    /// A file, or a folder with everything under it, relative to the project.
    pub path: String,
    /// `kind.layer`: `frontend.data_access`.
    pub to_layer: String,
    pub reason: String,
    pub state: ExceptionState,
    /// `you`, or the agent that asked.
    pub asked_by: String,
    pub created_at: String,
}

/// What a request for an exception says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ExceptionInput {
    pub path: String,
    pub to_layer: String,
    pub reason: String,
}

const COLUMNS: &str = "id, path, to_layer, reason, state, asked_by, created_at";
/// Who asked, for the person's own.
const PERSON: &str = "you";

type Row = (String, String, String, String, String, String, String);

impl StructureException {
    /// Whether it lets `path` use `to_layer` (`kind.layer`).
    pub fn covers(&self, path: &str, to_layer: &str) -> bool {
        let (own, path) = (self.path.to_lowercase(), path.to_lowercase());
        self.to_layer == to_layer
            && path
                .strip_prefix(&own)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    /// Whether an agent asked for it, so the person answers it.
    pub fn asked(&self) -> bool {
        self.asked_by != PERSON
    }
}

impl Standards {
    /// What the project does with a new violation. Refuse, until a project says
    /// otherwise.
    pub async fn enforce_in(
        _conn: &mut SqliteConnection,
        _project: &ProjectId,
    ) -> Result<Enforce, StorageError> {
        Ok(Enforce::Refuse)
    }

    pub async fn enforce(&self, project: &ProjectId) -> Result<Enforce, StandardsError> {
        let mut tx = self
            .store
            .storage
            .reader()
            .begin()
            .await
            .map_err(StorageError::from)?;
        Ok(Self::enforce_in(&mut tx, project).await?)
    }

    /// Those asked and those granted, oldest first.
    pub async fn exceptions(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<StructureException>, StandardsError> {
        let mut tx = self
            .store
            .storage
            .reader()
            .begin()
            .await
            .map_err(StorageError::from)?;
        Projects::require_live_in(&mut tx, project).await?;
        let mut all = Self::exceptions_in(&mut tx, project).await?;
        all.retain(StructureException::stands);
        Ok(all)
    }

    /// Every one there ever was, oldest first, in the caller's snapshot.
    pub async fn exceptions_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Vec<StructureException>, StorageError> {
        let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM structure_exception WHERE project_id = ? ORDER BY ordinal",
        )))
        .bind(project.as_str())
        .fetch_all(conn)
        .await?;
        rows.into_iter().map(read).collect()
    }

    /// The person's own: granted at once. One already asked for the same place and
    /// layer is granted in its stead.
    pub async fn allow_exception(
        &self,
        command_id: String,
        project: &ProjectId,
        input: ExceptionInput,
    ) -> Result<StructureException, StandardsError> {
        self.put_exception(command_id, project, None, input).await
    }

    /// An agent's: it waits for the person. Asked again it answers the one that
    /// stands, granted or still waiting.
    pub async fn ask_exception(
        &self,
        project: &ProjectId,
        asked_by: &str,
        input: ExceptionInput,
    ) -> Result<StructureException, StandardsError> {
        let command = uuid::Uuid::new_v4().to_string();
        self.put_exception(command, project, Some(asked_by.to_string()), input)
            .await
    }

    async fn put_exception(
        &self,
        command_id: String,
        project: &ProjectId,
        agent: Option<String>,
        input: ExceptionInput,
    ) -> Result<StructureException, StandardsError> {
        let params = serde_json::json!({"project": project, "agent": agent, "exception": input});
        let ctx = CommandContext::user(command_id, "StructureExceptionPut", params);
        let input = ExceptionInput {
            path: place(&input.path)?,
            to_layer: layer(&self.standards(project).await?, &input.to_layer)?,
            reason: input.reason.trim().to_string(),
        };
        if input.reason.is_empty() {
            return Err(StandardsError::InvalidException(
                "say why the exception is needed".into(),
            ));
        }
        let (project, ts) = (project.clone(), Storage::now());
        Ok((self.store.storage)
            .write_txn(move |conn| {
                Box::pin(async move {
                    if let Some(id) =
                        CommandContext::classify(conn, &ctx, "Project", project.as_str()).await?
                    {
                        return load(conn, &project, &id).await;
                    }
                    Projects::require_live_in(conn, &project).await?;
                    let standing: Option<(String, String)> = sqlx::query_as(
                        "SELECT id, state FROM structure_exception
                          WHERE project_id = ? AND path = ? AND to_layer = ?
                            AND state IN ('asked', 'granted')",
                    )
                    .bind(project.as_str())
                    .bind(&input.path)
                    .bind(&input.to_layer)
                    .fetch_optional(&mut *conn)
                    .await?;
                    let actor = match &agent {
                        Some(_) => Actor::system(),
                        None => Actor::user(&ctx.principal_id),
                    };
                    let id = match standing {
                        Some((id, state)) => {
                            if state == "asked" && agent.is_none() {
                                settle(conn, &id, ExceptionState::Granted, &ts).await?;
                            }
                            id
                        }
                        None => {
                            let id = uuid::Uuid::new_v4().to_string();
                            let granted = agent.is_none();
                            sqlx::query(
                                "INSERT INTO structure_exception
                                   (id, project_id, ordinal, path, to_layer, reason, state,
                                    asked_by, created_at, answered_at)
                                 SELECT ?1, ?2, COALESCE(MAX(ordinal), 0) + 1, ?3, ?4, ?5, ?6,
                                        ?7, ?8, ?9
                                   FROM structure_exception WHERE project_id = ?2",
                            )
                            .bind(&id)
                            .bind(project.as_str())
                            .bind(&input.path)
                            .bind(&input.to_layer)
                            .bind(&input.reason)
                            .bind(if granted { "granted" } else { "asked" })
                            .bind(agent.as_deref().unwrap_or(PERSON))
                            .bind(&ts)
                            .bind(granted.then_some(ts.as_str()))
                            .execute(&mut *conn)
                            .await?;
                            id
                        }
                    };
                    changed(conn, &ctx, actor, &project, &id, &ts).await?;
                    load(conn, &project, &id).await
                })
            })
            .await?)
    }

    /// The person's answer to one an agent asked for. One already answered the
    /// same way answers as it is.
    pub async fn answer_exception(
        &self,
        command_id: String,
        project: &ProjectId,
        id: &str,
        grant: bool,
    ) -> Result<StructureException, StandardsError> {
        let to = if grant {
            ExceptionState::Granted
        } else {
            ExceptionState::Declined
        };
        let from = [ExceptionState::Asked];
        self.move_exception(command_id, project, id, &from, to)
            .await
    }

    /// The person takes one back: the place answers to the structure again.
    pub async fn withdraw_exception(
        &self,
        project: &ProjectId,
        id: &str,
    ) -> Result<StructureException, StandardsError> {
        let command = uuid::Uuid::new_v4().to_string();
        let from = [ExceptionState::Asked, ExceptionState::Granted];
        self.move_exception(command, project, id, &from, ExceptionState::Withdrawn)
            .await
    }

    async fn move_exception(
        &self,
        command_id: String,
        project: &ProjectId,
        id: &str,
        from: &[ExceptionState],
        to: ExceptionState,
    ) -> Result<StructureException, StandardsError> {
        let params = serde_json::json!({"project": project, "exception": id, "to": to});
        let ctx = CommandContext::user(command_id, "StructureExceptionMove", params);
        let (project, id, from, ts) = (
            project.clone(),
            id.to_string(),
            from.to_vec(),
            Storage::now(),
        );
        self.store
            .storage
            .write_txn_as::<_, _, StandardsError>(move |conn| {
                Box::pin(async move {
                    let replayed =
                        CommandContext::classify(conn, &ctx, "Project", project.as_str()).await?;
                    let now = load(conn, &project, &id).await?;
                    if replayed.is_some() || now.state == to {
                        return Ok(now);
                    }
                    if !from.contains(&now.state) {
                        return Err(StandardsError::InvalidException(format!(
                            "this exception is already {}",
                            word(now.state)
                        )));
                    }
                    settle(conn, &id, to, &ts).await?;
                    changed(
                        conn,
                        &ctx,
                        Actor::user(&ctx.principal_id),
                        &project,
                        &id,
                        &ts,
                    )
                    .await?;
                    Ok(load(conn, &project, &id).await?)
                })
            })
            .await
    }
}

impl StructureException {
    fn stands(&self) -> bool {
        matches!(self.state, ExceptionState::Asked | ExceptionState::Granted)
    }
}

async fn settle(
    conn: &mut Tx,
    id: &str,
    state: ExceptionState,
    ts: &str,
) -> Result<(), StorageError> {
    sqlx::query("UPDATE structure_exception SET state = ?, answered_at = ? WHERE id = ?")
        .bind(word(state))
        .bind(ts)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

async fn changed(
    conn: &mut Tx,
    ctx: &CommandContext,
    actor: Actor,
    project: &ProjectId,
    id: &str,
    ts: &str,
) -> Result<(), StorageError> {
    let event = JournalEntry::new("StructureExceptionChanged", actor)
        .with_project(project.as_str())
        .with_payload(serde_json::json!({"id": id}));
    JournalEntry::append_event(conn, event, ts).await?;
    CommandContext::record_command(
        conn,
        ctx,
        "Project",
        project.as_str(),
        "StructureException",
        id,
        ts,
    )
    .await?;
    Ok(())
}

async fn load(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    id: &str,
) -> Result<StructureException, StorageError> {
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM structure_exception WHERE project_id = ? AND id = ?",
    )))
    .bind(project.as_str())
    .bind(id)
    .fetch_optional(conn)
    .await?;
    read(row.ok_or(StorageError::NotFound("structure exception"))?)
}

fn read(row: Row) -> Result<StructureException, StorageError> {
    let (id, path, to_layer, reason, state, asked_by, created_at) = row;
    Ok(StructureException {
        id,
        path,
        to_layer,
        reason,
        state: serde_json::from_value(serde_json::Value::String(state))?,
        asked_by,
        created_at,
    })
}

fn word(state: ExceptionState) -> &'static str {
    match state {
        ExceptionState::Asked => "asked",
        ExceptionState::Granted => "granted",
        ExceptionState::Declined => "declined",
        ExceptionState::Withdrawn => "withdrawn",
    }
}

/// A path relative to the project, without its last `/`. The whole project is no
/// exception but another structure.
fn place(path: &str) -> Result<String, StandardsError> {
    let path = path.trim().replace('\\', "/");
    let path = path.trim_start_matches("./").trim_end_matches(['/', '*']);
    let path = path.trim_end_matches('/');
    let bad = path.is_empty()
        || path.starts_with('/')
        || path.contains([':', '*'])
        || path.split('/').any(|p| matches!(p, "" | "." | ".."));
    if bad {
        return Err(StandardsError::InvalidException(
            "path is one file or folder of the project, relative to it".into(),
        ));
    }
    Ok(path.to_string())
}

/// `kind.layer` for a layer named so, or by its id alone when one kind has it.
fn layer(standards: &EffectiveStandards, named: &str) -> Result<String, StandardsError> {
    let named = named.trim().replace('/', ".");
    let all: Vec<(String, &str)> = (standards.base.parts.iter())
        .flat_map(|p| (p.layers.iter()).map(|l| (format!("{}.{}", p.name, l.id), l.id.as_str())))
        .collect();
    let mut found = all
        .iter()
        .filter(|(full, id)| *full == named || *id == named);
    match (found.next(), found.next()) {
        (Some((full, _)), None) => Ok(full.clone()),
        _ => {
            let names: Vec<_> = all.iter().map(|(full, _)| full.as_str()).collect();
            Err(StandardsError::InvalidException(format!(
                "to_layer is one of: {}",
                names.join(", ")
            )))
        }
    }
}
