//! Approving several things at once: each keeps its own rule, and one refusal stops no other.
use core_db::CommandContext;
use core_grants::{Approver, Grant};
use core_projects::ProjectId;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{Design, DesignError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ApprovalItem {
    /// A pending vision card, by its proposal id.
    Vision {
        id: String,
    },
    /// A pending map card, by its proposal id.
    Map {
        id: String,
    },
    Decision {
        id: String,
        version: i64,
    },
    /// A table, screen, flow or technology at its latest revision.
    Element {
        id: String,
        revision: i64,
    },
    Identity {
        version: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ApprovalOutcome {
    pub item: ApprovalItem,
    pub approved: bool,
    /// Why it was refused.
    #[schema(required = true)]
    pub error: Option<String>,
}

const ITEMS_MAX: usize = 600;

impl Design {
    /// The person approves every item of the list.
    pub async fn approve_many(
        &self,
        command_id: String,
        project: &ProjectId,
        items: Vec<ApprovalItem>,
    ) -> Result<Vec<ApprovalOutcome>, DesignError> {
        let mut outcomes = Vec::with_capacity(items.len());
        for item in within(items)? {
            let (kind, params) = item.command(project);
            let ctx = CommandContext::user(format!("{command_id}:{}", item.key()), kind, params);
            let done = self
                .approve_one(project, &item, &Approver::Person, &ctx)
                .await;
            outcomes.push(ApprovalOutcome::of(item, done));
        }
        Ok(outcomes)
    }

    /// An agent approves what the person asked it to approve in this turn.
    pub async fn approve_many_as_agent(
        &self,
        grant: &Grant,
        command_id: Option<String>,
        items: Vec<ApprovalItem>,
    ) -> Result<Vec<ApprovalOutcome>, DesignError> {
        let project = &grant.project_id;
        let mut outcomes = Vec::with_capacity(items.len());
        for item in within(items)? {
            let (kind, params) = item.command(project);
            let id = command_id.as_ref().map(|id| format!("{id}:{}", item.key()));
            let (approver, ctx) = self.agent_approval(grant, id, kind, params).await?;
            let done = self.approve_one(project, &item, &approver, &ctx).await;
            outcomes.push(ApprovalOutcome::of(item, done));
        }
        Ok(outcomes)
    }

    async fn approve_one(
        &self,
        project: &ProjectId,
        item: &ApprovalItem,
        approver: &Approver,
        ctx: &CommandContext,
    ) -> Result<(), DesignError> {
        match item {
            ApprovalItem::Vision { id } => {
                self.store
                    .approve_vision_proposal_in(ctx, project, id, approver)
                    .await?;
            }
            ApprovalItem::Map { id } => {
                self.store
                    .approve_map_proposal_in(ctx, project, id, approver)
                    .await?;
            }
            ApprovalItem::Decision { id, version } => {
                self.store
                    .accept_decision_in(ctx, project, id, *version, approver)
                    .await?;
            }
            ApprovalItem::Element { id, revision } => {
                self.store
                    .approve_element_in(
                        ctx.clone(),
                        project.clone(),
                        id.clone(),
                        *revision,
                        approver.clone(),
                    )
                    .await?;
            }
            ApprovalItem::Identity { version } => {
                self.store
                    .approve_identity_in(ctx.clone(), project.clone(), *version, approver.clone())
                    .await?;
            }
        }
        Ok(())
    }
}

fn within(items: Vec<ApprovalItem>) -> Result<Vec<ApprovalItem>, DesignError> {
    if (1..=ITEMS_MAX).contains(&items.len()) {
        return Ok(items);
    }
    Err(DesignError::InvalidCommand(format!(
        "approve 1 to {ITEMS_MAX} items at once, not {}",
        items.len()
    )))
}

impl ApprovalOutcome {
    fn of(item: ApprovalItem, done: Result<(), DesignError>) -> Self {
        Self {
            item,
            approved: done.is_ok(),
            error: done.err().map(|error| error.to_string()),
        }
    }
}

impl ApprovalItem {
    fn key(&self) -> String {
        match self {
            Self::Vision { id } => format!("vision:{id}"),
            Self::Map { id } => format!("map:{id}"),
            Self::Decision { id, version } => format!("decision:{id}@{version}"),
            Self::Element { id, revision } => format!("element:{id}@{revision}"),
            Self::Identity { version } => format!("identity:{version}"),
        }
    }

    /// The command each kind already records when it is approved alone.
    fn command(&self, project: &ProjectId) -> (&'static str, serde_json::Value) {
        match self {
            Self::Vision { id } => (
                "VisionProposalApprove",
                serde_json::json!({"project":project,"proposal":id}),
            ),
            Self::Map { id } => (
                "MapProposalApprove",
                serde_json::json!({"project":project,"proposal":id}),
            ),
            Self::Decision { id, version } => (
                "DecisionAccept",
                serde_json::json!({"project":project,"decision":id,"version":version}),
            ),
            Self::Element { id, revision } => (
                "ElementApprove",
                serde_json::json!({"project":project,"element":id,"revision":revision}),
            ),
            Self::Identity { version } => (
                "IdentityApprove",
                serde_json::json!({"project":project,"version":version}),
            ),
        }
    }
}
