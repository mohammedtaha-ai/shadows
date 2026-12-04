//! Approval provenance derived by the core from the authenticated call path.
use super::Writer;
use core_db::Actor;
use core_db::{Anchor, CommandContext};
use core_threads::{ThreadEntryId, ThreadId};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Approver {
    Person,
    Planner(PlannerApprover),
    External(ExternalApprover),
}

/// A Planner approving through its own turn: the only approver whose command id is
/// derived by the core, so only it builds one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannerApprover {
    pub writer: Writer,
    pub turn: String,
    pub harness: String,
}

/// An external agent approving its own proposal once the person said yes to its
/// question: the command id is the caller's, as for its proposals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalApprover {
    pub writer: Writer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ApprovalRequest {
    pub thread_id: ThreadId,
    pub entry_id: ThreadEntryId,
    pub ordinal: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ApprovedBy {
    pub principal: String,
    pub agent: String,
    pub request: Option<ApprovalRequest>,
}

impl PlannerApprover {
    pub fn command(&self, kind: &str, params: serde_json::Value) -> CommandContext {
        let (writer, turn) = (&self.writer, &self.turn);
        let fp = CommandContext::fingerprint(kind, &params);
        let (principal_kind, principal_id) = writer.principal();
        CommandContext {
            agent: Some(format!("planner:{}", self.harness)),
            principal_kind: principal_kind.into(),
            principal_id,
            command_id: Anchor::derived_id(Anchor::Operation(turn.as_str()), &fp),
            command_kind: kind.into(),
            command_schema_ver: 1,
            request_fingerprint: fp,
        }
    }
}

impl ExternalApprover {
    pub fn command(
        &self,
        kind: &str,
        params: serde_json::Value,
        command_id: String,
    ) -> CommandContext {
        let fp = CommandContext::fingerprint(kind, &params);
        let (principal_kind, principal_id) = self.writer.principal();
        CommandContext {
            agent: Some(self.agent()),
            principal_kind: principal_kind.into(),
            principal_id,
            command_id,
            command_kind: kind.into(),
            command_schema_ver: 1,
            request_fingerprint: fp,
        }
    }

    pub fn agent(&self) -> String {
        let grant = self
            .writer
            .grant()
            .map(ToString::to_string)
            .unwrap_or_default();
        format!("external:{grant}")
    }
}

impl Approver {
    pub fn agent(&self) -> String {
        match self {
            Self::Person => "human".into(),
            Self::Planner(planner) => format!("planner:{}", planner.harness),
            Self::External(external) => external.agent(),
        }
    }
    pub fn actor(&self) -> Actor {
        match self {
            Self::Person => Actor::user("local"),
            Self::Planner(planner) => planner.writer.actor(),
            Self::External(external) => external.writer.actor(),
        }
    }
}
