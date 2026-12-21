//! Snapshot reads and dependency-based staleness of roadmap cards.

use super::DesignStore;
use crate::{DesignError, ProjectId, StorageError};
use crate::{ProposalStatus, RoadmapAction, RoadmapProposal};
use sqlx::{FromRow, SqliteConnection};
use std::collections::BTreeMap;

#[derive(FromRow)]
struct Row {
    payload_json: String,
    status: String,
    expected_outcome_json: Option<String>,
    expected_parts_json: String,
    approved_principal: Option<String>,
    approved_agent: Option<String>,
    approved_request_entry: Option<String>,
    connection_id: Option<String>,
    entry_id: Option<String>,
    withdrawn_at: Option<String>,
}

impl RoadmapProposalReadRows {
    pub(super) async fn load(
        conn: &mut SqliteConnection,
        p: &ProjectId,
        id: &str,
    ) -> Result<RoadmapProposal, StorageError> {
        let row: Row = sqlx::query_as(
            "SELECT payload_json,status,expected_outcome_json,expected_parts_json,
         approved_principal,approved_agent,approved_request_entry,connection_id,entry_id,
         withdrawn_at
         FROM design_roadmap_proposal WHERE project_id=? AND id=?",
        )
        .bind(p.as_str())
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(StorageError::NotFound("roadmap proposal"))?;
        view(conn, p, row).await
    }
}

async fn view(
    conn: &mut SqliteConnection,
    p: &ProjectId,
    row: Row,
) -> Result<RoadmapProposal, StorageError> {
    let mut proposal: RoadmapProposal = serde_json::from_str(&row.payload_json)?;
    proposal.approved_by = core_grants::Grants::read_in(
        conn,
        row.approved_principal,
        row.approved_agent,
        row.approved_request_entry,
    )
    .await?;
    proposal.connection_id = row.connection_id;
    proposal.withdrawn_at = row.withdrawn_at;
    proposal.entry_ordinal =
        super::DesignStore::card_ordinal_in(conn, row.entry_id.as_deref()).await?;
    proposal.status = serde_json::from_value(serde_json::json!(row.status))?;
    let revision: i64 =
        sqlx::query_scalar("SELECT roadmap_revision FROM design_workspace WHERE project_id=?")
            .bind(p.as_str())
            .fetch_one(&mut *conn)
            .await?;
    let expected: BTreeMap<String, String> = serde_json::from_str(&row.expected_parts_json)?;
    let mut outdated = proposal.action == RoadmapAction::First && revision > 0;
    for (part, expected) in &expected {
        let current = super::roadmap_shape::RoadmapShapeRows::part_snapshot(conn, p, part).await?;
        outdated |= current.as_ref() != Some(expected);
    }
    if let Some(id) = &proposal.outcome_id {
        let current = match super::outcomes::OutcomesRows::load(conn, p, id).await {
            Ok(outcome) => Some(super::roadmap_shape::RoadmapShapeRows::outcome_snapshot(
                &outcome,
            )?),
            Err(StorageError::NotFound(_)) => None,
            Err(other) => return Err(other),
        };
        outdated |= current.is_none() || current != row.expected_outcome_json;
    }
    proposal.outdated = proposal.status == ProposalStatus::Pending && outdated;
    Ok(proposal)
}

impl DesignStore {
    pub async fn list_roadmap_proposals(
        &self,
        p: &ProjectId,
    ) -> Result<Vec<RoadmapProposal>, DesignError> {
        let mut tx = self.storage.reader().begin().await?;
        Self::list_roadmap_proposals_in(&mut tx, p).await
    }

    pub(super) async fn list_roadmap_proposals_in(
        conn: &mut SqliteConnection,
        p: &ProjectId,
    ) -> Result<Vec<RoadmapProposal>, DesignError> {
        super::proposal_read::ProposalReadRows::live_vision(conn, p).await?;
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT payload_json,status,expected_outcome_json,expected_parts_json,
             approved_principal,approved_agent,approved_request_entry,connection_id,entry_id,
         withdrawn_at
             FROM design_roadmap_proposal WHERE project_id=? ORDER BY seq,id",
        )
        .bind(p.as_str())
        .fetch_all(&mut *conn)
        .await?;
        let mut result = Vec::new();
        for row in rows {
            result.push(view(conn, p, row).await?);
        }
        Ok(result)
    }
}

pub(crate) struct RoadmapProposalReadRows;
