//! Shared authority for proposals.
use super::Design;
use crate::{DesignError, Grant, OperationId};
use core_db::{Anchor, CommandContext};
use core_grants::{Approver, GrantKind, Writer};
impl Design {
    pub(super) async fn proposal_writer(
        &self,
        grant: &Grant,
        scope_message: &str,
        running_message: &str,
    ) -> Result<(Writer, Option<OperationId>), DesignError> {
        let writer = Writer::from_grant(grant, Some("thread grant needs its conversation"))?;
        self.with_turn(writer, scope_message, running_message).await
    }

    /// Who writes elements, decisions and the identity: the Planner, the designer or an
    /// external agent, with its running turn.
    pub(super) async fn design_writer(
        &self,
        grant: &Grant,
        tool: &str,
    ) -> Result<(Writer, Option<OperationId>), DesignError> {
        self.with_turn(
            Writer::of_design(grant)?,
            &format!("{tool} needs a Planner's or a designer's conversation"),
            "no turn is running for this conversation",
        )
        .await
    }

    async fn with_turn(
        &self,
        writer: Writer,
        scope_message: &str,
        running_message: &str,
    ) -> Result<(Writer, Option<OperationId>), DesignError> {
        let turn = match &writer {
            Writer::Planner { thread, .. } | Writer::Designer { thread, .. } => Some(
                self.operations
                    .running_for(thread)
                    .await?
                    .ok_or_else(|| DesignError::InvalidCommand(running_message.into()))?,
            ),
            Writer::External { .. } => None,
            Writer::Person => return Err(DesignError::GrantScope(scope_message.into())),
        };
        Ok((writer, turn))
    }

    pub(super) fn external_command_id(command_id: Option<String>) -> Result<String, DesignError> {
        command_id
            .map(|id| id.trim().to_owned())
            .filter(|id| !id.is_empty())
            .ok_or_else(|| {
                DesignError::InvalidCommand("an external agent names its command_id".into())
            })
    }

    pub(super) fn proposal_command(
        writer: &Writer,
        turn: Option<&OperationId>,
        command_id: Option<String>,
        kind: &str,
        args: &impl serde::Serialize,
    ) -> Result<CommandContext, DesignError> {
        let fp = CommandContext::fingerprint(kind, &serde_json::to_value(args)?);
        let (principal_kind, principal_id) = writer.principal();
        let command_id = match turn {
            Some(turn) => Anchor::derived_id(Anchor::Operation(turn.as_str()), &fp),
            None => Self::external_command_id(command_id)?,
        };
        Ok(CommandContext {
            agent: None,
            principal_kind: principal_kind.into(),
            principal_id,
            command_id,
            command_kind: kind.into(),
            command_schema_ver: 1,
            request_fingerprint: fp,
        })
    }

    /// The approver an agent grant approves as, with its command: a Planner's is derived
    /// from its running turn (its `command_id` ignored); an external agent names its own.
    pub async fn agent_approval(
        &self,
        grant: &Grant,
        command_id: Option<String>,
        kind: &str,
        params: serde_json::Value,
    ) -> Result<(Approver, CommandContext), DesignError> {
        match grant.kind {
            GrantKind::Thread => {
                let planner = self.planner_approver(grant).await?;
                let ctx = planner.command(kind, params);
                Ok((Approver::Planner(planner), ctx))
            }
            GrantKind::Project => {
                let external = core_grants::ExternalApprover {
                    writer: Writer::from_grant(grant, None)?,
                };
                let ctx = external.command(kind, params, Self::external_command_id(command_id)?);
                Ok((Approver::External(external), ctx))
            }
            GrantKind::Executor
            | GrantKind::Designer
            | GrantKind::Reader
            | GrantKind::Assistant => Err(core_grants::GrantsError::GrantScope.into()),
        }
    }
}
