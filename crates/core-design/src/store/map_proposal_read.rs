//! Snapshot reads and dependency-based staleness of map cards.

use super::DesignStore;
use crate::{DesignError, ProjectId, StorageError};
use crate::{MapAction, MapProposal, ProposalStatus};
use sqlx::{FromRow, SqliteConnection};
use std::collections::BTreeMap;

#[derive(FromRow)]
pub(super) struct Row {
    pub payload_json: String,
    pub status: String,
    pub expected_part_revision: Option<i64>,
    pub expected_items_json: String,
    pub standards_structure: String,
    pub standards_version: i64,
    pub standards_additions_version_id: Option<String>,
    pub approved_principal: Option<String>,
    pub approved_agent: Option<String>,
    pub approved_request_entry: Option<String>,
    pub connection_id: Option<String>,
    pub entry_id: Option<String>,
    pub withdrawn_at: Option<String>,
}
impl MapProposalReadRows {
    pub(super) async fn load(
        conn: &mut SqliteConnection,
        p: &ProjectId,
        id: &str,
    ) -> Result<MapProposal, StorageError> {
        let row: Row = sqlx::query_as(
            "SELECT payload_json,status,
        expected_part_revision,expected_items_json,standards_structure,standards_version,
        standards_additions_version_id,approved_principal,approved_agent,approved_request_entry,connection_id,entry_id,withdrawn_at
        FROM design_map_proposal WHERE project_id=? AND id=?",
        )
        .bind(p.as_str())
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(StorageError::NotFound("map proposal"))?;
        view(conn, p, row).await
    }
}

async fn view(
    conn: &mut SqliteConnection,
    p: &ProjectId,
    row: Row,
) -> Result<MapProposal, StorageError> {
    let vision = super::proposal_read::ProposalReadRows::live_vision(conn, p).await?;
    let mut proposal: MapProposal = serde_json::from_str(&row.payload_json)?;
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
    let standards = core_standards::Standards::effective_in(conn, p).await?;
    let m: i64 = sqlx::query_scalar("SELECT map_revision FROM design_workspace WHERE project_id=?")
        .bind(p.as_str())
        .fetch_one(&mut *conn)
        .await?;
    let expected: BTreeMap<String, i64> = serde_json::from_str(&row.expected_items_json)?;
    let mut outdated = standards.structure.id != row.standards_structure
        || standards.base.version != row.standards_version
        || standards.additions.as_ref().map(|a| &a.id)
            != row.standards_additions_version_id.as_ref();
    // A card is outdated by a change to a vision item it serves, never by one to another item:
    // approving an unrelated vision card leaves a pending map approvable. A goal added since is
    // not staleness; approval refuses it as unserved, which names what to add.
    outdated |= expected
        .iter()
        .any(|(id, rev)| vision.item(id).is_none_or(|i| i.revision != *rev));
    if proposal.action == MapAction::First {
        outdated |= m != 0;
        if proposal.status == ProposalStatus::Pending {
            proposal.unserved = first_map_unserved(conn, p, &proposal, &vision).await?;
        }
    } else {
        if let Some(id) = &proposal.part_id {
            let rev: Option<i64> =
                sqlx::query_scalar("SELECT revision FROM design_part WHERE project_id=? AND id=?")
                    .bind(p.as_str())
                    .bind(id.as_str())
                    .fetch_optional(&mut *conn)
                    .await?;
            outdated |= rev != row.expected_part_revision;
        }
    }
    proposal.outdated = proposal.status == ProposalStatus::Pending && outdated;
    Ok(proposal)
}

/// The goals a pending first map leaves unserved in the live vision, as its propose step counts
/// them, so the card names a goal added after it.
async fn first_map_unserved(
    conn: &mut SqliteConnection,
    p: &ProjectId,
    proposal: &MapProposal,
    vision: &crate::VisionContent,
) -> Result<Vec<String>, StorageError> {
    let args = crate::MapPropose {
        command_id: None,
        action: proposal.action,
        parts: proposal.parts.clone(),
        part_id: proposal.part_id.clone(),
        waivers: proposal.waivers.clone(),
        replaces: None,
    };
    let rows = super::map_versions::MapVersionsRows::rows(conn, p).await?;
    let proposed = super::map_proposal_shape::MapProposalShapeRows::result(&args, &rows)?;
    let contents = super::map_versions::MapVersionsRows::contents(&proposed)?;
    Ok(crate::map_rules::MapRules::unserved_items(
        &super::map_versions::MapVersionsRows::views(&proposed, &contents),
        vision,
    ))
}
impl DesignStore {
    pub async fn list_map_proposals(&self, p: &ProjectId) -> Result<Vec<MapProposal>, DesignError> {
        let mut tx = self.storage.reader().begin().await?;
        Self::list_map_proposals_in(&mut tx, p).await
    }

    pub(crate) async fn list_map_proposals_in(
        conn: &mut SqliteConnection,
        p: &ProjectId,
    ) -> Result<Vec<MapProposal>, DesignError> {
        super::proposal_read::ProposalReadRows::live_vision(conn, p).await?;
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT payload_json,status,
            expected_part_revision,expected_items_json,standards_structure,standards_version,
            standards_additions_version_id,approved_principal,approved_agent,approved_request_entry,
            connection_id,entry_id,withdrawn_at
            FROM design_map_proposal WHERE project_id=? ORDER BY seq,id",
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

pub(crate) struct MapProposalReadRows;
