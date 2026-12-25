use core_db::newtype_id;
use core_runtime::RuntimeInstanceId;

newtype_id! {
    /// Identifies the durable operation independently of its owning runtime.
    OperationId
}

impl OperationId {
    /// Reconstructs an operation identity retained by another service.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

#[derive(Debug, Clone)]
pub struct OperationRecord {
    pub id: OperationId,
    pub kind: String,
    pub status_kind: String,
    pub thread_id: Option<String>,
    pub runtime_instance_id: RuntimeInstanceId,
    pub outcome_json: Option<String>,
    pub failure_stage: Option<String>,
    pub failure_reason: Option<String>,
    pub interrupt_reason: Option<String>,
    /// The usage limit that cut it, beside its `Failed`.
    pub limit: Option<shadows_agent::events::LimitCut>,
    pub cancel_requested_at: Option<String>,
    /// The kind of who asked it to stop: the person, or Shadows as it closes.
    pub cancel_requested_by: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    /// Journal sequence of the operation's latest lifecycle event.
    pub seq: i64,
}

/// Why a turn stopped before its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StopCause {
    /// The account behind the agent is signed out.
    SignIn,
    /// The account's usage limit cut it.
    Limit,
    /// Shadows closed or was lost while it worked.
    Restart,
    /// Anything else: the recorded reason is all that is known.
    Other,
}

impl StopCause {
    /// The cause a recorded reason tells on its own: a signed-out account, or `Other`.
    pub fn told_by(reason: &str) -> Self {
        if shadows_agent::SignedOut::is_told_in(reason) {
            Self::SignIn
        } else {
            Self::Other
        }
    }
}

impl OperationRecord {
    /// Whether the turn is still Pending or Running.
    pub fn is_open(&self) -> bool {
        matches!(self.status_kind.as_str(), "Pending" | "Running")
    }

    /// `None` while the turn has not failed or been interrupted, and when the person
    /// stopped it. A turn Shadows cancelled itself, as it closed, was interrupted.
    pub fn stop_cause(&self) -> Option<StopCause> {
        let asked_by = self.cancel_requested_by.as_deref();
        let closing = asked_by == Some(core_db::Actor::system().kind.as_str());
        if asked_by.is_some() && !closing {
            return None;
        }
        let told = StopCause::told_by(self.failure_reason.as_deref().unwrap_or_default());
        match self.status_kind.as_str() {
            "Failed" if self.limit.is_some() => Some(StopCause::Limit),
            "Failed" if told == StopCause::SignIn => Some(told),
            "Failed" | "Cancelled" if closing => Some(StopCause::Restart),
            "Failed" => Some(told),
            "Interrupted" => {
                let reason = self.interrupt_reason.as_deref().unwrap_or_default();
                Some(if reason.starts_with("PreviousRuntimeEnded") {
                    StopCause::Restart
                } else {
                    StopCause::Other
                })
            }
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub struct ReconcileReport {
    pub interrupted: Vec<OperationId>,
    pub anomalies: Vec<OperationId>,
}
