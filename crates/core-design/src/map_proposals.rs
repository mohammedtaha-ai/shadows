//! Map proposal values and service entry points.
use super::{Design, DesignChange, PartContent, PartId, ProposalStatus};
use core_db::CommandContext;

use crate::{DesignError, Grant, ProjectId, ThreadId};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum MapAction {
    First,
    Add,
    Change,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, schemars::JsonSchema)]
pub struct ProposedPart {
    pub key: String,
    pub parent_key: Option<String>,
    #[schemars(with = "Option<String>")]
    pub parent: Option<PartId>,
    pub content: PartContent,
}
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, schemars::JsonSchema)]
pub struct ProposedWaiver {
    pub part: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct MapPropose {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command_id: Option<String>,
    pub action: MapAction,
    pub parts: Vec<ProposedPart>,
    #[schemars(with = "Option<String>")]
    pub part_id: Option<PartId>,
    #[serde(default)]
    pub waivers: Vec<ProposedWaiver>,
    pub replaces: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MapProposal {
    #[serde(default)]
    pub unserved: Vec<String>,
    #[serde(default)]
    pub approved_by: Option<core_grants::ApprovedBy>,
    pub id: String,
    #[schema(required = true)]
    pub thread_id: Option<ThreadId>,
    #[schema(required = true)]
    pub grant_id: Option<core_grants::GrantId>,
    #[schema(required = true)]
    pub connection_id: Option<String>,
    pub action: MapAction,
    pub parts: Vec<ProposedPart>,
    pub part_id: Option<PartId>,
    pub old: Option<PartContent>,
    /// The changed part's parent when the card was proposed.
    #[serde(default)]
    pub old_parent: Option<PartId>,
    pub waivers: Vec<ProposedWaiver>,
    pub status: ProposalStatus,
    pub outdated: bool,
    pub created_at: String,
    /// The ordinal of the conversation entry holding the card, when a Planner proposed it:
    /// the web links to it there.
    #[serde(default)]
    #[schema(required = true)]
    pub entry_ordinal: Option<i64>,
    /// When the agent that proposed it withdrew it; its status is then Superseded.
    #[serde(default)]
    #[schema(required = true)]
    pub withdrawn_at: Option<String>,
}
impl Design {
    pub async fn approve_map_proposal_as_agent(
        &self,
        grant: &Grant,
        command_id: Option<String>,
        proposal: &str,
    ) -> Result<DesignChange, DesignError> {
        let (approver, ctx) = self
            .agent_approval(
                grant,
                command_id,
                "MapProposalApprove",
                serde_json::json!({"project":grant.project_id,"proposal":proposal}),
            )
            .await?;
        // The store performs waiver rejection after project scoping and authority checks.
        self.store
            .approve_map_proposal_in(&ctx, &grant.project_id, proposal, &approver)
            .await
            .map_err(DesignError::invalid_constraint)
    }

    pub async fn propose_map(
        &self,
        grant: &Grant,
        mut args: MapPropose,
    ) -> Result<MapProposal, DesignError> {
        let (writer, turn) = self
            .proposal_writer(
                grant,
                "map_propose needs a Planner's conversation",
                "no turn is running",
            )
            .await?;
        for part in &mut args.parts {
            // Use canonical values for replay. The complete shape check reports invalid fields.
            let _ = super::map_rules::MapRules::normalise(&mut part.content);
        }
        let command_id = args.command_id.take();
        let ctx = Self::proposal_command(&writer, turn.as_ref(), command_id, "MapPropose", &args)?;
        self.store
            .propose_map_in(&ctx, &writer, &grant.project_id, turn.as_ref(), args)
            .await
            .map_err(DesignError::invalid_constraint)
    }
    pub async fn map_proposals(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<MapProposal>, DesignError> {
        self.store.list_map_proposals(project).await
    }
    /// Where the approved map does not fit the structure the project uses.
    pub async fn map_misfits(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<super::MapMisfit>, DesignError> {
        self.store.map_misfits(project).await
    }
    /// What a map proposal needs now, from the rules `propose_map` checks it by.
    pub async fn map_needs(&self, project: &ProjectId) -> Result<super::MapNeeds, DesignError> {
        self.store.map_needs(project).await
    }
    pub async fn approve_map_proposal(
        &self,
        command_id: String,
        project: &ProjectId,
        proposal: &str,
    ) -> Result<DesignChange, DesignError> {
        let ctx = CommandContext::user(
            command_id,
            "MapProposalApprove",
            serde_json::json!({"project":project,"proposal":proposal}),
        );
        self.store
            .approve_map_proposal_in(&ctx, project, proposal, &core_grants::Approver::Person)
            .await
            .map_err(DesignError::invalid_constraint)
    }
}
