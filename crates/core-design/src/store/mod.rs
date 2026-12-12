//! Persistence of the project design workspace.
mod agreement_binding;
mod agreement_write;
mod agreements;
mod anchors;
mod decisions;
mod elements;
mod hierarchy;
mod layout;
mod map_approval;
mod map_proposal_read;
mod map_proposal_shape;
mod map_proposals;
mod map_versions;
mod mockups;
pub use mockups::{Preparation, PreparedApproval, PreparedMockup};
mod outcome_edit;
mod outcomes;
mod part_edit;
mod parts;
mod proposal_approval;
mod proposal_decline;
mod proposal_origin;
mod proposal_read;
mod proposals;
mod roadmap_approval;
pub(super) mod roadmap_gate;
mod roadmap_proposal_read;
mod roadmap_proposals;
#[cfg(feature = "test-support")]
mod roadmap_seed;
mod roadmap_shape;
mod stage;
mod vision;
mod vision_versions;

use core_db::Storage;
use std::sync::Arc;

use crate::{DecisionRecord, DesignError, MapProposal, ProjectId, RoadmapProposal, VisionProposal};

pub(super) struct DesignStore {
    pub(super) storage: Arc<Storage>,
    pub(super) data_dir: std::path::PathBuf,
}

pub(super) struct WaitingRows {
    pub vision: Vec<VisionProposal>,
    pub map: Vec<MapProposal>,
    pub roadmap: Vec<RoadmapProposal>,
    pub decisions: Vec<DecisionRecord>,
}

impl DesignStore {
    pub(super) async fn waiting(&self, project: &ProjectId) -> Result<WaitingRows, DesignError> {
        let mut tx = self.storage.reader().begin().await?;
        Ok(WaitingRows {
            vision: Self::list_vision_proposals_in(&mut tx, project).await?,
            map: Self::list_map_proposals_in(&mut tx, project).await?,
            roadmap: Self::list_roadmap_proposals_in(&mut tx, project).await?,
            decisions: Self::decisions_in(&mut tx, project).await?,
        })
    }
}
