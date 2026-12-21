//! Snapshot reads of vision proposal state.

use super::DesignStore;
use crate::{DesignError, ProjectId, StorageError, VisionContent};
use crate::{ProposalStatus, VisionAction, VisionProposal};
use sqlx::{FromRow, SqliteConnection};

#[derive(FromRow)]
struct Row {
    id: String,
    thread_id: Option<String>,
    grant_id: Option<String>,
    action: String,
    field: String,
    item_id: Option<String>,
    text: Option<String>,
    old_text: Option<String>,
    expected_item_revision: Option<i64>,
    status: String,
    created_at: String,
    approved_principal: Option<String>,
    approved_agent: Option<String>,
    approved_request_entry: Option<String>,
    connection_id: Option<String>,
    entry_id: Option<String>,
    withdrawn_at: Option<String>,
}
impl Row {
    async fn view(
        self,
        conn: &mut SqliteConnection,
        content: &VisionContent,
    ) -> Result<VisionProposal, StorageError> {
        let mut p = VisionProposal {
            approved_by: core_grants::Grants::read_in(
                conn,
                self.approved_principal,
                self.approved_agent,
                self.approved_request_entry,
            )
            .await?,
            id: self.id,
            thread_id: self.thread_id.map(crate::ThreadId::from_recorded),
            grant_id: self.grant_id.map(core_grants::GrantId::from_recorded),
            connection_id: self.connection_id,
            entry_ordinal: super::DesignStore::card_ordinal_in(conn, self.entry_id.as_deref())
                .await?,
            withdrawn_at: self.withdrawn_at,
            action: serde_json::from_value(serde_json::json!(self.action))?,
            field: serde_json::from_value(serde_json::json!(self.field))?,
            item_id: self.item_id,
            text: self.text,
            old_text: self.old_text,
            expected_item_revision: self.expected_item_revision,
            status: serde_json::from_value(serde_json::json!(self.status))?,
            outdated: false,
            created_at: self.created_at,
        };
        p.outdated = p.status == ProposalStatus::Pending
            && p.action != VisionAction::Add
            && content
                .item(p.item_id.as_deref().unwrap_or_default())
                .is_none_or(|i| Some(i.revision) != p.expected_item_revision);
        Ok(p)
    }
}

impl ProposalReadRows {
    pub(super) async fn live_vision(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<VisionContent, StorageError> {
        core_projects::Projects::require_live_in(conn, project).await?;
        let json: Option<Option<String>> =
            sqlx::query_scalar("SELECT vision_content FROM design_workspace WHERE project_id=?")
                .bind(project.as_str())
                .fetch_optional(conn)
                .await?;
        json.flatten()
            .map(|s| serde_json::from_str(&s))
            .transpose()
            .map(|v| v.unwrap_or_default())
            .map_err(Into::into)
    }
}

impl ProposalReadRows {
    pub(super) async fn load(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        id: &str,
        content: &VisionContent,
    ) -> Result<VisionProposal, StorageError> {
        sqlx::query_as::<_, Row>(
            "SELECT id,thread_id,grant_id,action,field,item_id,text,old_text,
        expected_item_revision,status,created_at,approved_principal,approved_agent,
        approved_request_entry,connection_id,entry_id,withdrawn_at FROM design_vision_proposal
        WHERE project_id=? AND id=?",
        )
        .bind(project.as_str())
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(StorageError::NotFound("vision proposal"))?
        .view(conn, content)
        .await
    }
}

impl DesignStore {
    pub async fn list_vision_proposals(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<VisionProposal>, DesignError> {
        let mut txn = self.storage.reader().begin().await?;
        Self::list_vision_proposals_in(&mut txn, project).await
    }

    pub(super) async fn list_vision_proposals_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Vec<VisionProposal>, DesignError> {
        let content = ProposalReadRows::live_vision(conn, project).await?;
        let rows = sqlx::query_as::<_, Row>(
            "SELECT id,thread_id,grant_id,action,field,item_id,text,old_text,
            expected_item_revision,status,created_at,approved_principal,approved_agent,
            approved_request_entry,connection_id,entry_id,withdrawn_at FROM design_vision_proposal
            WHERE project_id=? ORDER BY seq",
        )
        .bind(project.as_str())
        .fetch_all(&mut *conn)
        .await?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row.view(conn, &content).await?);
        }
        Ok(result)
    }
}

pub(crate) struct ProposalReadRows;
