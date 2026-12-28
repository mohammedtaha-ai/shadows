//! Grant persistence over the shared serialized database handle.
mod external;
use sqlx::SqliteConnection;

#[cfg(feature = "test-support")]
use super::model::IssuedGrant;
use super::model::{Grant, GrantId, GrantKind, TaskScope, Token};
use super::{Grants, GrantsError, Writer};
#[cfg(feature = "test-support")]
use core_db::CommandContext;
use core_db::{Actor, JournalEntry, Storage, StorageError};
use core_projects::ProjectId;
use core_threads::ThreadId;
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct GrantsStore {
    storage: Arc<Storage>,
}

#[derive(sqlx::FromRow)]
struct WriterGrantRow {
    kind: String,
    thread_id: Option<String>,
    project_id: String,
    designer: bool,
    reader: bool,
}

impl GrantsStore {
    pub(super) fn with_storage(storage: Arc<Storage>) -> Self {
        Self { storage }
    }
    #[cfg(feature = "test-support")]
    pub(super) async fn issue_project_grant(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
    ) -> Result<IssuedGrant, StorageError> {
        let (ctx, project, ts) = (ctx.clone(), project.clone(), Storage::now());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    if let Some(id) =
                        CommandContext::classify(conn, &ctx, "Project", project.as_str()).await?
                    {
                        let grant = load_grant(conn, &GrantId::from_stored(id)).await?;
                        return Ok(IssuedGrant { grant, token: None });
                    }
                    core_projects::Projects::require_live_in(conn, &project).await?;
                    let actor = Actor::user(&ctx.principal_id);
                    let (grant, token) =
                        insert_grant(conn, &project, None, None, Sees::Role, actor, &ts).await?;
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Project",
                        project.as_str(),
                        "McpGrant",
                        grant.id.as_str(),
                        &ts,
                    )
                    .await?;
                    Ok(IssuedGrant {
                        grant,
                        token: Some(token),
                    })
                })
            })
            .await
    }
    pub(super) async fn issue_thread_grant_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        thread: &ThreadId,
    ) -> Result<(Grant, Token), StorageError> {
        insert_grant(
            conn,
            project,
            Some(thread),
            None,
            Sees::Role,
            Actor::system(),
            &Storage::now(),
        )
        .await
    }
    pub(super) async fn issue_executor_grant_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        thread: &ThreadId,
        scope: TaskScope,
    ) -> Result<(Grant, Token), StorageError> {
        insert_grant(
            conn,
            project,
            Some(thread),
            Some(scope),
            Sees::Role,
            Actor::system(),
            &Storage::now(),
        )
        .await
    }
    pub(super) async fn issue_reader_grant_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        thread: &ThreadId,
    ) -> Result<(Grant, Token), StorageError> {
        let (actor, ts) = (Actor::system(), Storage::now());
        insert_grant(conn, project, Some(thread), None, Sees::Area, actor, &ts).await
    }
    pub(super) async fn issue_assistant_grant_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        thread: &ThreadId,
    ) -> Result<(Grant, Token), StorageError> {
        let (actor, ts) = (Actor::system(), Storage::now());
        insert_grant(
            conn,
            project,
            Some(thread),
            None,
            Sees::Projects,
            actor,
            &ts,
        )
        .await
    }
    #[cfg(feature = "test-support")]
    pub(super) async fn revoke_grant(
        &self,
        ctx: &CommandContext,
        id: &GrantId,
    ) -> Result<Grant, StorageError> {
        let (ctx, id, ts) = (ctx.clone(), id.clone(), Storage::now());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    if CommandContext::classify(conn, &ctx, "Grant", id.as_str())
                        .await?
                        .is_some()
                    {
                        return load_grant(conn, &id).await;
                    }
                    let grant = find_grant(conn, &id)
                        .await?
                        .filter(|g| g.kind == GrantKind::Project)
                        .ok_or(StorageError::NotFound("project grant"))?;
                    revoke_in(conn, &grant, Actor::user(&ctx.principal_id), &ts).await?;
                    let (scope, key) = ("Grant", id.as_str());
                    CommandContext::record_command(conn, &ctx, scope, key, "McpGrant", key, &ts)
                        .await?;
                    load_grant(conn, &id).await
                })
            })
            .await
    }
    pub(super) async fn revoke_thread_grant(&self, id: &GrantId) -> Result<(), StorageError> {
        let (id, ts) = (id.clone(), Storage::now());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    let grant = find_grant(conn, &id)
                        .await?
                        .filter(|g| g.kind != GrantKind::Project)
                        .ok_or(StorageError::NotFound("thread grant"))?;
                    revoke_in(conn, &grant, Actor::system(), &ts).await
                })
            })
            .await
    }
    pub(super) async fn design_origin(
        &self,
        grant: &Grant,
    ) -> Result<core_threads::DesignOrigin, crate::GrantsError> {
        let thread = grant
            .thread_id
            .as_ref()
            .ok_or(crate::GrantsError::GrantScope)?;
        let mut tx = self
            .storage
            .reader()
            .begin()
            .await
            .map_err(StorageError::from)?;
        crate::Grants::check_designer_in(&mut tx, grant, thread).await?;
        core_threads::Threads::get_in(&mut tx, thread)
            .await?
            .design_origin
            .ok_or(crate::GrantsError::GrantScope)
    }
    pub(super) async fn revoke_all_thread_grants(&self) -> Result<u64, StorageError> {
        let ts = Storage::now();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    let live: Vec<GrantRow> = sqlx::query_as(
                        "SELECT id, kind, project_id, thread_id, created_at, revoked_at,
                scope_workflow, scope_version, scope_task, designer, reader, assistant \
                        FROM mcp_grant\n                      \
                        WHERE kind IN ('thread', 'executor') AND revoked_at IS NULL \
                        ORDER BY id",
                    )
                    .fetch_all(&mut *conn)
                    .await?;
                    let mut revoked = 0;
                    for row in live {
                        revoke_in(conn, &into_grant(row)?, Actor::system(), &ts).await?;
                        revoked += 1;
                    }
                    Ok(revoked)
                })
            })
            .await
    }
    /// `grant` as `conn` sees it now: unknown or revoked is `GrantInvalid`; a
    /// stored grant whose kind, project, thread or task differs from the one
    /// the request authenticated is `GrantScope`.
    pub(super) async fn check_live_in(
        conn: &mut SqliteConnection,
        grant: &Grant,
    ) -> Result<(), GrantsError> {
        let stored = find_grant(conn, &grant.id).await?;
        let Some(stored) = stored.filter(|g| g.revoked_at.is_none()) else {
            return Err(GrantsError::GrantInvalid);
        };
        let same = stored.kind == grant.kind
            // The assistant's own project only holds its conversations: it looks at any other.
            && (stored.project_id == grant.project_id || stored.kind == GrantKind::Assistant)
            && stored.thread_id == grant.thread_id
            && stored.scope == grant.scope;
        if same {
            Ok(())
        } else {
            Err(GrantsError::GrantScope)
        }
    }
    pub(super) async fn grant_for_token(&self, raw: &str) -> Result<Option<Grant>, StorageError> {
        let row: Option<GrantRow> = sqlx::query_as(
            "SELECT id, kind, project_id, thread_id, created_at, revoked_at,
                scope_workflow, scope_version, scope_task, designer, reader, assistant
                FROM mcp_grant \
            WHERE token_hash = ? AND revoked_at IS NULL
              AND NOT EXISTS (SELECT 1 FROM external_connection_project
                              WHERE grant_id = mcp_grant.id)",
        )
        .bind(Token::hash_token(raw))
        .fetch_optional(self.storage.reader())
        .await?;
        row.map(into_grant).transpose()
    }
    #[cfg(feature = "test-support")]
    pub(super) async fn list_project_grants(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<Grant>, StorageError> {
        let mut snapshot = self.storage.reader().begin().await?;
        match core_projects::Projects::require_live_in(&mut snapshot, project).await {
            Ok(()) => {}
            Err(StorageError::NotFound(_)) => return Ok(Vec::new()),
            Err(error) => return Err(error),
        }
        let rows: Vec<GrantRow> = sqlx::query_as(
            "SELECT g.id, g.kind, g.project_id, g.thread_id, g.created_at, g.revoked_at,
                    g.scope_workflow, g.scope_version, g.scope_task, g.designer, g.reader,
                    g.assistant
               FROM mcp_grant g
               JOIN durable_event e
                 ON e.kind = 'McpGrantIssued' AND e.project_id = g.project_id
                AND json_extract(e.payload_json, '$.grant_id') = g.id
              WHERE g.project_id = ? AND g.kind = 'project'
              ORDER BY e.seq DESC",
        )
        .bind(project.as_str())
        .fetch_all(&mut *snapshot)
        .await?;
        rows.into_iter().map(into_grant).collect()
    }
}

type GrantRow = (
    String,
    String,
    String,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    bool,
    bool,
    bool,
);

fn into_grant(g: GrantRow) -> Result<Grant, StorageError> {
    let (
        id,
        kind,
        project,
        thread,
        created_at,
        revoked_at,
        workflow,
        version,
        task,
        designer,
        reader,
        assistant,
    ) = g;
    let kind = match kind.as_str() {
        "thread" if designer => GrantKind::Designer,
        "thread" if reader => GrantKind::Reader,
        "thread" if assistant => GrantKind::Assistant,
        "thread" => GrantKind::Thread,
        "project" => GrantKind::Project,
        "executor" => GrantKind::Executor,
        _ => return Err(StorageError::Constraint(format!("mcp_grant.kind {kind}"))),
    };
    let scope = match (workflow, version, task) {
        (Some(workflow), Some(version), Some(task)) => Some(TaskScope {
            workflow,
            version,
            task: u32::try_from(task)
                .map_err(|_| StorageError::Constraint("mcp_grant.scope_task".into()))?,
        }),
        _ => None,
    };
    Ok(Grant {
        id: GrantId::from_stored(id),
        kind,
        project_id: ProjectId::from_recorded(project),
        thread_id: thread.map(ThreadId::from_recorded),
        created_at,
        revoked_at,
        scope,
    })
}

async fn find_grant(
    conn: &mut SqliteConnection,
    id: &GrantId,
) -> Result<Option<Grant>, StorageError> {
    let row: Option<GrantRow> = sqlx::query_as(
        "SELECT id, kind, project_id, thread_id, created_at, revoked_at,
                scope_workflow, scope_version, scope_task, designer, reader, assistant
                FROM mcp_grant WHERE \
        id = ?",
    )
    .bind(id.as_str())
    .fetch_optional(&mut *conn)
    .await?;
    row.map(into_grant).transpose()
}

async fn load_grant(conn: &mut SqliteConnection, id: &GrantId) -> Result<Grant, StorageError> {
    find_grant(conn, id)
        .await?
        .ok_or(StorageError::NotFound("grant"))
}
/// What a conversation's grant is for, when it is not the Planner's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sees {
    /// Its role says it.
    Role,
    /// One area of a project being taken in.
    Area,
    /// Every project, as the person's assistant.
    Projects,
}

async fn insert_grant(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    thread: Option<&ThreadId>,
    scope: Option<TaskScope>,
    sees: Sees,
    actor: Actor,
    ts: &str,
) -> Result<(Grant, Token), StorageError> {
    let kind = match (thread, &scope) {
        (Some(_), Some(_)) => GrantKind::Executor,
        (Some(_), None) => GrantKind::Thread,
        (None, _) => GrantKind::Project,
    };
    let designer = match (kind, thread) {
        (GrantKind::Thread, Some(thread)) => {
            core_threads::Threads::is_designer_in(conn, thread).await?
        }
        _ => false,
    };
    let (id, token) = (GrantId::generate(), Token::generate());
    sqlx::query(
        "INSERT INTO mcp_grant (id, kind, thread_id, project_id, token_hash, created_at,
                                scope_workflow, scope_version, scope_task, designer, reader,
                                assistant)
         VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(id.as_str())
    .bind(kind.as_str())
    .bind(thread.map(ThreadId::as_str))
    .bind(project.as_str())
    .bind(token.hash())
    .bind(ts)
    .bind(scope.as_ref().map(|s| s.workflow.as_str()))
    .bind(scope.as_ref().map(|s| s.version))
    .bind(scope.as_ref().map(|s| i64::from(s.task)))
    .bind(designer)
    .bind(sees == Sees::Area)
    .bind(sees == Sees::Projects)
    .execute(&mut *conn)
    .await?;
    let role = match kind {
        _ if designer => GrantKind::Designer,
        _ if sees == Sees::Area => GrantKind::Reader,
        _ if sees == Sees::Projects => GrantKind::Assistant,
        kind => kind,
    };
    let payload = serde_json::json!({ "grant_id": id, "kind": role.as_str() });
    let event = JournalEntry::new("McpGrantIssued", actor).with_project(project.as_str());
    let event = match thread {
        Some(thread) => event.with_thread(thread.as_str()),
        None => event,
    };
    JournalEntry::append_event(conn, event.with_payload(payload).clone(), ts).await?;
    Ok((load_grant(conn, &id).await?, token))
}
async fn revoke_in(
    conn: &mut SqliteConnection,
    grant: &Grant,
    actor: Actor,
    ts: &str,
) -> Result<(), StorageError> {
    let revoked =
        sqlx::query("UPDATE mcp_grant SET revoked_at = ? WHERE id = ? AND revoked_at IS NULL")
            .bind(ts)
            .bind(grant.id.as_str())
            .execute(&mut *conn)
            .await?;
    if revoked.rows_affected() == 0 {
        return Ok(());
    }
    let payload = serde_json::json!({ "grant_id": grant.id });
    let event = JournalEntry::new("McpGrantRevoked", actor).with_project(grant.project_id.as_str());
    let event = match &grant.thread_id {
        Some(thread) => event.with_thread(thread.as_str()),
        None => event,
    };
    JournalEntry::append_event(conn, event.with_payload(payload).clone(), ts)
        .await
        .map(|_| ())
}
impl Grants {
    pub async fn check_designer_in(
        conn: &mut SqliteConnection,
        grant: &Grant,
        thread: &ThreadId,
    ) -> Result<(), GrantsError> {
        let active: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM mcp_grant
             WHERE id=? AND project_id=? AND thread_id=? AND designer=1 AND revoked_at IS NULL)",
        )
        .bind(grant.id.as_str())
        .bind(grant.project_id.as_str())
        .bind(thread.as_str())
        .fetch_one(conn)
        .await
        .map_err(StorageError::from)?;
        if !active || grant.kind != GrantKind::Designer {
            return Err(GrantsError::GrantScope);
        }
        Ok(())
    }
    pub async fn revoke_project_grants_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        actor: Actor,
        ts: &str,
    ) -> Result<(), StorageError> {
        let live: Vec<GrantRow> = sqlx::query_as(
            "SELECT id, kind, project_id, thread_id, created_at, revoked_at,
                scope_workflow, scope_version, scope_task, designer, reader, assistant
                FROM mcp_grant
          WHERE kind = 'project' AND project_id = ? AND revoked_at IS NULL ORDER BY id",
        )
        .bind(project.as_str())
        .fetch_all(&mut *conn)
        .await?;
        for row in live {
            revoke_in(conn, &into_grant(row)?, actor.clone(), ts).await?;
        }
        Ok(())
    }
    pub async fn revoke_thread_grants_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        actor: Actor,
        ts: &str,
    ) -> Result<(), StorageError> {
        let live: Vec<GrantRow> = sqlx::query_as(
            "SELECT id, kind, project_id, thread_id, created_at, revoked_at,
                scope_workflow, scope_version, scope_task, designer, reader, assistant
                FROM mcp_grant
          WHERE kind IN ('thread','executor') AND thread_id = ?
            AND revoked_at IS NULL ORDER BY id",
        )
        .bind(thread.as_str())
        .fetch_all(&mut *conn)
        .await?;
        for row in live {
            revoke_in(conn, &into_grant(row)?, actor.clone(), ts).await?;
        }
        Ok(())
    }
}

impl Grants {
    pub async fn check_writer(
        conn: &mut SqliteConnection,
        writer: &Writer,
        project: &ProjectId,
    ) -> Result<(), GrantsError> {
        let Some(grant) = writer.grant() else {
            return Ok(());
        };
        let row: WriterGrantRow = sqlx::query_as(
            "SELECT kind, thread_id, project_id, designer, reader, assistant
                FROM mcp_grant
             WHERE id = ? AND revoked_at IS NULL",
        )
        .bind(grant.as_str())
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(GrantsError::GrantInvalid)?;
        let in_scope = match writer {
            Writer::Planner {
                thread: own_thread, ..
            } => {
                row.kind == "thread"
                    && !row.designer
                    && !row.reader
                    && row.thread_id.as_deref() == Some(own_thread.as_str())
                    && row.project_id == project.as_str()
            }
            Writer::Designer {
                thread: own_thread, ..
            } => {
                row.designer
                    && row.thread_id.as_deref() == Some(own_thread.as_str())
                    && row.project_id == project.as_str()
            }
            Writer::External { .. } => row.kind == "project" && row.project_id == project.as_str(),
            Writer::Person => true,
        };
        if in_scope {
            Ok(())
        } else {
            Err(GrantsError::GrantScope)
        }
    }
}
