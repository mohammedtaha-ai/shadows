//! Atomic withdrawal of an agent's own pending card, its event and its command.
use super::DesignStore;
use super::proposal_origin::ProposalOrigin;
use crate::{DeclineOutcome, DeclineTarget, DesignError, OperationId, ProjectId};
use core_db::{CommandContext, Storage, StorageError};
use core_grants::{GrantId, Writer};

impl DesignStore {
    pub(crate) async fn withdraw(
        &self,
        ctx: &CommandContext,
        writer: &Writer,
        project: &ProjectId,
        turn: Option<&OperationId>,
        target: DeclineTarget,
    ) -> Result<DeclineOutcome, DesignError> {
        let (ctx, writer, project, turn) =
            (ctx.clone(), writer.clone(), project.clone(), turn.cloned());
        self.storage
            .write_txn_as::<_, _, DesignError>(move |conn| {
                Box::pin(async move {
                    let outcome = target.outcome();
                    let origin =
                        ProposalOrigin::new(conn, &writer, &project, turn.as_ref()).await?;
                    let (scope, key) = origin.scope();
                    if CommandContext::classify(conn, &ctx, scope, key)
                        .await?
                        .is_some()
                    {
                        return Ok(outcome);
                    }
                    origin.require_running(conn).await?;
                    let read = match &target {
                        DeclineTarget::Vision(_) => sqlx::query_as(
                            "SELECT thread_id,grant_id FROM design_vision_proposal
                              WHERE project_id=? AND id=?",
                        ),
                        DeclineTarget::Map(_) => sqlx::query_as(
                            "SELECT thread_id,grant_id FROM design_map_proposal
                              WHERE project_id=? AND id=?",
                        ),
                        DeclineTarget::Roadmap(_) => sqlx::query_as(
                            "SELECT thread_id,grant_id FROM design_roadmap_proposal
                              WHERE project_id=? AND id=?",
                        ),
                        DeclineTarget::Decision { .. } => sqlx::query_as(
                            "SELECT thread_id,grant_id FROM design_decisions
                              WHERE project_id=? AND decision_id=? AND version=?",
                        ),
                    };
                    let mut read = read.bind(project.as_str()).bind(&outcome.id);
                    if let Some(version) = outcome.version {
                        read = read.bind(version);
                    }
                    let (thread, grant): (Option<String>, Option<String>) = read
                        .fetch_optional(&mut *conn)
                        .await?
                        .ok_or(StorageError::NotFound("proposal"))?;
                    origin.check_withdrawer(
                        thread.map(crate::ThreadId::from_recorded).as_ref(),
                        grant.map(GrantId::from_recorded).as_ref(),
                    )?;
                    let ts = Storage::now();
                    let update = match &target {
                        DeclineTarget::Vision(_) => sqlx::query(
                            "UPDATE design_vision_proposal SET status='Superseded',withdrawn_at=?
                             WHERE project_id=? AND id=? AND status='Pending'",
                        ),
                        DeclineTarget::Map(_) => sqlx::query(
                            "UPDATE design_map_proposal SET status='Superseded',withdrawn_at=?
                             WHERE project_id=? AND id=? AND status='Pending'",
                        ),
                        DeclineTarget::Roadmap(_) => sqlx::query(
                            "UPDATE design_roadmap_proposal SET status='Superseded',withdrawn_at=?
                             WHERE project_id=? AND id=? AND status='Pending'",
                        ),
                        DeclineTarget::Decision { .. } => sqlx::query(
                            "UPDATE design_decisions AS d SET state='superseded',withdrawn_at=?
                             WHERE project_id=? AND decision_id=? AND version=? AND state='proposed'
                               AND version=(SELECT MAX(version) FROM design_decisions
                                 WHERE project_id=d.project_id AND decision_id=d.decision_id)",
                        ),
                    };
                    let mut update = update.bind(&ts).bind(project.as_str()).bind(&outcome.id);
                    if let Some(version) = outcome.version {
                        update = update.bind(version);
                    }
                    if update.execute(&mut *conn).await?.rows_affected() != 1 {
                        return Err(match outcome.version {
                            Some(version) => DesignError::DecisionStale(format!(
                                "{} v{version} is not its latest proposed revision",
                                outcome.id
                            )),
                            None => DesignError::InvalidCommand(
                                "this proposal is no longer pending".into(),
                            ),
                        });
                    }
                    let event =
                        origin
                            .journal("ProposalWithdrawn")
                            .with_payload(serde_json::json!({
                                "project_id": project,
                                "kind": outcome.kind,
                                "id": outcome.id,
                                "version": outcome.version,
                            }));
                    core_db::JournalEntry::append_event(conn, event, &ts).await?;
                    let outcome_ref = match outcome.version {
                        Some(version) => format!("{}@{version}", outcome.id),
                        None => outcome.id.clone(),
                    };
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        scope,
                        key,
                        "Withdraw",
                        &outcome_ref,
                        &ts,
                    )
                    .await?;
                    Ok(outcome)
                })
            })
            .await
    }
}
