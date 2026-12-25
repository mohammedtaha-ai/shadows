//! A project's exceptions, from the grant to the withdrawal.

use super::{StandardsStore, structures};
use crate::{
    EffectiveStandards, ExceptionEnd, ExceptionGrant, ExceptionState, LayerRef, Standards,
    StructureException,
};
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_projects::{ProjectId, Projects};
use sqlx::SqliteConnection;

const EXCEPTION: &str = "StructureException";

type Row = (
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    Option<String>,
);

impl StandardsStore {
    pub(crate) async fn grant(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
        grant: ExceptionGrant,
    ) -> Result<(), StorageError> {
        let (ctx, project, now) = (ctx.clone(), project.clone(), Storage::now());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    let replayed =
                        CommandContext::classify(conn, &ctx, "Project", project.as_str()).await?;
                    if replayed.is_some() {
                        return Ok(());
                    }
                    Projects::require_live_in(conn, &project).await?;
                    let standards = structures::alone_in(conn, &project).await?;
                    let (grant, layer) = grant
                        .checked(&standards, day(&now))
                        .map_err(StorageError::Constraint)?;
                    let (last_day, ends_when) = match grant.ends {
                        Some(ExceptionEnd::On(day)) => (Some(day), None),
                        Some(ExceptionEnd::When(words)) => (None, Some(words)),
                        None => (None, None),
                    };
                    let id = uuid::Uuid::new_v4().to_string();
                    sqlx::query(
                        "INSERT INTO structure_exception (id,project_id,number,path,to_kind,to_layer,
                            reason,granted_by,last_day,ends_when,created_at)
                         SELECT ?1,?2,COALESCE(MAX(number),0)+1,?3,?4,?5,?6,'person',?7,?8,?9
                           FROM structure_exception WHERE project_id=?2",
                    )
                    .bind(&id)
                    .bind(project.as_str())
                    .bind(&grant.path)
                    .bind(&layer.part_kind)
                    .bind(&layer.layer)
                    .bind(&grant.reason)
                    .bind(&last_day)
                    .bind(&ends_when)
                    .bind(&now)
                    .execute(&mut *conn)
                    .await?;
                    changed(conn, &ctx, &project, &id, &now).await
                })
            })
            .await
    }

    pub(crate) async fn withdraw(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
        exception: &str,
    ) -> Result<(), StorageError> {
        let (ctx, project, id, now) = (
            ctx.clone(),
            project.clone(),
            exception.to_owned(),
            Storage::now(),
        );
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    let replayed =
                        CommandContext::classify(conn, &ctx, "Project", project.as_str()).await?;
                    if replayed.is_some() {
                        return Ok(());
                    }
                    Projects::require_live_in(conn, &project).await?;
                    let withdrawn = sqlx::query(
                        "UPDATE structure_exception SET withdrawn_at=?
                          WHERE id=? AND project_id=? AND withdrawn_at IS NULL",
                    )
                    .bind(&now)
                    .bind(&id)
                    .bind(project.as_str())
                    .execute(&mut *conn)
                    .await?;
                    if withdrawn.rows_affected() == 0 {
                        return Err(StorageError::NotFound("structure exception"));
                    }
                    changed(conn, &ctx, &project, &id, &now).await
                })
            })
            .await
    }
}

impl Standards {
    /// The exceptions the person did not withdraw, in the order they were granted. An expired
    /// one says so.
    pub async fn exceptions_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Vec<StructureException>, StorageError> {
        let rows = rows(conn, project).await?.into_iter();
        Ok(rows
            .filter(|(_, withdrawn)| !withdrawn)
            .map(|(exception, _)| exception)
            .collect())
    }
}

/// Those that hold now: not ended, and for a layer the project's structure has.
pub(super) async fn holding(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    standards: &EffectiveStandards,
) -> Result<Vec<StructureException>, StorageError> {
    let mut exceptions = Standards::exceptions_in(conn, project).await?;
    exceptions.retain(|exception| {
        exception.state == ExceptionState::Granted && standards.layer(&exception.to_layer).is_some()
    });
    Ok(exceptions)
}

/// Those a turn recorded, whatever became of them since.
pub(super) async fn recorded(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    ids: &[String],
) -> Result<Vec<StructureException>, StorageError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = rows(conn, project).await?.into_iter();
    Ok(rows
        .map(|(exception, _)| exception)
        .filter(|exception| ids.contains(&exception.id))
        .collect())
}

/// Every exception of the project, each with whether it was withdrawn.
async fn rows(
    conn: &mut SqliteConnection,
    project: &ProjectId,
) -> Result<Vec<(StructureException, bool)>, StorageError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, path, to_kind, to_layer, reason, granted_by, last_day, ends_when, created_at,
                withdrawn_at
           FROM structure_exception WHERE project_id=? ORDER BY number",
    )
    .bind(project.as_str())
    .fetch_all(conn)
    .await?;
    let now = Storage::now();
    Ok(rows
        .into_iter()
        .map(
            |(id, path, kind, layer, reason, granted_by, last_day, ends_when, created_at, gone)| {
                let ended = last_day.as_deref().is_some_and(|last| last < day(&now));
                let to_layer = LayerRef {
                    part_kind: Some(kind),
                    layer,
                };
                let exception = StructureException {
                    id,
                    path,
                    to_layer: to_layer.to_string(),
                    reason,
                    granted_by,
                    ends: (last_day.map(ExceptionEnd::On)).or(ends_when.map(ExceptionEnd::When)),
                    state: if ended {
                        ExceptionState::Expired
                    } else {
                        ExceptionState::Granted
                    },
                    created_at,
                };
                (exception, gone.is_some())
            },
        )
        .collect())
}

/// The day of a stored time.
fn day(at: &str) -> &str {
    &at[..10]
}

/// The event every reader of the project's standards already follows, and the command's record.
async fn changed(
    conn: &mut Tx,
    ctx: &CommandContext,
    project: &ProjectId,
    exception: &str,
    now: &str,
) -> Result<(), StorageError> {
    let event = JournalEntry::new("ProjectStandardsSaved", Actor::user(&ctx.principal_id))
        .with_project(project.as_str())
        .with_payload(serde_json::json!({ "exception": exception }));
    JournalEntry::append_event(conn, event, now).await?;
    let project = project.as_str();
    CommandContext::record_command(conn, ctx, "Project", project, EXCEPTION, exception, now).await
}
