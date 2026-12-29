//! Structure proposals: the card, its state now, and the person's answer.

use super::{StandardsStore, library};
use crate::{
    Standards, StandardsError, StructureContent, StructureProposal, StructureProposalStatus,
    VersionRef,
};
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError};
use core_grants::{Grants, Writer};
use core_operations::OperationId;
use core_projects::{ProjectId, Projects};
use core_threads::{NewThreadEntry, ThreadEntryId, ThreadEntryKind, Threads};
use sqlx::SqliteConnection;

pub(crate) struct Checked {
    pub base: Option<VersionRef>,
    pub name: String,
    pub about: String,
    pub note: String,
    pub content: StructureContent,
    pub use_here: bool,
}

/// What approving a proposal saves.
enum Target {
    Next { structure: String },
    New { made_from: Option<i64> },
}

/// Decides it from the library as it is now, so a card is refused for the same reason when it is
/// proposed, read and approved.
async fn target(
    conn: &mut SqliteConnection,
    base: Option<&VersionRef>,
    name: &str,
) -> Result<Target, StandardsError> {
    let mut made_from = None;
    if let Some(VersionRef { id, number }) = base {
        let row = library::structure_row(conn, id).await?;
        let (version, _) = library::find_version(conn, id, Some(*number)).await?;
        if !row.shipped && row.name.to_lowercase() == name.to_lowercase() {
            let (_, latest) = library::find_version(conn, id, None).await?;
            if latest != *number {
                return Err(StandardsError::Invalid(format!(
                    "{} is at version {latest} now, not {number}: read it and propose again",
                    row.name
                )));
            }
            return Ok(Target::Next {
                structure: id.clone(),
            });
        }
        made_from = Some(version);
    }
    library::require_free_name(conn, name).await?;
    Ok(Target::New { made_from })
}

#[derive(sqlx::FromRow)]
struct Row {
    payload_json: String,
    status: String,
    entry_id: String,
    made_version: Option<i64>,
}

async fn view(conn: &mut SqliteConnection, row: Row) -> Result<StructureProposal, StandardsError> {
    let mut proposal: StructureProposal = serde_json::from_str(&row.payload_json)?;
    proposal.status = serde_json::from_value(serde_json::json!(row.status))?;
    let entry = ThreadEntryId::from_recorded(row.entry_id);
    proposal.entry_ordinal = Some(Threads::entry_in(conn, &entry).await?.1);
    if let Some(version) = row.made_version {
        proposal.made = Some(Standards::version_in(conn, version).await?.structure);
    }
    if proposal.status == StructureProposalStatus::Pending {
        proposal.outdated = match target(conn, base(&proposal).as_ref(), &proposal.name).await {
            Ok(_) => None,
            Err(StandardsError::Invalid(reason)) => Some(reason),
            Err(error) => return Err(error),
        };
    }
    Ok(proposal)
}

fn base(proposal: &StructureProposal) -> Option<VersionRef> {
    proposal.base.as_ref().map(|base| VersionRef {
        id: base.id.clone(),
        number: base.number,
    })
}

async fn load(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    id: &str,
) -> Result<StructureProposal, StandardsError> {
    let row: Row = sqlx::query_as(
        "SELECT payload_json,status,entry_id,made_version FROM structure_proposal
          WHERE project_id=? AND id=?",
    )
    .bind(project.as_str())
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(StorageError::NotFound("structure proposal"))?;
    view(conn, row).await
}

impl StandardsStore {
    pub(crate) async fn propose(
        &self,
        ctx: CommandContext,
        writer: Writer,
        turn: OperationId,
        project: ProjectId,
        args: Checked,
    ) -> Result<StructureProposal, StandardsError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let Writer::Planner { thread, .. } = &writer else {
                        return Err(core_grants::GrantsError::GrantScope.into());
                    };
                    Grants::check_writer(conn, &writer, &project).await?;
                    let key = thread.as_str();
                    if let Some(id) = CommandContext::classify(conn, &ctx, "Thread", key).await? {
                        return load(conn, &project, &id).await;
                    }
                    core_operations::Operations::require_running_in(conn, thread, turn.as_str())
                        .await?;
                    Projects::require_live_in(conn, &project).await?;
                    let target = target(conn, args.base.as_ref(), &args.name).await?;
                    let started = match &args.base {
                        Some(VersionRef { id, number }) => {
                            let (version, _) =
                                library::find_version(conn, id, Some(*number)).await?;
                            Some(Standards::version_in(conn, version).await?)
                        }
                        None => None,
                    };
                    let changes = started.as_ref().map_or_else(Vec::new, |base| {
                        args.content.changes_since(&StructureContent {
                            parts: base.parts.clone(),
                            rules: base.rules.clone(),
                        })
                    });
                    if started.is_some() && changes.is_empty() {
                        return Err(StandardsError::Invalid(
                            "nothing differs from the version it starts from".into(),
                        ));
                    }
                    let ts = Storage::now();
                    let proposal = StructureProposal {
                        id: uuid::Uuid::new_v4().to_string(),
                        thread_id: thread.clone(),
                        base: started.map(|base| base.structure),
                        changes,
                        new_version: matches!(target, Target::Next { .. }),
                        name: args.name,
                        about: args.about,
                        note: args.note,
                        content: args.content,
                        use_here: args.use_here,
                        status: StructureProposalStatus::Pending,
                        outdated: None,
                        created_at: ts.clone(),
                        entry_ordinal: None,
                        made: None,
                    };
                    let card = serde_json::to_value(&proposal)?;
                    let entry = Threads::append_entry_in(
                        conn,
                        thread,
                        NewThreadEntry {
                            kind: ThreadEntryKind::StructureProposal,
                            author: writer.actor(),
                            body: &format!("Structure proposal: {}", proposal.name),
                            refs: &[],
                            card: Some(&card),
                            operation_id: Some(turn.as_str()),
                        },
                        &ts,
                    )
                    .await?;
                    sqlx::query(
                        "UPDATE structure_proposal SET status='Superseded',answered_at=?
                          WHERE project_id=? AND status='Pending'",
                    )
                    .bind(&ts)
                    .bind(project.as_str())
                    .execute(&mut *conn)
                    .await?;
                    sqlx::query(
                        "INSERT INTO structure_proposal
                           (id,project_id,seq,thread_id,operation_id,entry_id,payload_json,
                            status,created_at)
                         SELECT ?,?,COALESCE(MAX(seq),0)+1,?,?,?,?,'Pending',?
                           FROM structure_proposal WHERE project_id=?",
                    )
                    .bind(&proposal.id)
                    .bind(project.as_str())
                    .bind(thread.as_str())
                    .bind(turn.as_str())
                    .bind(entry.id.as_str())
                    .bind(card.to_string())
                    .bind(&ts)
                    .bind(project.as_str())
                    .execute(&mut *conn)
                    .await?;
                    let event = JournalEntry::new("StructureProposed", writer.actor())
                        .with_project(project.as_str())
                        .with_thread(thread.as_str())
                        .with_operation(turn.as_str())
                        .with_payload(serde_json::json!({
                            "project_id": project, "proposal_id": proposal.id,
                        }));
                    JournalEntry::append_event(conn, event, &ts).await?;
                    let kind = "StructureProposal";
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Thread",
                        key,
                        kind,
                        &proposal.id,
                        &ts,
                    )
                    .await?;
                    load(conn, &project, &proposal.id).await
                })
            })
            .await
    }

    pub(crate) async fn proposal(
        &self,
        project: &ProjectId,
        id: &str,
    ) -> Result<StructureProposal, StandardsError> {
        let mut tx = self.storage.reader().begin().await?;
        Projects::require_live_in(&mut tx, project).await?;
        load(&mut tx, project, id).await
    }

    pub(crate) async fn proposals(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<StructureProposal>, StandardsError> {
        let mut tx = self.storage.reader().begin().await?;
        Projects::require_live_in(&mut tx, project).await?;
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT payload_json,status,entry_id,made_version FROM structure_proposal
              WHERE project_id=? ORDER BY seq",
        )
        .bind(project.as_str())
        .fetch_all(&mut *tx)
        .await?;
        let mut proposals = Vec::with_capacity(rows.len());
        for row in rows {
            proposals.push(view(&mut tx, row).await?);
        }
        Ok(proposals)
    }

    pub(crate) async fn answer(
        &self,
        ctx: CommandContext,
        project: ProjectId,
        id: String,
        // The approval, with whether the project's structure is settled; none declines.
        approve: Option<bool>,
    ) -> Result<StructureProposal, StandardsError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let key = project.as_str();
                    if CommandContext::classify(conn, &ctx, "Project", key)
                        .await?
                        .is_some()
                    {
                        return load(conn, &project, &id).await;
                    }
                    Projects::require_live_in(conn, &project).await?;
                    let proposal = load(conn, &project, &id).await?;
                    if proposal.status != StructureProposalStatus::Pending {
                        return Err(StandardsError::Invalid(
                            "this proposal is no longer pending".into(),
                        ));
                    }
                    let ts = Storage::now();
                    let made = match approve {
                        Some(settled) => Some(save(conn, &project, &proposal, settled, &ts).await?),
                        None => None,
                    };
                    let status = if approve.is_some() {
                        StructureProposalStatus::Approved
                    } else {
                        StructureProposalStatus::Declined
                    };
                    sqlx::query(
                        "UPDATE structure_proposal SET status=?,made_version=?,answered_at=?
                          WHERE project_id=? AND id=?",
                    )
                    .bind(status.as_str())
                    .bind(made)
                    .bind(&ts)
                    .bind(project.as_str())
                    .bind(&id)
                    .execute(&mut *conn)
                    .await?;
                    let event =
                        JournalEntry::new("StructureProposalAnswered", Actor::user("local"))
                            .with_project(project.as_str())
                            .with_payload(serde_json::json!({
                                "project_id": project, "proposal_id": id, "status": status,
                            }));
                    JournalEntry::append_event(conn, event, &ts).await?;
                    let kind = "StructureProposal";
                    CommandContext::record_command(conn, &ctx, "Project", key, kind, &id, &ts)
                        .await?;
                    load(conn, &project, &id).await
                })
            })
            .await
    }
}

async fn save(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    proposal: &StructureProposal,
    settled: bool,
    ts: &str,
) -> Result<i64, StandardsError> {
    let StructureProposal {
        name,
        about,
        note,
        content,
        ..
    } = proposal;
    let version = match target(conn, base(proposal).as_ref(), name).await? {
        Target::Next { structure } => {
            sqlx::query("UPDATE structure SET about=?,archived_at=NULL WHERE id=?")
                .bind(about)
                .bind(&structure)
                .execute(&mut *conn)
                .await?;
            library::insert_version(conn, &structure, note, content, None, ts).await?
        }
        Target::New { made_from } => {
            library::insert_structure(conn, name, about, note, content, made_from, ts).await?
        }
    };
    if proposal.use_here {
        if settled {
            library::stays_in(conn, project, version).await?;
        }
        let enforce = Standards::enforce_in(conn, project).await?;
        library::set_project(conn, project, version, enforce, ts).await?;
    }
    Ok(version)
}
