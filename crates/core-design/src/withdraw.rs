//! An agent takes back its own pending card or decision revision.
use crate::{DeclineOutcome, DeclineTarget, Design, DesignError, Grant};

impl Design {
    /// The agent that proposed `target` withdraws it while it is pending: a card that is
    /// wrong with no replacement coming (a replacement uses `replaces` or a new revision).
    /// The row reads Superseded with `withdrawn_at`, and Waiting answers it as Withdrawn.
    pub async fn withdraw_proposal(
        &self,
        grant: &Grant,
        command_id: Option<String>,
        target: DeclineTarget,
    ) -> Result<DeclineOutcome, DesignError> {
        let (writer, turn) = self
            .proposal_writer(
                grant,
                "proposal_withdraw needs a Planner's conversation or an external grant",
                "no turn is running for this conversation",
            )
            .await?;
        let ctx = Self::proposal_command(
            &writer,
            turn.as_ref(),
            command_id,
            "ProposalWithdraw",
            &target,
        )?;
        self.store
            .withdraw(&ctx, &writer, &grant.project_id, turn.as_ref(), target)
            .await
    }
}
