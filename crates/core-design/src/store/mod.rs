//! Persistence of the project design workspace.
mod agreement_binding;
mod agreement_write;
mod agreements;
mod anchors;
mod decisions;
mod element_approval;
mod elements;
mod hierarchy;
mod identity;
mod layout;
mod map_approval;
mod map_proposal_read;
mod map_proposal_shape;
mod map_proposals;
mod map_versions;
mod mockups;
pub use mockups::{Preparation, PreparedApproval, PreparedMockups};
mod outcome_edit;
mod outcomes;
mod part_edit;
mod parts;
mod proposal_approval;
mod proposal_decline;
mod proposal_origin;
mod proposal_read;
mod proposal_withdraw;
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
    pub exceptions: Vec<core_standards::StructureException>,
}

impl DesignStore {
    pub(super) async fn waiting(&self, project: &ProjectId) -> Result<WaitingRows, DesignError> {
        let mut tx = self.storage.reader().begin().await?;
        Ok(WaitingRows {
            vision: Self::list_vision_proposals_in(&mut tx, project).await?,
            map: Self::list_map_proposals_in(&mut tx, project).await?,
            roadmap: Self::list_roadmap_proposals_in(&mut tx, project).await?,
            decisions: Self::decisions_in(&mut tx, project).await?,
            exceptions: core_standards::Standards::exceptions_in(&mut tx, project).await?,
        })
    }
}

impl DesignStore {
    pub(super) async fn live_vision_in(
        conn: &mut sqlx::SqliteConnection,
        project: &ProjectId,
    ) -> Result<crate::VisionContent, core_db::StorageError> {
        proposal_read::ProposalReadRows::live_vision(conn, project).await
    }

    /// The conversation ordinal of a card's entry; an external agent's card has no entry.
    pub(super) async fn card_ordinal_in(
        conn: &mut sqlx::SqliteConnection,
        entry: Option<&str>,
    ) -> Result<Option<i64>, core_db::StorageError> {
        let Some(entry) = entry else {
            return Ok(None);
        };
        let id = core_threads::ThreadEntryId::from_recorded(entry.to_owned());
        Ok(Some(core_threads::Threads::entry_in(conn, &id).await?.1))
    }
}
