//! The project design workspace service.
use core_db::Storage;

mod agreement;
mod agreement_scope;
mod analysis;
pub use analysis::{Analysis, AnalysisArea, AreaReadiness, AreaState, PendingApproval, Relation};
mod anchors;
mod approvals;
pub use agreement_scope::AgreementOrigin;
pub use approvals::{ApprovalItem, ApprovalOutcome};
mod agreement_validation;
mod agreements;
mod decisions;
mod decline;
pub use decline::{DeclineOutcome, DeclineTarget};
mod elements;
mod identity;
pub use identity::{
    Density, Identity, IdentityBrief, IdentityContent, IdentityImage, IdentityInput, IdentityType,
    IdentityView, LowContrast,
};
mod mockup_bundle;
mod mockup_preview;
mod mockup_summary;
mod mockups;
pub use mockup_summary::{MockupAction, MockupNotes, MockupPageText, MockupSummary, MockupToken};
pub use mockups::{
    FileLines, MockupDigest, MockupFile, MockupFileContent, MockupFileInput, MockupPage,
    MockupQuery, MockupRegion, MockupRevision, MockupSaved, RevisionDigest, SaveMockup,
};
mod map_proposals;
mod map_rules;
pub use map_proposals::{MapAction, MapProposal, MapPropose, ProposedPart, ProposedWaiver};
pub use map_rules::{Finding, MapRefusal};
mod layout;
pub use layout::{
    LayoutException, LayoutLayer, LayoutPart, OwnedVia, PathOwner, ProjectLayout, RuleText,
};
mod model;
mod ops;
mod outcomes;
mod parts;
mod proposals;
mod roadmap_proposals;
pub use proposals::{ProposalStatus, VisionAction, VisionProposal, VisionPropose};
pub use roadmap_proposals::{ProposedOutcome, RoadmapAction, RoadmapProposal, RoadmapPropose};
pub mod stage;
mod structure;
pub use structure::{Misfit, ProjectStructure, StructureOption};
mod store;
pub use store::{Preparation, PreparedApproval, PreparedMockups};
mod vision_items;
mod waiting;
mod withdraw;
mod workspace;
pub use model::{AnsweredItem, AnsweredOutcome, Waiting, WaitingItem};

use std::sync::Arc;

use core_projects::ProjectId;
#[cfg(feature = "test-support")]
pub use model::ElementSeed;
pub use model::WorkspaceOp;
pub use model::{
    Alternative, Cardinality, ColumnRef, DesignElement, ElementContent, ElementDelete,
    ElementInput, ElementKind, FlowContent, FlowError, ScreenContent, ScreenLink, TableColumn,
    TableContent, TableRelation, TechnologyContent,
};
pub use model::{
    ContractHead, DecisionInput, DecisionRecord, DecisionState, DesignAnchor, DesignChange,
    DesignRevision, KindNeed, LayerNeed, MapNeeds, Outcome, OutcomeContent, OutcomeId, OutcomePage,
    Part, PartContent, PartId, PartLayer, PartPage, PartWaiver, VisionContent, VisionField,
    VisionItem, VisionView, WorkspaceView,
};

#[derive(Clone)]
pub struct Design {
    store: Arc<store::DesignStore>,
    operations: core_operations::Operations,
    /// Hides every saved value in a decision before it is stored.
    secrets: Arc<core_secrets::Secrets>,
}
pub use agreement::{
    AgreementContent, AgreementId, AgreementIssue, AgreementParty, AgreementRole, AgreementState,
    AgreementVersion, AgreementWriter,
};
pub use stage::{Stage, StageView};

impl Design {
    #[cfg(feature = "test-support")]
    pub async fn seed_map_for_tests(&self, project: &ProjectId) -> Result<(), DesignError> {
        Ok(self.store.seed_map_for_tests(project).await?)
    }
    #[cfg(feature = "test-support")]
    pub async fn seed_roadmap_for_tests(&self, project: &ProjectId) -> Result<PartId, DesignError> {
        Ok(self.store.seed_roadmap_for_tests(project).await?)
    }
    #[cfg(feature = "test-support")]
    pub async fn seed_delivery_outcome_for_tests(
        &self,
        project: &ProjectId,
    ) -> Result<OutcomeId, DesignError> {
        Ok(self.store.seed_delivery_outcome_for_tests(project).await?)
    }
    pub async fn stage(&self, project: &ProjectId) -> Result<StageView, DesignError> {
        Ok(self.store.project_stage(project).await?)
    }
    /// The project fact that ends a turn's prompt: the stage for a Planner, the identity to
    /// follow for a designer.
    pub async fn stage_line_in(
        conn: &mut sqlx::SqliteConnection,
        project: &ProjectId,
        designer: bool,
    ) -> Result<String, DesignError> {
        let analysis = Self::analysis_in(conn, project).await?;
        if designer {
            return Ok(stage::StageRules::designer_line(&analysis));
        }
        let view = Self::stage_view_in(conn, project).await?;
        Ok(stage::StageRules::line(&view, &analysis))
    }

    pub fn new(
        storage: Arc<Storage>,
        operations: core_operations::Operations,
        secrets: Arc<core_secrets::Secrets>,
        data_dir: std::path::PathBuf,
    ) -> Self {
        Self {
            store: Arc::new(store::DesignStore { storage, data_dir }),
            operations,
            secrets,
        }
    }

    pub async fn vision(&self, project: &ProjectId) -> Result<VisionView, DesignError> {
        Ok(self.store.design_vision(project).await?)
    }
}

pub use model::PartDetails;

pub use model::OutcomeDetails;

#[cfg(feature = "test-support")]
impl Design {
    pub async fn approve_vision_proposal_for_test(
        &self,
        ctx: &core_db::CommandContext,
        project: &ProjectId,
        id: &str,
        approver: &core_grants::Approver,
    ) -> Result<DesignChange, DesignError> {
        self.store
            .approve_vision_proposal_in(ctx, project, id, approver)
            .await
    }
    pub async fn propose_vision_for_test(
        &self,
        ctx: &core_db::CommandContext,
        writer: &core_grants::Writer,
        project: &ProjectId,
        turn: &crate::OperationId,
        args: VisionPropose,
    ) -> Result<VisionProposal, DesignError> {
        self.store
            .propose_vision_in(ctx, writer, project, Some(turn), args)
            .await
    }
}

mod error;
pub use error::DesignError;

mod proposal_context;

use core_db::StorageError;
use core_grants::Grant;
use core_operations::OperationId;
use core_threads::ThreadId;

#[cfg(feature = "test-support")]
pub use map_rules::{MapPart as TestMapPart, MapRules as TestMapRules};
