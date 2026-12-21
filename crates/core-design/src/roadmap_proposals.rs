//! Roadmap proposal values and service entry points.
use super::{Design, DesignChange, OutcomeContent, OutcomeId, PartId, ProposalStatus};
use core_db::CommandContext;
use core_grants::Writer;

use crate::{DesignError, Grant, OperationId, ProjectId, ThreadId};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::collections::BTreeSet;
use utoipa::ToSchema;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum RoadmapAction {
    First,
    Add,
    Change,
    Remove,
}

/// One outcome of a proposal, with the parts it references.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, schemars::JsonSchema)]
pub struct ProposedOutcome {
    /// A slug, unique in the proposal.
    pub key: String,
    /// Another key of this proposal, for a first roadmap.
    pub parent_key: Option<String>,
    /// An existing outcome: an add's parent, or a change's resulting parent
    /// (absent for the top level).
    #[schemars(with = "Option<String>")]
    pub parent: Option<OutcomeId>,
    pub content: OutcomeContent,
    #[schemars(with = "Vec<String>")]
    pub parts: Vec<PartId>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct RoadmapPropose {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command_id: Option<String>,
    pub action: RoadmapAction,
    pub outcomes: Vec<ProposedOutcome>,
    #[schemars(with = "Option<String>")]
    pub outcome_id: Option<OutcomeId>,
    pub replaces: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RoadmapProposal {
    #[serde(default)]
    pub approved_by: Option<core_grants::ApprovedBy>,
    pub id: String,
    #[schema(required = true)]
    pub thread_id: Option<ThreadId>,
    #[schema(required = true)]
    pub grant_id: Option<core_grants::GrantId>,
    #[schema(required = true)]
    pub connection_id: Option<String>,
    pub action: RoadmapAction,
    pub outcomes: Vec<ProposedOutcome>,
    pub outcome_id: Option<OutcomeId>,
    pub old: Option<OutcomeContent>,
    /// The named outcome's parent when proposed; a change whose parent differs moves it.
    #[serde(default)]
    pub old_parent: Option<OutcomeId>,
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
    pub async fn roadmap_proposal_command(
        &self,
        grant: &Grant,
        args: &mut RoadmapPropose,
    ) -> Result<(Writer, Option<OperationId>, CommandContext), DesignError> {
        let (writer, turn) = self
            .proposal_writer(
                grant,
                "roadmap_propose needs a Planner's conversation",
                "no turn is running",
            )
            .await?;
        for outcome in &mut args.outcomes {
            outcome.content.title = outcome.content.title.trim().to_owned();
        }
        let command_id = args.command_id.take();
        let ctx =
            Self::proposal_command(&writer, turn.as_ref(), command_id, "RoadmapPropose", args)?;
        Ok((writer, turn, ctx))
    }

    /// Proposes inside the caller's transaction with its snapshot of planned outcomes.
    pub async fn propose_roadmap_in(
        conn: &mut SqliteConnection,
        ctx: &CommandContext,
        writer: &Writer,
        project: &ProjectId,
        turn: Option<&OperationId>,
        args: RoadmapPropose,
        planned: &BTreeSet<String>,
    ) -> Result<RoadmapProposal, DesignError> {
        super::store::DesignStore::propose_roadmap_in(
            conn, ctx, writer, project, turn, args, planned,
        )
        .await
        .map_err(DesignError::invalid_constraint)
    }

    pub async fn roadmap_proposals(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<RoadmapProposal>, DesignError> {
        self.store.list_roadmap_proposals(project).await
    }

    /// Approves a roadmap proposal in the caller's transaction. `planned` is
    /// the set of outcomes a plan links to: a removal of one of them is refused.
    pub async fn approve_roadmap_proposal_in(
        conn: &mut SqliteConnection,
        ctx: &CommandContext,
        project: &ProjectId,
        proposal: &str,
        approver: &core_grants::Approver,
        planned: &BTreeSet<String>,
    ) -> Result<DesignChange, DesignError> {
        super::store::DesignStore::approve_roadmap_in(
            conn, ctx, project, proposal, approver, planned,
        )
        .await
    }
}
