//! One job: the rows of modes, permissions and each project's policy and copied files.
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_projects::{ProjectId, Projects};
use sqlx::Row;
use sqlx::sqlite::SqliteRow;

use super::{PROJECT, Store, unreadable};
use crate::error::WorkspacesError;
use crate::model::WorkOwner;
use crate::settings::{DirectGrant, DirectRequest, GrantId, Mode, ModeScope};

const GRANT: &str = "SELECT id, project_id, owner_kind, owner_key, agent, paths_json, ends_at, \
    granted_at, ended_at FROM direct_grant";

/// Which of a project's documents a command writes.
#[derive(Clone, Copy)]
pub(crate) enum ProjectColumn {
    Policy,
    Carry,
}

fn read_grant(row: SqliteRow) -> Result<DirectGrant, WorkspacesError> {
    let (kind, key): (String, String) = (row.get("owner_kind"), row.get("owner_key"));
    Ok(DirectGrant {
        id: GrantId::from_recorded(row.get("id")),
        project_id: ProjectId::from_recorded(row.get("project_id")),
        owner: WorkOwner::from_stored(&kind, &key).ok_or_else(|| unreadable("permission"))?,
        agent: row.get("agent"),
        paths: serde_json::from_str(&row.get::<String, _>("paths_json"))?,
        ends_at: row.get("ends_at"),
        granted_at: row.get("granted_at"),
        ended_at: row.get("ended_at"),
    })
}

async fn load_grant(conn: &mut Tx, id: &str) -> Result<DirectGrant, WorkspacesError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!("{GRANT} WHERE id = ?")))
        .bind(id)
        .fetch_optional(conn)
        .await?;
    read_grant(row.ok_or(StorageError::NotFound("permission"))?)
}

/// Tells the project's readers to read its settings again.
async fn tell_settings(conn: &mut Tx, project: &str) -> Result<(), StorageError> {
    let event =
        JournalEntry::new("WorkSettingsChanged", Actor::user("local")).with_project(project);
    JournalEntry::append_event(conn, event, &Storage::now()).await?;
    Ok(())
}

async fn write_mode(
    conn: &mut Tx,
    scope: &ModeScope,
    mode: Option<Mode>,
) -> Result<(), StorageError> {
    let (kind, project, key) = scope.row();
    let query = match mode {
        Some(mode) => sqlx::query(
            "INSERT INTO work_mode (scope_kind, project_id, scope_key, mode, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (scope_kind, project_id, scope_key)
             DO UPDATE SET mode = excluded.mode, updated_at = excluded.updated_at",
        )
        .bind(kind)
        .bind(project)
        .bind(key)
        .bind(mode.as_str())
        .bind(Storage::now()),
        None => sqlx::query(
            "DELETE FROM work_mode WHERE scope_kind = ? AND project_id = ? AND scope_key = ?",
        )
        .bind(kind)
        .bind(project)
        .bind(key),
    };
    query.execute(conn).await?;
    Ok(())
}

impl Store {
    pub(crate) async fn mode(&self, scope: &ModeScope) -> Result<Option<String>, WorkspacesError> {
        let (kind, project, key) = scope.row();
        Ok(sqlx::query_scalar(
            "SELECT mode FROM work_mode
              WHERE scope_kind = ? AND project_id = ? AND scope_key = ?",
        )
        .bind(kind)
        .bind(project)
        .bind(key)
        .fetch_optional(self.storage.reader())
        .await?)
    }

    pub(crate) async fn set_mode(
        &self,
        ctx: &CommandContext,
        scope: &ModeScope,
        mode: Option<Mode>,
    ) -> Result<(), WorkspacesError> {
        let (ctx, scope) = (ctx.clone(), scope.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let (_, project, _) = scope.row();
                    let place = match &scope {
                        ModeScope::Default => ("Global", ""),
                        _ => (PROJECT, project.as_str()),
                    };
                    let done = CommandContext::classify(conn, &ctx, place.0, place.1).await?;
                    if done.is_some() {
                        return Ok(());
                    }
                    if !project.is_empty() {
                        let id = ProjectId::from_recorded(project.clone());
                        Projects::require_live_in(conn, &id).await?;
                        tell_settings(conn, &project).await?;
                    }
                    write_mode(conn, &scope, mode).await?;
                    let now = Storage::now();
                    CommandContext::record_command(
                        conn, &ctx, place.0, place.1, "WorkMode", "set", &now,
                    )
                    .await?;
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    pub(crate) async fn grant(
        &self,
        ctx: &CommandContext,
        request: DirectRequest,
    ) -> Result<DirectGrant, WorkspacesError> {
        let ctx = ctx.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let project = request.project_id.as_str();
                    if let Some(id) = CommandContext::classify(conn, &ctx, PROJECT, project).await?
                    {
                        return load_grant(conn, &id).await;
                    }
                    Projects::require_live_in(conn, &request.project_id).await?;
                    let now = Storage::now();
                    if let Some(at) = &request.ends_at
                        && Storage::instant(at)? <= Storage::instant(&now)?
                    {
                        let why = "the permission would already be over".to_string();
                        return Err(WorkspacesError::Invalid(why));
                    }
                    // One work has one permission: a new one takes the place of the last.
                    end_grants_in(conn, &request.owner, &now).await?;
                    let id = GrantId::generate();
                    sqlx::query(
                        "INSERT INTO direct_grant (id, project_id, owner_kind, owner_key, agent,
                           paths_json, ends_at, granted_at) VALUES (?,?,?,?,?,?,?,?)",
                    )
                    .bind(id.as_str())
                    .bind(project)
                    .bind(request.owner.kind())
                    .bind(request.owner.key())
                    .bind(&request.agent)
                    .bind(serde_json::to_string(&request.paths)?)
                    .bind(&request.ends_at)
                    .bind(&now)
                    .execute(&mut *conn)
                    .await?;
                    let scope = ModeScope::Work {
                        project_id: request.project_id.clone(),
                        owner: request.owner.clone(),
                    };
                    write_mode(conn, &scope, Some(Mode::Direct)).await?;
                    Self::record(conn, &ctx, project, id.as_str()).await?;
                    tell_settings(conn, project).await?;
                    load_grant(conn, id.as_str()).await
                })
            })
            .await
    }

    pub(crate) async fn withdraw(
        &self,
        ctx: &CommandContext,
        id: &GrantId,
    ) -> Result<DirectGrant, WorkspacesError> {
        let (ctx, id) = (ctx.clone(), id.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let grant = load_grant(conn, id.as_str()).await?;
                    let project = grant.project_id.as_str();
                    let done = CommandContext::classify(conn, &ctx, PROJECT, project).await?;
                    if done.is_some() {
                        return Ok(grant);
                    }
                    sqlx::query(
                        "UPDATE direct_grant SET ended_at = COALESCE(ended_at, ?) WHERE id = ?",
                    )
                    .bind(Storage::now())
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    Self::record(conn, &ctx, project, id.as_str()).await?;
                    tell_settings(conn, project).await?;
                    load_grant(conn, id.as_str()).await
                })
            })
            .await
    }

    pub(crate) async fn end_grants(&self, owner: &WorkOwner) -> Result<(), WorkspacesError> {
        let owner = owner.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move { end_grants_in(conn, &owner, &Storage::now()).await })
            })
            .await
    }

    async fn select_grants(
        &self,
        rest: &str,
        binds: &[&str],
    ) -> Result<Vec<DirectGrant>, WorkspacesError> {
        let text = format!("{GRANT} {rest} ORDER BY granted_at, id");
        let mut query = sqlx::query(sqlx::AssertSqlSafe(text));
        for bind in binds {
            query = query.bind(*bind);
        }
        let rows = query.fetch_all(self.storage.reader()).await?;
        rows.into_iter().map(read_grant).collect()
    }

    pub(crate) async fn grants(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<DirectGrant>, WorkspacesError> {
        let rest = "WHERE project_id = ? AND ended_at IS NULL";
        self.select_grants(rest, &[project.as_str()]).await
    }

    pub(crate) async fn grants_of(
        &self,
        project: &ProjectId,
        owner: &WorkOwner,
    ) -> Result<Vec<DirectGrant>, WorkspacesError> {
        let rest = "WHERE project_id = ? AND owner_kind = ? AND owner_key = ? AND ended_at IS NULL";
        self.select_grants(rest, &[project.as_str(), owner.kind(), &owner.key()])
            .await
    }

    async fn project_text(
        &self,
        column: ProjectColumn,
        project: &ProjectId,
    ) -> Result<Option<String>, WorkspacesError> {
        let text = match column {
            ProjectColumn::Policy => "SELECT policy_json FROM work_project WHERE project_id = ?",
            ProjectColumn::Carry => "SELECT carry_json FROM work_project WHERE project_id = ?",
        };
        let found: Option<Option<String>> = sqlx::query_scalar(text)
            .bind(project.as_str())
            .fetch_optional(self.storage.reader())
            .await?;
        Ok(found.flatten())
    }

    pub(crate) async fn policy(
        &self,
        project: &ProjectId,
    ) -> Result<Option<String>, WorkspacesError> {
        self.project_text(ProjectColumn::Policy, project).await
    }

    pub(crate) async fn carry(
        &self,
        project: &ProjectId,
    ) -> Result<Option<String>, WorkspacesError> {
        self.project_text(ProjectColumn::Carry, project).await
    }

    pub(crate) async fn set_project(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
        column: ProjectColumn,
        text: Option<String>,
    ) -> Result<(), WorkspacesError> {
        let (ctx, project) = (ctx.clone(), project.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let id = project.as_str();
                    let done = CommandContext::classify(conn, &ctx, PROJECT, id).await?;
                    if done.is_some() {
                        return Ok(());
                    }
                    Projects::require_live_in(conn, &project).await?;
                    let write = match column {
                        ProjectColumn::Policy => {
                            "INSERT INTO work_project (project_id, policy_json, updated_at)
                             VALUES (?, ?, ?) ON CONFLICT (project_id) DO UPDATE SET
                               policy_json = excluded.policy_json,
                               updated_at = excluded.updated_at"
                        }
                        ProjectColumn::Carry => {
                            "INSERT INTO work_project (project_id, carry_json, updated_at)
                             VALUES (?, ?, ?) ON CONFLICT (project_id) DO UPDATE SET
                               carry_json = excluded.carry_json,
                               updated_at = excluded.updated_at"
                        }
                    };
                    sqlx::query(write)
                        .bind(id)
                        .bind(text)
                        .bind(Storage::now())
                        .execute(&mut *conn)
                        .await?;
                    Self::record(conn, &ctx, id, id).await?;
                    Ok(tell_settings(conn, id).await?)
                })
            })
            .await
    }
}

/// Ends every permission of the work. Its mode stays set to Direct, which without one is
/// Isolated: never the project's wider setting.
async fn end_grants_in(conn: &mut Tx, owner: &WorkOwner, now: &str) -> Result<(), WorkspacesError> {
    sqlx::query(
        "UPDATE direct_grant SET ended_at = ?
          WHERE owner_kind = ? AND owner_key = ? AND ended_at IS NULL",
    )
    .bind(now)
    .bind(owner.kind())
    .bind(owner.key())
    .execute(&mut *conn)
    .await?;
    Ok(())
}
