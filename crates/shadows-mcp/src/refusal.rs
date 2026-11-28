//! One job: what a tool call answers at the tool-result error layer.
//!
//! Once a tool has started, it answers a result, never a JSON-RPC error: its
//! JSON as text (the code tools' own lines, as they are), or `isError` with
//! text that begins with the stable code a client matches on
//! (`REVISION_CONFLICT: …`) and goes on to say what to do.
//! A JSON-RPC error would reach the model as an opaque failure.

use rmcp::model::{CallToolResult, ContentBlock};

use shadows_core::CoreError;
use shadows_core::ErrorCode;
use shadows_core::StartError;
use shadows_core::StorageError;

pub(super) struct Refusal {
    code: ErrorCode,
    message: String,
    findings: Vec<shadows_core::Finding>,
}

impl Refusal {
    pub(super) fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            findings: Vec::new(),
        }
    }

    /// A plan, thread or ref outside what the grant reaches.
    pub(super) fn scope(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::GrantScope, message)
    }
}

impl From<StorageError> for Refusal {
    fn from(error: StorageError) -> Self {
        CoreError::Storage(error).into()
    }
}

impl From<shadows_core::CodebaseError> for Refusal {
    fn from(error: shadows_core::CodebaseError) -> Self {
        CoreError::from(error).into()
    }
}

impl Refusal {
    fn storage(e: StorageError, code: ErrorCode) -> Self {
        match e {
            StorageError::RevisionConflict { current, summary } => Self::new(
                code,
                format!(
                    "the plan changed; current revision is {current}: {summary}. \
                     Read it with workflow_get, then rebuild your edit."
                ),
            ),
            StorageError::CommandConflict => Self::new(
                code,
                "this command id, or this draft_ref, already did something different; \
                 for a new plan call draft_prepare again",
            ),
            // A rule the request broke, not a broken database: say which, so an
            // agent fixes the request instead of asking for a restart.
            StorageError::Constraint(message) => Self::new(ErrorCode::InvalidCommand, message),
            StorageError::NotFound(what) => Self::new(code, format!("no such {what}")),
            other => {
                tracing::error!(error = %other, "mcp.storage_failed");
                Self::new(
                    ErrorCode::StorageUnavailable,
                    "the daemon could not read or write its database",
                )
            }
        }
    }
}

impl From<CoreError> for Refusal {
    /// A storage failure keeps the text written above; a service's own refusal
    /// keeps its code and text; other failures answer their code and words.
    fn from(e: CoreError) -> Self {
        let code = e.code();
        match e {
            CoreError::Refused {
                code: ErrorCode::WorkflowFrozenImmutable,
                ..
            } => Self::new(
                ErrorCode::WorkflowFrozenImmutable,
                "this plan version is approved and never changes again. \
                 Start a new version with draft_start.",
            ),
            CoreError::ValidationFailed { problems, .. } => {
                Self::new(ErrorCode::WorkflowValidationFailed, problems.join("; "))
            }
            other @ (CoreError::ReasonMissing | CoreError::Unavailable(_)) => {
                tracing::error!(error = %other, "mcp.storage_failed");
                Self::new(
                    ErrorCode::StorageUnavailable,
                    "the daemon could not read or write its database",
                )
            }
            CoreError::Storage(e) | CoreError::Start(StartError::Storage(e)) => {
                Self::storage(e, code)
            }
            CoreError::Refused {
                code: ErrorCode::GrantInvalid,
                message,
            } if message == "the grant is unknown or revoked" => Self::new(
                ErrorCode::GrantInvalid,
                "this grant was revoked while the call ran; nothing was changed",
            ),
            CoreError::Refused {
                code: ErrorCode::GrantScope,
                message,
                // One text for every grant kind: the adapter does not know which
                // kind the caller holds, so it names each kind's reach.
            } if message == "outside what the grant allows" => Self::scope(
                "outside what this grant allows: plan writes stay in the grant's own \
                    project; a Planner can read an explicitly linked project with \
                    workflow_list and workflow_get, an external connection only the \
                    project_id it called with; draft_ref starts a plan only in its \
                    own project, within the hour after draft_prepare",
            ),
            other @ CoreError::Refused {
                code: ErrorCode::ThreadBusy | ErrorCode::QueuedMessageGone,
                ..
            } => {
                tracing::error!(error = %other, "mcp.storage_failed");
                Self::new(
                    ErrorCode::StorageUnavailable,
                    "the daemon could not read or write its database",
                )
            }
            CoreError::Refused { code, message } => Self::new(code, message),
            other => Self::new(code, other.to_string()),
        }
    }
}

/// The tool result for `outcome`: its JSON, or the refusal's text.
pub(super) fn answer<T: serde::Serialize>(outcome: Result<T, Refusal>) -> CallToolResult {
    let refusal = match outcome.map(|value| serde_json::to_string(&value)) {
        Ok(Ok(json)) => return CallToolResult::success(vec![ContentBlock::text(json)]),
        Ok(Err(e)) => Refusal::from(StorageError::Json(e)),
        Err(refusal) => refusal,
    };
    refused(refusal)
}

/// `isError`, with the code a client matches on, then what to do.
fn refused(refusal: Refusal) -> CallToolResult {
    let code = serde_json::to_value(refusal.code)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    let mut result = CallToolResult::error(vec![ContentBlock::text(format!(
        "{code}: {}",
        refusal.message
    ))]);
    if !refusal.findings.is_empty() {
        result.structured_content = Some(serde_json::json!({
            "code": code,
            "message": refusal.message,
            "findings": refusal.findings,
        }));
    }
    result
}

impl From<shadows_core::ThreadsError> for Refusal {
    fn from(error: shadows_core::ThreadsError) -> Self {
        CoreError::from(error).into()
    }
}

impl From<shadows_core::GrantsError> for Refusal {
    fn from(error: shadows_core::GrantsError) -> Self {
        CoreError::from(error).into()
    }
}

impl From<shadows_core::OperationsError> for Refusal {
    fn from(error: shadows_core::OperationsError) -> Self {
        CoreError::from(error).into()
    }
}

impl From<shadows_core::HarnessError> for Refusal {
    fn from(error: shadows_core::HarnessError) -> Self {
        CoreError::from(error).into()
    }
}

impl From<shadows_core::DesignError> for Refusal {
    fn from(error: shadows_core::DesignError) -> Self {
        match error {
            shadows_core::DesignError::MapRefused(refusal) => Self {
                code: ErrorCode::MapRefused,
                message: refusal.to_string(),
                findings: refusal.findings,
            },
            other => CoreError::from(other).into(),
        }
    }
}

impl From<shadows_core::PlansError> for Refusal {
    fn from(error: shadows_core::PlansError) -> Self {
        match error {
            shadows_core::PlansError::Design(error) => error.into(),
            other => CoreError::from(other).into(),
        }
    }
}

impl From<shadows_core::TurnsError> for Refusal {
    fn from(error: shadows_core::TurnsError) -> Self {
        CoreError::from(error).into()
    }
}

impl From<shadows_core::ProjectLifecycleError> for Refusal {
    fn from(error: shadows_core::ProjectLifecycleError) -> Self {
        CoreError::from(error).into()
    }
}

/// A run's refusal keeps Runs' own code at the start of its text, so the
/// executor reads which rule refused it and what to do.
impl From<shadows_core::RunsError> for Refusal {
    fn from(error: shadows_core::RunsError) -> Self {
        use shadows_core::RunsError;
        match error {
            RunsError::Storage(error) => error.into(),
            RunsError::Grants(error) => error.into(),
            RunsError::Code(error) => error.into(),
            RunsError::CommandConflict => Self::new(
                ErrorCode::CommandConflict,
                "the command id was used for another request",
            ),
            RunsError::NotFound => Self::scope(
                "not found: no such plan version or task in this project, or no running \
                 attempt holds this grant's task",
            ),
            other => Self::new(
                ErrorCode::InvalidCommand,
                format!("{}: {other}", other.code()),
            ),
        }
    }
}

/// The state answers its inner owner's refusal; an unknown part is the request's.
impl From<shadows_core::ProjectStateError> for Refusal {
    fn from(error: shadows_core::ProjectStateError) -> Self {
        use shadows_core::ProjectStateError;
        match error {
            ProjectStateError::UnknownPart(message) => {
                Self::new(ErrorCode::InvalidCommand, message)
            }
            ProjectStateError::Design(error) => error.into(),
            ProjectStateError::Plans(error) => error.into(),
            ProjectStateError::Runs(error) => error.into(),
            other
            @ (ProjectStateError::CodeRecord(_) | ProjectStateError::ConflictingSelectors) => {
                CoreError::from(other).into()
            }
        }
    }
}

/// A bad topic is the request's; Design's refusal is its own; storage is storage.
impl From<shadows_core::CodeRecordError> for Refusal {
    fn from(error: shadows_core::CodeRecordError) -> Self {
        use shadows_core::CodeRecordError;
        match error {
            CodeRecordError::InvalidTopic(message) => Self::new(ErrorCode::InvalidCommand, message),
            CodeRecordError::Design(error) => error.into(),
            other @ CodeRecordError::Storage(_) => CoreError::from(other).into(),
        }
    }
}

impl From<shadows_core::EventsError> for Refusal {
    fn from(error: shadows_core::EventsError) -> Self {
        CoreError::from(error).into()
    }
}

#[cfg(test)]
mod mapping_tests {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../shadows-http/src/failure/cases.rs"
    ));

    #[test]
    fn map_refusal_carries_structured_findings() {
        let error = shadows_core::DesignError::MapRefused(shadows_core::MapRefusal {
            findings: vec![shadows_core::Finding {
                code: "unknown_rule",
                path: "parts[0].content.contract.rules[0]".into(),
                message: "unknown rule".into(),
                allowed: vec!["S1".into()],
            }],
        });
        let result = super::refused(error.into());
        assert_eq!(
            result.structured_content.unwrap(),
            serde_json::json!({
                "code": "MAP_REFUSED",
                "message": "unknown_rule: unknown rule",
                "findings": [{
                    "code": "unknown_rule",
                    "path": "parts[0].content.contract.rules[0]",
                    "message": "unknown rule",
                    "allowed": ["S1"],
                }],
            })
        );
    }

    #[test]
    fn element_refusals_keep_their_code_and_message() {
        use shadows_core::DesignError;

        for (error, code, message) in [
            (
                DesignError::InvalidElement("a table needs a database part".into()),
                "INVALID_ELEMENT",
                "a table needs a database part",
            ),
            (
                DesignError::ElementStale("E1 is at revision 2, not 1".into()),
                "ELEMENT_STALE",
                "E1 is at revision 2, not 1",
            ),
        ] {
            let result = serde_json::to_value(super::refused(error.into())).unwrap();
            assert_eq!(result["isError"], true);
            assert_eq!(result["content"][0]["text"], format!("{code}: {message}"));
        }
    }

    #[test]
    fn every_core_error_keeps_its_mcp_mapping() {
        assert_eq!(Case::all().len(), 68);
        for case in Case::all() {
            let name = format!("{:?}", case.error);
            assert_eq!(case.error.code(), case.code, "{name}");
            let refusal = super::Refusal::from(case.error);
            assert_eq!(refusal.code, case.mcp_code, "{name}");
            assert_eq!(refusal.message, case.mcp, "{name}");
            let code = serde_json::to_value(case.mcp_code).unwrap();
            let result = serde_json::to_value(super::refused(refusal)).unwrap();
            assert_eq!(result["isError"], true, "{name}");
            assert_eq!(
                result["content"][0]["text"],
                format!("{}: {}", code.as_str().unwrap(), case.mcp),
                "{name}"
            );
            let _ = (case.code, case.status, case.http_code, case.http);
        }
    }
}
