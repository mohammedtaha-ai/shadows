//! Workspace reads and Planner proposal translation.
use super::{
    refusal::{Refusal, answer},
    server::Shadows,
};
use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use shadows_core::{DeclineTarget, Grant, VisionAction, VisionField, VisionPropose};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub(super) struct VisionProposeArgs {
    action: VisionAction,
    /// Required when proposing from an external project connection.
    command_id: Option<String>,
    /// add only: the field the new item joins. An edit or a removal is refused with it.
    field: Option<VisionField>,
    /// edit and remove only: the item's id, such as G2. It names its field.
    item_id: Option<String>,
    /// add and edit: the item's whole text. A removal has none.
    text: Option<String>,
    /// A pending card's proposal id, to replace that card with this one.
    replaces: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub(super) struct ProposalApproveArgs {
    proposal_id: String,
    /// Required from an external project connection; repeating it answers the same approval.
    command_id: Option<String>,
}

/// Which pending card `proposal_withdraw` names.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum WithdrawKind {
    Vision,
    Map,
    Roadmap,
    Decision,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub(super) struct ProposalWithdrawArgs {
    kind: WithdrawKind,
    /// The proposal id, or a decision's id such as D2.
    id: String,
    /// decision only: the proposed revision to withdraw, its latest.
    version: Option<i64>,
    /// Required from an external project connection; repeating it answers the same withdrawal.
    command_id: Option<String>,
}

#[tool_router(router = workspace_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "Withdraw your own pending card when it is wrong and no replacement \
        follows: it leaves the person's queue as Withdrawn. To replace a card, propose again with \
        `replaces`; a decision's new revision supersedes the older one."
    )]
    async fn proposal_withdraw(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ProposalWithdrawArgs>,
    ) -> CallToolResult {
        let target = match (args.kind, args.version) {
            (WithdrawKind::Decision, Some(version)) => DeclineTarget::Decision {
                id: args.id,
                version,
            },
            (WithdrawKind::Decision, None) => {
                return answer::<()>(Err(Refusal::new(
                    shadows_core::ErrorCode::InvalidCommand,
                    "a decision names the version to withdraw",
                )));
            }
            (_, Some(_)) => {
                return answer::<()>(Err(Refusal::new(
                    shadows_core::ErrorCode::InvalidCommand,
                    "only a decision names a version",
                )));
            }
            (WithdrawKind::Vision, None) => DeclineTarget::Vision(args.id),
            (WithdrawKind::Map, None) => DeclineTarget::Map(args.id),
            (WithdrawKind::Roadmap, None) => DeclineTarget::Roadmap(args.id),
        };
        answer(
            self.core
                .design()
                .withdraw_proposal(&grant, args.command_id, target)
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(description = "Approve a vision proposal at the person's request, recorded as Planner.")]
    async fn vision_approve(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ProposalApproveArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .design()
                .approve_vision_proposal_as_agent(&grant, args.command_id, &args.proposal_id)
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Approve a map at the person's request. First-map waivers need their button."
    )]
    async fn map_approve(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ProposalApproveArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .design()
                .approve_map_proposal_as_agent(&grant, args.command_id, &args.proposal_id)
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Propose a project map. first proposes all parts with slug keys
        and parent_key;
        add/change proposes one part, change names part_id.
        A change replaces content and parent: give the current parent to keep the part in place,
        another part's id to move it under that part, or none to move it to the top level.
        Include served vision ids, the folder,
        layers with their stack-specific places and contract rules.
        First-map waivers, of waivable kinds, need written reasons.
        One call draws one card. Approval is separate; this tool writes no approved parts.
        Then read `project_state`: its `next` says the step after this one."
    )]
    async fn map_propose(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<shadows_core::MapPropose>,
    ) -> CallToolResult {
        answer(
            self.core
                .design()
                .propose_map(&grant, args)
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Approve a roadmap proposal at the person's request, recorded as \
        Planner."
    )]
    async fn roadmap_approve(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ProposalApproveArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .plans()
                .approve_roadmap_proposal_as_agent(&grant, args.command_id, &args.proposal_id)
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Propose the roadmap once the map is approved. first proposes \
        every outcome with slug keys and parent_key; after it, add, change or remove one \
        outcome (change and remove name outcome_id; add may name an existing parent; a \
        change replaces content, parts and parent, so give the current parent to keep it \
        and omit it to move the outcome to the top). Each \
        outcome has a title, intended result, acceptance items and the part ids it \
        references (at least one). One call draws one card. Approval is separate; this tool \
        writes no outcome. Then read `project_state`: its `next` says the step after this one."
    )]
    async fn roadmap_propose(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<shadows_core::RoadmapPropose>,
    ) -> CallToolResult {
        answer(
            self.core
                .plans()
                .propose_roadmap(&grant, args)
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Propose one change to the vision: add an item to a field (give field and \
        text), or edit or remove an item by its id (give item_id, and text for an edit; never \
        field). One call is one card; several calls in a reply are several cards. Nothing \
        changes until the button or Planner approval tool approves. \
        Then read `project_state`: its `next` says the step after this one."
    )]
    async fn vision_propose(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<VisionProposeArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .design()
                .propose_vision(
                    &grant,
                    VisionPropose {
                        command_id: args.command_id,
                        action: args.action,
                        field: args.field,
                        item_id: args.item_id,
                        text: args.text,
                        replaces: args.replaces,
                    },
                )
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Read this project's workspace: the vision a person wrote, and its \
            top-level parts and roadmap outcomes. Read it before planning new work. It is \
            read only. The project's stage is in project_state, its plans in workflow_list; a \
            draft serves an outcome through plan_edit's outcomes_link."
    )]
    async fn workspace_get(&self, Extension(grant): Extension<Grant>) -> CallToolResult {
        answer(
            self.core
                .design()
                .workspace_for(&grant)
                .await
                .map_err(Refusal::from),
        )
    }
}
