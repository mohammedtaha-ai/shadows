//! The person's approval of one element revision.
use core_db::{CommandContext, JournalEntry, Storage, StorageError};
use core_grants::{ApprovalRequest, ApprovedBy, Approver, Grants, PlannerApprover, Writer};
use core_threads::Threads;
use sqlx::SqliteConnection;

use super::DesignStore;
use crate::{DesignElement, DesignError, ProjectId};

pub(super) struct Approval;

impl Approval {
    /// Who approves, with the person's message that asked for it when a Planner does.
    pub(super) async fn check(
        conn: &mut SqliteConnection,
        approver: &Approver,
        project: &ProjectId,
    ) -> Result<ApprovedBy, DesignError> {
        core_projects::Projects::require_live_in(conn, project).await?;
        if let Approver::Planner(PlannerApprover {
            writer: Writer::Planner { thread, .. },
            turn,
            ..
        }) = approver
        {
            core_operations::Operations::require_running_in(conn, thread, turn).await?;
        }
        let request = match Grants::authorise_in(conn, approver, project).await? {
            Some(entry_id) => {
                let (thread_id, ordinal) = Threads::entry_in(conn, &entry_id).await?;
                Some(ApprovalRequest {
                    thread_id,
                    entry_id,
                    ordinal,
                })
            }
            None => None,
        };
        Ok(ApprovedBy {
            principal: "user:local".into(),
            agent: approver.agent(),
            request,
        })
    }
}

impl Approval {
    /// An external agent approves only what its own connection wrote.
    pub(super) fn check_writer(approver: &Approver, written_by: &str) -> Result<(), DesignError> {
        match approver {
            Approver::External(external)
                if external.writer.grant().map(|g| g.as_str()) != Some(written_by) =>
            {
                Err(core_grants::GrantsError::GrantScopeMessage(
                    "an external agent approves only what it wrote".into(),
                )
                .into())
            }
            _ => Ok(()),
        }
    }
}

impl DesignStore {
    pub(crate) async fn approve_element_in(
        &self,
        mut ctx: CommandContext,
        project: ProjectId,
        id: String,
        revision: i64,
        approver: Approver,
    ) -> Result<DesignElement, DesignError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let approval = Approval::check(conn, &approver, &project).await?;
                    ctx.agent = Some(approver.agent());
                    let latest = Self::element_in(conn, &project, &id, None)
                        .await?
                        .ok_or(StorageError::NotFound("element"))?;
                    let replayed =
                        CommandContext::classify(conn, &ctx, "Project", project.as_str()).await?;
                    if replayed.is_some() {
                        return Ok(latest);
                    }
                    if latest.revision != revision || latest.deleted {
                        return Err(DesignError::ElementStale(format!(
                            "{id} r{revision} is not its latest revision; read it again"
                        )));
                    }
                    Approval::check_writer(&approver, &latest.written_by)?;
                    if latest.approved_at.is_some() {
                        return Ok(latest);
                    }
                    let ts = Storage::now();
                    sqlx::query(
                        "UPDATE design_elements SET approved_at=?, approved_by_json=?
                          WHERE project_id=? AND element_id=? AND revision=?",
                    )
                    .bind(&ts)
                    .bind(serde_json::to_string(&approval)?)
                    .bind(project.as_str())
                    .bind(&id)
                    .bind(revision)
                    .execute(&mut *conn)
                    .await?;
                    let event = JournalEntry::new("DesignElementChanged", approver.actor())
                        .with_project(project.as_str())
                        .with_payload(serde_json::json!({
                            "project_id": project, "element_id": id, "revision": revision,
                        }));
                    JournalEntry::append_event(conn, event, &ts).await?;
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Project",
                        project.as_str(),
                        "Element",
                        &format!("{id}@{revision}"),
                        &ts,
                    )
                    .await?;
                    Ok(DesignElement {
                        approved_at: Some(ts),
                        ..latest
                    })
                })
            })
            .await
    }
}
