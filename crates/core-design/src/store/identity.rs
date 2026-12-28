//! Persistence of the identity's versions.
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError};
use core_grants::{ApprovedBy, Approver, Writer};
use core_projects::Projects;
use sqlx::{FromRow, SqliteConnection};

use super::{DesignStore, element_approval::Approval, proposal_origin::ProposalOrigin};
use crate::{
    DesignError, Identity, IdentityContent, IdentityInput, IdentityView, OperationId, ProjectId,
};

#[derive(FromRow)]
struct IdentityRow {
    version: i64,
    label: String,
    content_json: String,
    written_by: String,
    created_at: String,
    approved_at: Option<String>,
    approved_by_json: Option<String>,
}

impl IdentityRow {
    fn view(self) -> Result<Identity, DesignError> {
        let content: IdentityContent = serde_json::from_str(&self.content_json)?;
        let approved_by: Option<ApprovedBy> = self
            .approved_by_json
            .map(|json| serde_json::from_str(&json))
            .transpose()?;
        Ok(Identity {
            version: self.version,
            label: self.label,
            contrast: content.low_contrast(),
            content,
            written_by: self.written_by,
            created_at: self.created_at,
            approved_at: self.approved_at,
            approved_by,
        })
    }
}

impl DesignStore {
    pub(crate) async fn identity_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<IdentityView, DesignError> {
        let rows: Vec<IdentityRow> = sqlx::query_as(
            "SELECT version,label,content_json,written_by,created_at,approved_at,approved_by_json
               FROM design_identity WHERE project_id=? ORDER BY version DESC",
        )
        .bind(project.as_str())
        .fetch_all(conn)
        .await?;
        let versions = rows
            .into_iter()
            .map(IdentityRow::view)
            .collect::<Result<Vec<_>, _>>()?;
        let current = versions
            .iter()
            .filter(|v| v.approved_at.is_some())
            .max_by(|a, b| (&a.approved_at, a.version).cmp(&(&b.approved_at, b.version)))
            .or(versions.first())
            .cloned();
        Ok(IdentityView { current, versions })
    }

    async fn identity_version(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        version: i64,
    ) -> Result<Identity, DesignError> {
        Self::identity_in(conn, project)
            .await?
            .versions
            .into_iter()
            .find(|v| v.version == version)
            .ok_or_else(|| StorageError::NotFound("identity version").into())
    }

    pub(crate) async fn put_identity_in(
        &self,
        ctx: CommandContext,
        writer: Writer,
        project: ProjectId,
        turn: Option<OperationId>,
        input: IdentityInput,
    ) -> Result<Identity, DesignError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    Projects::require_live_in(conn, &project).await?;
                    let origin = match &writer {
                        Writer::Person => None,
                        writer => {
                            Some(ProposalOrigin::new(conn, writer, &project, turn.as_ref()).await?)
                        }
                    };
                    if let Some(version) =
                        CommandContext::classify(conn, &ctx, "Project", project.as_str()).await?
                    {
                        let version = version
                            .parse()
                            .map_err(|_| StorageError::NotFound("identity command outcome"))?;
                        return Self::identity_version(conn, &project, version).await;
                    }
                    if let Some(origin) = &origin {
                        origin.require_running(conn).await?;
                    }
                    let ts = Storage::now();
                    let version: i64 = sqlx::query_scalar(
                        "INSERT INTO design_identity
                                (project_id,version,label,content_json,written_by,created_at)
                         SELECT ?1,COALESCE(MAX(version),0)+1,?2,?3,?4,?5
                           FROM design_identity WHERE project_id=?1
                         RETURNING version",
                    )
                    .bind(project.as_str())
                    .bind(&input.label)
                    .bind(serde_json::to_string(&input.content)?)
                    .bind(&ctx.principal_id)
                    .bind(&ts)
                    .fetch_one(&mut *conn)
                    .await?;
                    let event = match &origin {
                        Some(origin) => origin.journal("IdentityChanged"),
                        None => JournalEntry::new("IdentityChanged", Actor::user("local"))
                            .with_project(project.as_str()),
                    };
                    let event = event.with_payload(
                        serde_json::json!({"project_id": project, "version": version}),
                    );
                    JournalEntry::append_event(conn, event, &ts).await?;
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Project",
                        project.as_str(),
                        "Identity",
                        &version.to_string(),
                        &ts,
                    )
                    .await?;
                    Self::identity_version(conn, &project, version).await
                })
            })
            .await
    }

    /// Approving again the version that is current changes nothing; approving an older one goes
    /// back to it.
    pub(crate) async fn approve_identity_in(
        &self,
        mut ctx: CommandContext,
        project: ProjectId,
        version: i64,
        approver: Approver,
    ) -> Result<Identity, DesignError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let approval = Approval::check(conn, &approver, &project).await?;
                    ctx.agent = Some(approver.agent());
                    if CommandContext::classify(conn, &ctx, "Project", project.as_str())
                        .await?
                        .is_some()
                    {
                        return Self::identity_version(conn, &project, version).await;
                    }
                    let found = Self::identity_version(conn, &project, version).await?;
                    Approval::check_writer(&approver, &found.written_by)?;
                    let ts = Storage::now();
                    sqlx::query(
                        "UPDATE design_identity SET approved_at=?, approved_by_json=?
                          WHERE project_id=? AND version=?",
                    )
                    .bind(&ts)
                    .bind(serde_json::to_string(&approval)?)
                    .bind(project.as_str())
                    .bind(version)
                    .execute(&mut *conn)
                    .await?;
                    let event = JournalEntry::new("IdentityChanged", approver.actor())
                        .with_project(project.as_str())
                        .with_payload(
                            serde_json::json!({"project_id": project, "version": version}),
                        );
                    JournalEntry::append_event(conn, event, &ts).await?;
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Project",
                        project.as_str(),
                        "Identity",
                        &version.to_string(),
                        &ts,
                    )
                    .await?;
                    Self::identity_version(conn, &project, version).await
                })
            })
            .await
    }
}
