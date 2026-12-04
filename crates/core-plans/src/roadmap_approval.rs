//! Roadmap approval, which refuses to remove an outcome a plan links to.
use super::Plans;
use crate::{Grant, PlansError, ProjectId};
use core_db::CommandContext;
use core_design::{Design, DesignChange, RoadmapProposal, RoadmapPropose};
use core_grants::Approver;

impl Plans {
    pub async fn propose_roadmap(
        &self,
        grant: &Grant,
        mut args: RoadmapPropose,
    ) -> Result<RoadmapProposal, PlansError> {
        let (writer, turn, ctx) = self
            .design
            .roadmap_proposal_command(grant, &mut args)
            .await?;
        let project = grant.project_id.clone();
        self.store
            .storage
            .write_txn_as::<_, _, PlansError>(move |conn| {
                Box::pin(async move {
                    let planned = Self::outcomes_with_plans_in(conn, &project).await?;
                    Design::propose_roadmap_in(
                        conn,
                        &ctx,
                        &writer,
                        &project,
                        turn.as_ref(),
                        args,
                        &planned,
                    )
                    .await
                    .map_err(PlansError::from)
                })
            })
            .await
    }

    pub async fn approve_roadmap_proposal(
        &self,
        command_id: String,
        project: &ProjectId,
        proposal: &str,
    ) -> Result<DesignChange, PlansError> {
        let ctx = CommandContext::user(
            command_id,
            "RoadmapProposalApprove",
            serde_json::json!({"project":project,"proposal":proposal}),
        );
        self.approve_roadmap_with(ctx, project, proposal, Approver::Person)
            .await
    }

    pub async fn approve_roadmap_proposal_as_agent(
        &self,
        grant: &Grant,
        command_id: Option<String>,
        proposal: &str,
    ) -> Result<DesignChange, PlansError> {
        let (approver, ctx) = self
            .design
            .agent_approval(
                grant,
                command_id,
                "RoadmapProposalApprove",
                serde_json::json!({"project":grant.project_id,"proposal":proposal}),
            )
            .await?;
        self.approve_roadmap_with(ctx, &grant.project_id, proposal, approver)
            .await
    }

    async fn approve_roadmap_with(
        &self,
        ctx: CommandContext,
        project: &ProjectId,
        proposal: &str,
        approver: Approver,
    ) -> Result<DesignChange, PlansError> {
        let (project, proposal) = (project.clone(), proposal.to_owned());
        self.store
            .storage
            .write_txn_as::<_, _, PlansError>(move |conn| {
                Box::pin(async move {
                    let planned = Self::outcomes_with_plans_in(conn, &project).await?;
                    Design::approve_roadmap_proposal_in(
                        conn, &ctx, &project, &proposal, &approver, &planned,
                    )
                    .await
                    .map_err(PlansError::from)
                })
            })
            .await
            .map_err(PlansError::invalid_constraint)
    }
}
