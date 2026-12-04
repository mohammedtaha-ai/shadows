//! Atomic decline, event publication, and command recording.
use super::DesignStore;
use crate::{DeclineOutcome, DeclineTarget, DesignError, ProjectId};
use core_db::{Actor, CommandContext, JournalEntry, Storage};

impl DesignStore {
    pub(crate) async fn decline(
        &self,
        ctx: CommandContext,
        project: ProjectId,
        target: DeclineTarget,
    ) -> Result<DeclineOutcome, DesignError> {
        self.storage.write_txn_as::<_, _, DesignError>(move |conn| {
            Box::pin(async move {
                let outcome = target.outcome();
                if CommandContext::classify(conn, &ctx, "Project", project.as_str())
                    .await?.is_some()
                {
                    return Ok(outcome);
                }
                core_projects::Projects::require_live_in(conn, &project).await?;
                let ts = Storage::now();
                let (sql, payload, outcome_ref) = match &target {
                    DeclineTarget::Vision(_) => (
                        "UPDATE design_vision_proposal SET status='Declined',declined_at=?
                         WHERE project_id=? AND id=? AND status='Pending'",
                        serde_json::json!({"project_id": project, "proposal_id": outcome.id}),
                        outcome.id.clone(),
                    ),
                    DeclineTarget::Map(_) => (
                        "UPDATE design_map_proposal SET status='Declined',declined_at=?
                         WHERE project_id=? AND id=? AND status='Pending'",
                        serde_json::json!({"project_id": project, "proposal_id": outcome.id}),
                        outcome.id.clone(),
                    ),
                    DeclineTarget::Roadmap(_) => (
                        "UPDATE design_roadmap_proposal SET status='Declined',declined_at=?
                         WHERE project_id=? AND id=? AND status='Pending'",
                        serde_json::json!({"project_id": project, "proposal_id": outcome.id}),
                        outcome.id.clone(),
                    ),
                    DeclineTarget::Decision { version, .. } => (
                        "UPDATE design_decisions AS d SET state='declined',declined_at=?
                         WHERE project_id=? AND decision_id=? AND version=? AND state='proposed'
                           AND version=(SELECT MAX(version) FROM design_decisions
                             WHERE project_id=d.project_id AND decision_id=d.decision_id)",
                        serde_json::json!({
                            "project_id": project, "decision_id": outcome.id, "version": version,
                        }),
                        format!("{}@{version}", outcome.id),
                    ),
                };
                let mut update = sqlx::query(sql).bind(&ts).bind(project.as_str()).bind(&outcome.id);
                if let Some(version) = outcome.version {
                    update = update.bind(version);
                }
                if update.execute(&mut *conn).await?.rows_affected() != 1 {
                    return Err(match outcome.version {
                        Some(version) => DesignError::DecisionStale(format!(
                            "{} v{version} is not its latest proposed revision", outcome.id
                        )),
                        None => DesignError::InvalidCommand("this proposal is no longer pending".into()),
                    });
                }
                let event = JournalEntry::new(target.event_kind(), Actor::user("local"))
                    .with_project(project.as_str())
                    .with_payload(payload);
                JournalEntry::append_event(conn, event, &ts).await?;
                CommandContext::record_command(
                    conn, &ctx, "Project", project.as_str(), "Decline", &outcome_ref, &ts,
                ).await?;
                Ok(outcome)
            })
        }).await
    }
}
