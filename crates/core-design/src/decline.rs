//! The person's command to decline a design proposal.
use crate::{Design, DesignError, ProjectId};
use core_db::CommandContext;

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub enum DeclineTarget {
    Vision(String),
    Map(String),
    Roadmap(String),
    Decision { id: String, version: i64 },
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct DeclineOutcome {
    pub kind: String,
    pub id: String,
    #[schema(required = true)]
    pub version: Option<i64>,
}

impl DeclineTarget {
    pub(super) fn command_kind(&self) -> &'static str {
        match self {
            Self::Vision(_) => "VisionProposalDecline",
            Self::Map(_) => "MapProposalDecline",
            Self::Roadmap(_) => "RoadmapProposalDecline",
            Self::Decision { .. } => "DecisionDecline",
        }
    }

    pub(super) fn event_kind(&self) -> &'static str {
        match self {
            Self::Vision(_) => "VisionProposalDeclined",
            Self::Map(_) => "MapProposalDeclined",
            Self::Roadmap(_) => "RoadmapProposalDeclined",
            Self::Decision { .. } => "DecisionDeclined",
        }
    }

    pub(super) fn outcome(&self) -> DeclineOutcome {
        let (kind, id, version) = match self {
            Self::Vision(id) => ("vision", id, None),
            Self::Map(id) => ("map", id, None),
            Self::Roadmap(id) => ("roadmap", id, None),
            Self::Decision { id, version } => ("decision", id, Some(*version)),
        };
        DeclineOutcome {
            kind: kind.into(),
            id: id.clone(),
            version,
        }
    }
}

impl Design {
    pub async fn decline_proposal(
        &self,
        command_id: String,
        project: &ProjectId,
        target: DeclineTarget,
    ) -> Result<DeclineOutcome, DesignError> {
        let person = core_grants::Approver::Person;
        let mut ctx = CommandContext::user(
            command_id,
            target.command_kind(),
            serde_json::json!({"project": project, "target": target}),
        );
        ctx.agent = Some(person.agent());
        self.store.decline(ctx, project.clone(), target).await
    }
}
