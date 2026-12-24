//! A structure the Planner proposes and the person approves.

use crate::library::checked;
use crate::{
    PartKind, StandardRule, Standards, StandardsError, StructureContent, StructureRef, VersionRef,
    validation,
};
use core_db::{Anchor, CommandContext};
use core_grants::{Grant, Writer};
use core_projects::ProjectId;
use core_threads::ThreadId;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct StructurePropose {
    /// The structure version it starts from. With the person's own structure and its name, the
    /// proposal is that structure's next version; otherwise it is a new structure.
    #[serde(default)]
    pub base: Option<VersionRef>,
    pub name: String,
    /// One or two sentences: what kind of project it suits.
    pub about: String,
    /// Every part kind, whole: what is left out of a new version is removed.
    pub parts: Vec<PartKind>,
    /// Every rule, whole.
    #[serde(default)]
    pub rules: Vec<StandardRule>,
    /// Why it is like this, for the person who approves it.
    pub note: String,
    /// true moves this project to it once approved.
    pub use_here: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub enum StructureProposalStatus {
    Pending,
    Approved,
    Declined,
    Superseded,
}

impl StructureProposalStatus {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Approved => "Approved",
            Self::Declined => "Declined",
            Self::Superseded => "Superseded",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureProposal {
    pub id: String,
    pub thread_id: ThreadId,
    /// The version it started from, and what differs from it.
    #[schema(required = true)]
    pub base: Option<StructureRef>,
    pub changes: Vec<String>,
    /// true when approving saves the next version of `base`, not a new structure.
    pub new_version: bool,
    pub name: String,
    pub about: String,
    pub note: String,
    pub content: StructureContent,
    pub use_here: bool,
    /// The files that break it, when it was taken from a project's own code. The layer check
    /// fills it; without one it is empty.
    #[serde(default)]
    #[schema(value_type = Vec<Object>, required = true)]
    pub breaks: Vec<serde_json::Value>,
    pub status: StructureProposalStatus,
    /// Why a pending proposal can no longer be approved.
    #[serde(default)]
    #[schema(required = true)]
    pub outdated: Option<String>,
    pub created_at: String,
    /// The conversation entry that holds the card.
    #[serde(default)]
    #[schema(required = true)]
    pub entry_ordinal: Option<i64>,
    /// What approving it saved.
    #[serde(default)]
    #[schema(required = true)]
    pub made: Option<StructureRef>,
}

impl Standards {
    /// Puts a card in the Planner's conversation. A project has one pending proposal: a new one
    /// takes the older one's place.
    pub async fn propose_structure(
        &self,
        grant: &Grant,
        args: StructurePropose,
    ) -> Result<StructureProposal, StandardsError> {
        self.ship().await?;
        let writer = Writer::from_grant(grant, Some("thread grant needs its conversation"))?;
        let Writer::Planner { thread, .. } = &writer else {
            return Err(core_grants::GrantsError::GrantScopeMessage(
                "structure_propose needs a Planner's conversation".into(),
            )
            .into());
        };
        let turn = core_operations::Operations::new(self.store.storage.clone())
            .running_for(thread)
            .await?
            .ok_or_else(|| StandardsError::Invalid("no turn is running".into()))?;
        let kind = "StructurePropose";
        let fingerprint = CommandContext::fingerprint(kind, &serde_json::to_value(&args)?);
        let (principal_kind, principal_id) = writer.principal();
        let ctx = CommandContext {
            agent: None,
            principal_kind: principal_kind.into(),
            principal_id,
            command_id: Anchor::derived_id(Anchor::Operation(turn.as_str()), &fingerprint),
            command_kind: kind.into(),
            command_schema_ver: 1,
            request_fingerprint: fingerprint,
        };
        let content = checked(StructureContent {
            parts: args.parts,
            rules: args.rules,
        })?;
        let invalid = StandardsError::Invalid;
        let args = crate::store::proposals::Checked {
            base: args.base,
            name: validation::name(&args.name).map_err(invalid)?,
            about: validation::about(&args.about).map_err(invalid)?,
            note: validation::about(&args.note).map_err(invalid)?,
            content,
            use_here: args.use_here,
        };
        self.store
            .propose(ctx, writer, turn, grant.project_id.clone(), args)
            .await
    }

    pub async fn structure_proposal(
        &self,
        project: &ProjectId,
        id: &str,
    ) -> Result<StructureProposal, StandardsError> {
        self.store.proposal(project, id).await
    }

    /// A project's proposals, oldest first.
    pub async fn structure_proposals(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<StructureProposal>, StandardsError> {
        self.store.proposals(project).await
    }

    /// The person's approval: the structure joins the library and, when the card says so, the
    /// project moves to it.
    pub async fn approve_structure_proposal(
        &self,
        command_id: String,
        project: &ProjectId,
        id: &str,
    ) -> Result<StructureProposal, StandardsError> {
        self.answer(command_id, project, id, true).await
    }

    pub async fn decline_structure_proposal(
        &self,
        command_id: String,
        project: &ProjectId,
        id: &str,
    ) -> Result<StructureProposal, StandardsError> {
        self.answer(command_id, project, id, false).await
    }

    async fn answer(
        &self,
        command_id: String,
        project: &ProjectId,
        id: &str,
        approve: bool,
    ) -> Result<StructureProposal, StandardsError> {
        let kind = if approve {
            "StructureProposalApprove"
        } else {
            "StructureProposalDecline"
        };
        let params = serde_json::json!({"project": project, "proposal": id});
        let ctx = CommandContext::user(command_id, kind, params);
        self.store
            .answer(ctx, project.clone(), id.to_owned(), approve)
            .await
    }
}
