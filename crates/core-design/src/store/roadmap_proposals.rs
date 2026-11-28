//! Persist roadmap proposals, a Planner's or an external agent's, without approving outcomes.
use super::DesignStore;
use super::proposal_origin::ProposalOrigin;
use super::roadmap_shape as shape;
use crate::{OperationId, ProjectId, StorageError};
use crate::{ProposalStatus, RoadmapAction, RoadmapProposal, RoadmapPropose};
use core_db::{CommandContext, JournalEntry, Storage};
use core_grants::Writer;
use core_threads::ThreadEntryKind;

impl DesignStore {
    pub async fn propose_roadmap_in(
        &self,
        ctx: &CommandContext,
        writer: &Writer,
        p: &ProjectId,
        turn: Option<&OperationId>,
        mut args: RoadmapPropose,
    ) -> Result<RoadmapProposal, crate::DesignError> {
        let (ctx, writer, p, turn, ts) = (
            ctx.clone(),
            writer.clone(),
            p.clone(),
            turn.cloned(),
            Storage::now(),
        );
        self.storage
            .write_txn_as::<_, _, crate::DesignError>(move |conn| {
                Box::pin(async move {
                    let origin = ProposalOrigin::new(conn, &writer, &p, turn.as_ref()).await?;
                    let (scope, key) = origin.scope();
                    if let Some(id) = CommandContext::classify(conn, &ctx, scope, key).await? {
                        let entry = if origin.thread.is_some() {
                            Some(
                                sqlx::query_scalar(
                                    "SELECT entry_id FROM design_roadmap_proposal WHERE id=?",
                                )
                                .bind(&id)
                                .fetch_one(&mut *conn)
                                .await?,
                            )
                        } else {
                            None
                        };
                        return origin.replay(conn, &id, entry).await;
                    }
                    origin.require_running(conn).await?;
                    shape::RoadmapShapeRows::require_map(conn, &p).await?;
                    let revision: i64 = sqlx::query_scalar(
                        "SELECT roadmap_revision FROM design_workspace WHERE project_id=?",
                    )
                    .bind(p.as_str())
                    .fetch_one(&mut *conn)
                    .await?;
                    if args.action == RoadmapAction::First && revision != 0 {
                        return Err(StorageError::Constraint(
                            "a roadmap is approved; propose a change".into(),
                        )
                        .into());
                    }
                    if args.action != RoadmapAction::First && revision == 0 {
                        return Err(crate::DesignError::StageBlocked(
                            "no roadmap yet: propose the first roadmap".into(),
                        ));
                    }
                    shape::RoadmapShapeRows::validate(&mut args)
                        .map_err(crate::DesignError::MapRefused)?;
                    let expected_parts =
                        shape::RoadmapShapeRows::part_snapshots(conn, &p, &args).await?;
                    let existing = shape::RoadmapShapeRows::existing(conn, &p, &args).await?;
                    supersede(conn, &p, &args).await?;
                    let (old, old_parent, expected_outcome) = match existing {
                        Some(outcome) => {
                            let snapshot = shape::RoadmapShapeRows::outcome_snapshot(&outcome)?;
                            (Some(outcome.content), outcome.parent, Some(snapshot))
                        }
                        None => (None, None, None),
                    };
                    let proposal = RoadmapProposal {
                        approved_by: None,
                        id: uuid::Uuid::new_v4().to_string(),
                        thread_id: origin.thread.clone(),
                        grant_id: origin.grant.clone(),
                        connection_id: origin.connection_id(conn).await?,
                        action: args.action,
                        outcomes: args.outcomes,
                        outcome_id: args.outcome_id,
                        old,
                        old_parent,
                        status: ProposalStatus::Pending,
                        outdated: false,
                        created_at: ts.clone(),
                    };
                    let card = serde_json::to_value(&proposal)?;
                    let entry = origin
                        .append_card(
                            conn,
                            ThreadEntryKind::RoadmapProposal,
                            "Roadmap proposal",
                            &card,
                            &ts,
                        )
                        .await?;
                    sqlx::query(
                        "INSERT INTO design_roadmap_proposal
                     (id,project_id,thread_id,operation_id,entry_id,grant_id,action,outcome_id,
                      payload_json,roadmap_revision,expected_outcome_json,
                      expected_parts_json,status,created_at,seq)
                     VALUES (?,?,?,?,?,?,?,?,?,?,?,?,'Pending',?,
                      (SELECT COALESCE(MAX(seq),0)+1 FROM design_roadmap_proposal
                       WHERE project_id=?))",
                    )
                    .bind(&proposal.id)
                    .bind(p.as_str())
                    .bind(origin.thread.as_ref().map(crate::ThreadId::as_str))
                    .bind(turn.as_ref().map(OperationId::as_str))
                    .bind(entry.as_ref().map(core_threads::ThreadEntryId::as_str))
                    .bind(origin.grant.as_ref().map(core_grants::GrantId::as_str))
                    .bind(card["action"].as_str())
                    .bind(proposal.outcome_id.as_ref().map(|id| id.as_str()))
                    .bind(serde_json::to_string(&proposal)?)
                    .bind(revision)
                    .bind(expected_outcome)
                    .bind(serde_json::to_string(&expected_parts)?)
                    .bind(&ts)
                    .bind(p.as_str())
                    .execute(&mut *conn)
                    .await?;
                    let event = origin.event("RoadmapProposed", &proposal.id);
                    JournalEntry::append_event(conn, event, &ts).await?;
                    origin
                        .record(conn, &ctx, "RoadmapProposal", &proposal.id, &proposal, &ts)
                        .await?;
                    Ok(proposal)
                })
            })
            .await
    }
}

/// The pending proposals the new one replaces: the one it names, a pending first for a
/// first, and a pending change or remove of the same outcome.
async fn supersede(
    conn: &mut sqlx::SqliteConnection,
    p: &ProjectId,
    args: &RoadmapPropose,
) -> Result<(), StorageError> {
    if let Some(id) = &args.replaces {
        let status: Option<String> = sqlx::query_scalar(
            "SELECT status FROM design_roadmap_proposal WHERE project_id=? AND id=?",
        )
        .bind(p.as_str())
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
        if status.ok_or(StorageError::NotFound("roadmap proposal"))? != "Pending" {
            return Err(StorageError::Constraint(
                "only a pending proposal can be replaced".into(),
            ));
        }
        sqlx::query(
            "UPDATE design_roadmap_proposal SET status='Superseded' WHERE project_id=? AND id=?",
        )
        .bind(p.as_str())
        .bind(id)
        .execute(&mut *conn)
        .await?;
    }
    let edits = matches!(args.action, RoadmapAction::Change | RoadmapAction::Remove);
    sqlx::query(
        "UPDATE design_roadmap_proposal SET status='Superseded'
         WHERE project_id=? AND status='Pending'
         AND ((action='first' AND ?) OR (action IN ('change','remove') AND ? AND outcome_id=?))",
    )
    .bind(p.as_str())
    .bind(args.action == RoadmapAction::First)
    .bind(edits)
    .bind(args.outcome_id.as_ref().map(|id| id.as_str()))
    .execute(&mut *conn)
    .await?;
    Ok(())
}
