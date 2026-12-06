//! Atomic approval of a roadmap proposal by the person or at their request.
use super::DesignStore;
use super::{outcome_edit, roadmap_proposal_read as read};
use crate::{
    DesignChange, OutcomeId, ProposalStatus, ProposedOutcome, RoadmapAction, RoadmapProposal,
    WorkspaceOp,
};
use crate::{ProjectId, StorageError};
use core_db::{CommandContext, JournalEntry, Storage};
use sqlx::SqliteConnection;
use std::collections::{BTreeMap, BTreeSet};

impl DesignStore {
    /// Approves inside the caller's transaction. `planned` names the outcomes
    /// a plan is linked to; plans owns those links and supplies them.
    pub(crate) async fn approve_roadmap_in(
        conn: &mut SqliteConnection,
        ctx: &CommandContext,
        p: &ProjectId,
        id: &str,
        approver: &core_grants::Approver,
        planned: &BTreeSet<String>,
    ) -> Result<DesignChange, crate::DesignError> {
        let (mut ctx, ts) = (ctx.clone(), Storage::now());
        if let core_grants::Approver::Planner(core_grants::PlannerApprover {
            writer: writer @ core_grants::Writer::Planner { thread, .. },
            turn,
            ..
        }) = &approver
        {
            core_grants::Grants::check_writer(conn, writer, p).await?;
            core_operations::Operations::require_running_in(conn, thread, turn).await?;
        }
        let request = core_grants::Grants::authorise_in(conn, approver, p).await?;
        ctx.agent = Some(approver.agent());
        if let Some(result) = CommandContext::classify(conn, &ctx, "Project", p.as_str()).await? {
            let json: String = sqlx::query_scalar(
                "SELECT result_json FROM design_command_result WHERE id=? AND project_id=?",
            )
            .bind(result)
            .bind(p.as_str())
            .fetch_one(&mut *conn)
            .await?;
            return Ok(serde_json::from_str(&json)?);
        }
        super::roadmap_shape::RoadmapShapeRows::require_map(conn, p).await?;
        let proposal = read::RoadmapProposalReadRows::load(conn, p, id).await?;
        super::proposal_origin::ProposalOrigin::check_approver(
            proposal.grant_id.as_ref(),
            approver,
        )?;
        if proposal.status == ProposalStatus::Declined {
            return Err(crate::DesignError::InvalidCommand(
                "this proposal was declined".into(),
            ));
        }
        if proposal.status != ProposalStatus::Pending {
            return Err(StorageError::Constraint(
                "proposal is approved or superseded; ask the Planner to propose again".into(),
            )
            .into());
        }
        if proposal.outdated {
            return Err(crate::DesignError::StageBlocked(
                "proposal outdated; propose again".into(),
            ));
        }
        let mut changed = BTreeSet::new();
        let findings = super::roadmap_shape::RoadmapShapeRows::approvable_in(
            conn,
            p,
            proposal.action,
            proposal.outcome_id.as_ref(),
            &proposal.outcomes,
            planned,
        )
        .await?;
        if let Some(finding) = findings.into_iter().next() {
            return Err(match finding.code {
                "outcome_has_children" | "outcome_has_plans" => {
                    crate::DesignError::StageBlocked("outcome has children or plans".into())
                }
                _ => StorageError::Constraint(finding.message).into(),
            });
        }
        write(conn, p, &proposal, &mut changed).await?;
        sqlx::query(
            "UPDATE design_workspace SET revision=revision+1,
             roadmap_revision=roadmap_revision+1 WHERE project_id=?",
        )
        .bind(p.as_str())
        .execute(&mut *conn)
        .await?;
        let revision: i64 =
            sqlx::query_scalar("SELECT revision FROM design_workspace WHERE project_id=?")
                .bind(p.as_str())
                .fetch_one(&mut *conn)
                .await?;
        let change = DesignChange { revision };
        sqlx::query(
            "UPDATE design_roadmap_proposal SET status='Approved',
             approved_principal='user:local',approved_agent=?,approved_request_entry=?
             WHERE project_id=? AND id=?",
        )
        .bind(approver.agent())
        .bind(request.as_ref().map(|r| r.as_str()))
        .bind(p.as_str())
        .bind(id)
        .execute(&mut *conn)
        .await?;
        let result = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO design_command_result VALUES (?,?,?)")
            .bind(&result)
            .bind(p.as_str())
            .bind(serde_json::to_string(&change)?)
            .execute(&mut *conn)
            .await?;
        let approved = core_db::JournalEntry::new("RoadmapApproved", approver.actor())
            .with_project(p.as_str())
            .with_payload(serde_json::json!({"project_id":p,"proposal_id":id}));
        JournalEntry::append_event(conn, approved.clone(), &ts).await?;
        let event = core_db::JournalEntry::new("ProjectDesignChanged", approver.actor())
            .with_project(p.as_str())
            .with_payload(serde_json::json!({"project_id":p,"revision":revision,
            "changed_parts":[],"changed_outcomes":changed,"vision_changed":false}));
        JournalEntry::append_event(conn, event.clone(), &ts).await?;
        CommandContext::record_command(
            conn,
            &ctx,
            "Project",
            p.as_str(),
            "DesignChange",
            &result,
            &ts,
        )
        .await?;
        Ok(change)
    }
}

/// Applies the proposal to outcomes and their part references.
async fn write(
    conn: &mut SqliteConnection,
    p: &ProjectId,
    proposal: &RoadmapProposal,
    changed: &mut BTreeSet<String>,
) -> Result<(), crate::DesignError> {
    match proposal.action {
        RoadmapAction::First | RoadmapAction::Add => {
            create(conn, p, proposal, changed).await.map_err(Into::into)
        }
        RoadmapAction::Change => change(conn, p, proposal, changed).await.map_err(Into::into),
        RoadmapAction::Remove => remove(conn, p, proposal, changed).await,
    }
}

async fn create(
    conn: &mut SqliteConnection,
    p: &ProjectId,
    proposal: &RoadmapProposal,
    changed: &mut BTreeSet<String>,
) -> Result<(), StorageError> {
    let first = proposal.action == RoadmapAction::First;
    let ids: BTreeMap<_, _> = proposal
        .outcomes
        .iter()
        .map(|o| (o.key.clone(), OutcomeId::generate()))
        .collect();
    let mut pending: Vec<&ProposedOutcome> = proposal.outcomes.iter().collect();
    let mut done = BTreeSet::new();
    while !pending.is_empty() {
        let next = pending
            .iter()
            .position(|o| !first || o.parent_key.as_ref().is_none_or(|k| done.contains(k)))
            .ok_or_else(|| StorageError::Constraint("outcome containment cycle".into()))?;
        let outcome = pending.remove(next);
        let parent = if first {
            outcome
                .parent_key
                .as_ref()
                .and_then(|k| ids.get(k))
                .cloned()
        } else {
            outcome.parent.clone()
        };
        let id = ids[&outcome.key].clone();
        let create = WorkspaceOp::OutcomeCreate {
            id: id.clone(),
            parent,
            before: None,
            content: outcome.content.clone(),
        };
        outcome_edit::OutcomeEditRows::apply(conn, p, create, changed, &Default::default()).await?;
        for part in &outcome.parts {
            let link = WorkspaceOp::OutcomePartPut {
                outcome: id.clone(),
                part: part.clone(),
            };
            outcome_edit::OutcomeEditRows::apply(conn, p, link, changed, &Default::default())
                .await?;
        }
        done.insert(outcome.key.clone());
    }
    Ok(())
}

async fn change(
    conn: &mut SqliteConnection,
    p: &ProjectId,
    proposal: &RoadmapProposal,
    changed: &mut BTreeSet<String>,
) -> Result<(), StorageError> {
    let (Some(id), [outcome]) = (&proposal.outcome_id, proposal.outcomes.as_slice()) else {
        return Err(StorageError::Constraint(
            "a change names one outcome".into(),
        ));
    };
    let put = WorkspaceOp::OutcomePut {
        id: id.clone(),
        content: outcome.content.clone(),
    };
    outcome_edit::OutcomeEditRows::apply(conn, p, put, changed, &Default::default()).await?;
    if outcome.parent != proposal.old_parent {
        let move_to = WorkspaceOp::OutcomeMove {
            id: id.clone(),
            parent: outcome.parent.clone(),
            before: None,
        };
        outcome_edit::OutcomeEditRows::apply(conn, p, move_to, changed, &Default::default())
            .await?;
    }
    let old: Vec<String> = sqlx::query_scalar(
        "SELECT part_id FROM design_outcome_part WHERE project_id=? AND outcome_id=?
         ORDER BY part_id",
    )
    .bind(p.as_str())
    .bind(id.as_str())
    .fetch_all(&mut *conn)
    .await?;
    for part in old.iter().filter(|old| {
        !outcome
            .parts
            .iter()
            .any(|part| part.as_str() == old.as_str())
    }) {
        let drop = WorkspaceOp::OutcomePartRemove {
            outcome: id.clone(),
            part: crate::PartId::from_stored(part.clone()),
        };
        outcome_edit::OutcomeEditRows::apply(conn, p, drop, changed, &Default::default()).await?;
    }
    for part in &outcome.parts {
        let link = WorkspaceOp::OutcomePartPut {
            outcome: id.clone(),
            part: part.clone(),
        };
        outcome_edit::OutcomeEditRows::apply(conn, p, link, changed, &Default::default()).await?;
    }
    sqlx::query("UPDATE design_outcome SET revision=revision+1 WHERE project_id=? AND id=?")
        .bind(p.as_str())
        .bind(id.as_str())
        .execute(&mut *conn)
        .await?;
    Ok(())
}

async fn remove(
    conn: &mut SqliteConnection,
    p: &ProjectId,
    proposal: &RoadmapProposal,
    changed: &mut BTreeSet<String>,
) -> Result<(), crate::DesignError> {
    let id = proposal
        .outcome_id
        .as_ref()
        .ok_or_else(|| StorageError::Constraint("a remove names one outcome".into()))?;
    sqlx::query("DELETE FROM design_outcome_part WHERE project_id=? AND outcome_id=?")
        .bind(p.as_str())
        .bind(id.as_str())
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM design_outcome WHERE project_id=? AND id=?")
        .bind(p.as_str())
        .bind(id.as_str())
        .execute(&mut *conn)
        .await?;
    changed.insert(id.to_string());
    Ok(())
}
