//! Adapter transport initialization and stderr draining.
use super::mapping::Mapping;
use super::permissions::Permissions;
use super::{AcpError, Connection, PermissionPolicy, PromptCapabilities};
use crate::events::{HarnessEvent, TurnUsage};
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
    ClientCapabilities, InitializeRequest, PermissionOptionKind, RequestPermissionOutcome,
    RequestPermissionRequest, RequestPermissionResponse, SelectedPermissionOutcome,
    SessionNotification, SessionUpdate,
};
use agent_client_protocol::{Agent, ByteStreams, Client, UntypedMessage, v1::ConnectionTo};
use serde_json::Value;
use shadows_process::{ChildErr, ProcessHandle};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

impl Connection {
    pub fn is_closed(&self) -> bool {
        self.cx.is_incoming_closed()
    }
    /// `events` receives what the adapter reports, called inside the
    /// connection's dispatch loop in the order the adapter sent it: an update
    /// sent before the answer to a request has been handed over before that
    /// answer is. A task between the two would break that, and a turn could
    /// end before its last update arrived.
    pub async fn open(
        handle: &mut ProcessHandle,
        policy: PermissionPolicy,
        events: impl Fn(HarnessEvent) + Clone + Send + Sync + 'static,
    ) -> Result<Self, AcpError> {
        let (stdin, stdout, stderr) = handle.take_stdio().ok_or(AcpError::Closed)?;
        forward_stderr(stderr);
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
        let permissions = Permissions::new(events.clone());
        let dispatch_permissions = permissions.clone();
        let notify = events.clone();
        let costs = crate::usage::Costs::default();
        let dispatch_costs = costs.clone();
        tokio::spawn(async move {
            let _ = Client
                .v1()
                .on_receive_notification(
                    async move |raw: UntypedMessage, _cx| {
                        dispatch_notification(&notify, &dispatch_costs, raw);
                        Ok(())
                    },
                    agent_client_protocol::on_receive_notification!(),
                )
                .on_receive_request(
                    async move |r: RequestPermissionRequest, responder, _cx| {
                        if policy == PermissionPolicy::Ask {
                            dispatch_permissions.hold(r, responder);
                            return Ok(());
                        }
                        events(HarnessEvent::PermissionRefused {
                            title: r.tool_call.fields.title.clone().unwrap_or_default(),
                            request: None,
                            reason: None,
                        });
                        let choice = r
                            .options
                            .iter()
                            .find(|o| matches!(o.kind, PermissionOptionKind::RejectOnce))
                            .or_else(|| {
                                r.options
                                    .iter()
                                    .find(|o| matches!(o.kind, PermissionOptionKind::RejectAlways))
                            });
                        let outcome = match choice {
                            Some(o) => RequestPermissionOutcome::Selected(
                                SelectedPermissionOutcome::new(o.option_id.clone()),
                            ),
                            None => RequestPermissionOutcome::Cancelled,
                        };
                        responder.respond(RequestPermissionResponse::new(outcome))
                    },
                    agent_client_protocol::on_receive_request!(),
                )
                .connect_with(
                    ByteStreams::new(stdin.compat_write(), stdout.compat()),
                    |cx: ConnectionTo<Agent>| async move {
                        let _ = ready_tx.send(cx);
                        std::future::pending::<()>().await;
                        #[allow(unreachable_code)]
                        Ok(())
                    },
                )
                .await;
        });
        let cx = ready_rx.await.map_err(|_| AcpError::Closed)?;
        let request =
            InitializeRequest::new(ProtocolVersion::V1).client_capabilities(capabilities());
        let answer = cx
            .send_request(request)
            .block_task()
            .await
            .map_err(AcpError::from_rpc)?;
        let value = serde_json::to_value(answer).map_err(|e| AcpError::Rpc(e.to_string()))?;
        let image = value
            .pointer("/agentCapabilities/promptCapabilities/image")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let capabilities = PromptCapabilities {
            image,
            image_reason: (!image).then(|| "The harness does not support image prompts".into()),
        };
        Ok(Self {
            cx,
            costs,
            capabilities,
            permissions,
        })
    }
}

/// Reads every notification untyped, because ACP's typed `SessionUpdate`
/// refuses the adapter's `async_task_*` kinds: an update that does not decode
/// typed goes to `Mapping::forward_raw`, so one unknown kind drops only itself.
pub(super) fn dispatch_notification(
    notify: &impl Fn(HarnessEvent),
    costs: &crate::usage::Costs,
    raw: UntypedMessage,
) {
    if raw.method == "_claude/sdkMessage" {
        if let Some(spent) = raw.params.pointer("/message/usage").and_then(spent) {
            notify(HarnessEvent::Spent(spent));
        }
        return;
    }
    if raw.method != "session/update" {
        return;
    }
    let Ok(n) = serde_json::from_value::<SessionNotification>(raw.params.clone()) else {
        if let Some(update) = raw.params.get("update") {
            Mapping::forward_raw(notify, update.clone());
        }
        return;
    };
    if let SessionUpdate::UsageUpdate(u) = &n.update {
        let value = serde_json::to_value(&u.cost).unwrap_or(Value::Null);
        costs.record(
            &n.session_id.to_string(),
            serde_json::from_value(value).ok(),
        );
    }
    Mapping::forward(notify, n.update);
}

/// The counters of a Claude Code result, as the API names them.
fn spent(usage: &Value) -> Option<TurnUsage> {
    let count = |name: &str| usage.get(name).and_then(Value::as_u64);
    let (input_tokens, output_tokens) = (count("input_tokens")?, count("output_tokens")?);
    let cached_read_tokens = count("cache_read_input_tokens").unwrap_or(0);
    let cached_write_tokens = count("cache_creation_input_tokens").unwrap_or(0);
    Some(TurnUsage {
        input_tokens,
        output_tokens,
        cached_read_tokens,
        cached_write_tokens,
        total_tokens: input_tokens + output_tokens + cached_read_tokens + cached_write_tokens,
        cost: None,
    })
}

impl AcpError {
    pub(super) fn from_rpc(error: agent_client_protocol::Error) -> AcpError {
        if agent_client_protocol::is_incoming_transport_closed(&error) {
            return AcpError::Closed;
        }
        let value = serde_json::to_value(&error).unwrap_or(Value::Null);
        let message = value
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let said = value
            .pointer("/data/details")
            .and_then(Value::as_str)
            .unwrap_or(message);
        // Told by the adapter's code only: the words change with the CLI's language and version.
        if value.pointer("/data/errorKind").and_then(Value::as_str) == Some("rate_limit") {
            AcpError::UsageLimit(said.to_string())
        } else if value.pointer("/data/details").is_some_and(Value::is_string) || !said.is_empty() {
            AcpError::Rpc(said.to_string())
        } else {
            AcpError::Closed
        }
    }

    /// A `session/resume` of `session` answered "Resource not found" (-32002):
    /// the adapter has no stored conversation under that id any more (Claude
    /// Code deletes old transcripts). Any other failure is `from_rpc`'s.
    pub(super) fn from_resume(error: agent_client_protocol::Error, session: &str) -> AcpError {
        const RESOURCE_NOT_FOUND: i64 = -32002;
        let value = serde_json::to_value(&error).unwrap_or(Value::Null);
        if value.get("code").and_then(Value::as_i64) == Some(RESOURCE_NOT_FOUND) {
            AcpError::SessionNotFound(session.to_owned())
        } else {
            AcpError::from_rpc(error)
        }
    }
}

fn forward_stderr(stderr: ChildErr) {
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            tracing::debug!(target: "harness.stderr", bytes = line.len());
        }
    });
}

/// The client capabilities `initialize` advertises: the Claude adapter's
/// `recommendedValue` extension, under which it offers no effort or model
/// `default` and starts each model's effort at a level it reports, and
/// `asyncTasks`, under which it reports background tasks and stops one on request.
pub(super) fn capabilities() -> ClientCapabilities {
    let air = serde_json::json!({
        "jetbrains": { "air": { "version": 1, "capabilities": ["recommendedValue", "asyncTasks"] } }
    });
    let mut caps = ClientCapabilities::default();
    caps.meta = air.as_object().cloned();
    caps
}
