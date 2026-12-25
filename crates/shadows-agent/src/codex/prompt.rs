//! Bind streamed events to the acknowledged native turn.
use std::collections::HashSet;
use std::sync::Mutex;

use serde_json::{Value, json};
use tokio::sync::{oneshot, watch};

use super::{Connection, mapping};
use crate::connection::{
    ConnectionError, PromptBlock, PromptCapabilities, Prompted, Steer, TurnEnd,
};
use crate::events::HarnessEvent;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[tokio::test]
    async fn two_turns_with_a_repeat_at_their_edge_agree() {
        live_and_transcript_agree(&[&[19, 19], &[19, 38]], &[1, 1]).await;
    }

    #[tokio::test]
    async fn the_live_mapping_and_the_reader_agree() {
        live_and_transcript_agree(&[&[19, 19, 38]], &[2]).await;
    }

    #[tokio::test]
    async fn a_usage_limit_failure_is_a_usage_limit() {
        let ended = async |info: Value| {
            let prompts = Prompts::new(|_| {});
            let (_lease, end) = prompts.begin("session", "model").unwrap();
            prompts.bind("turn-1".into());
            prompts.notification(
                "turn/completed",
                json!({"threadId":"session", "turn":{"id":"turn-1", "status":"failed",
                    "error":{"message":"You've hit your usage limit.", "codexErrorInfo":info}}}),
            );
            end.await.unwrap().end
        };
        let said = "You've hit your usage limit.";
        assert!(matches!(
            ended(json!("usageLimitExceeded")).await,
            Err(ConnectionError::UsageLimit(words)) if words == said
        ));
        for info in [json!("rateLimitExceeded"), Value::Null] {
            let end = ended(info).await.unwrap();
            assert_eq!(end, TurnEnd::Refused(said.into()));
            assert!(!crate::SignedOut::is_told_in(said));
        }
        // Codex's words for a lost sign-in vary; its code marks the reason.
        let TurnEnd::Refused(reason) = ended(json!("unauthorized")).await.unwrap() else {
            panic!("an unauthorized turn is refused");
        };
        assert!(crate::SignedOut::is_told_in(&reason) && reason.ends_with(said));
    }

    async fn live_and_transcript_agree(totals: &[&[u64]], counts: &[u64]) {
        const EPOCH: i128 = 1_767_225_600_000_000_000;
        const SECOND: i128 = 1_000_000_000;
        let home =
            std::env::temp_dir().join(format!("shadows-codex-tally-{}", uuid::Uuid::new_v4()));
        let folder = home.join("sessions/2026/01/01");
        fs::create_dir_all(&folder).unwrap();
        let mut lines = Vec::new();
        let prompts = Prompts::new(|_| {});
        let mut live = Vec::new();
        for (index, totals) in totals.iter().enumerate() {
            let (lease, end) = prompts.begin("session", "model").unwrap();
            let turn = format!("turn-{index}");
            prompts.bind(turn.clone());
            for (offset, total) in totals.iter().enumerate() {
                let second = index * 10 + offset + 1;
                lines.push(
                    json!({
                        "timestamp": format!("2026-01-01T00:00:{second:02}Z"), "type":"event_msg",
                        "payload":{"type":"token_count","rate_limits":second,"info":{
                            "total_token_usage":{"total_tokens":total},
                            "last_token_usage":{
                                "input_tokens":15,"output_tokens":4,"cached_input_tokens":9
                            }
                        }}
                    })
                    .to_string(),
                );
                prompts.notification(
                    "thread/tokenUsage/updated",
                    json!({
                        "threadId":"session","turnId":turn,"tokenUsage":{
                            "last":{"inputTokens":15,"outputTokens":4,
                                    "cachedInputTokens":9,"totalTokens":19},
                            "total":{"totalTokens":total}
                        }
                    }),
                );
            }
            prompts.notification(
                "turn/completed",
                json!({
                    "threadId":"session", "turn":{"id":turn,"status":"completed"}
                }),
            );
            live.push(end.await.unwrap().usage.unwrap());
            drop(lease);
        }
        fs::write(folder.join("rollout-session.jsonl"), lines.join("\n")).unwrap();
        let file = crate::Transcript::codex(&home, "session").unwrap();
        let comparisons: Vec<_> = live
            .into_iter()
            .zip(counts)
            .enumerate()
            .map(|(index, (native, requests))| {
                let from = EPOCH + index as i128 * 10 * SECOND;
                (
                    native,
                    requests,
                    file.spent(from, Some(from + 10 * SECOND)).tokens,
                )
            })
            .collect();
        fs::remove_dir_all(&home).unwrap();
        for (native, requests, read) in comparisons {
            let read = read.unwrap();
            assert_eq!(native.input_tokens, 6 * requests);
            assert_eq!(native.output_tokens, 4 * requests);
            assert_eq!(native.total_tokens, 19 * requests);
            assert_eq!(native.input_tokens, read.input);
            assert_eq!(native.output_tokens, read.output);
            assert_eq!(native.cached_read_tokens, read.cache_read);
            assert_eq!(native.cached_write_tokens, read.cache_write);
        }
    }
}

#[derive(Clone)]
enum Phase {
    Starting,
    Running(String),
    Ended,
}

struct Active {
    thread: String,
    model: String,
    turn: Option<String>,
    buffered: Vec<(String, Value)>,
    streamed: HashSet<String>,
    tokens: mapping::TurnTokens,
    phase: watch::Sender<Phase>,
    end: Option<oneshot::Sender<Prompted>>,
}

impl Active {
    fn finish(&mut self, end: Result<TurnEnd, ConnectionError>) {
        self.phase.send_replace(Phase::Ended);
        let usage = self.tokens.take();
        if let Some(reply) = self.end.take() {
            let _ = reply.send(Prompted { end, usage });
        }
    }

    fn dispatch(
        &mut self,
        method: &str,
        params: &Value,
        limits: Option<&Value>,
        emit: &impl Fn(HarnessEvent),
    ) {
        let id = if method == "turn/completed" {
            params.pointer("/turn/id")
        } else {
            params.get("turnId")
        }
        .and_then(Value::as_str);
        if self.end.is_none() || id != self.turn.as_deref() {
            return;
        }
        let outcome = match method {
            "turn/completed" => {
                let end = match params.pointer("/turn/status").and_then(Value::as_str) {
                    Some("completed") => Ok(TurnEnd::Ended),
                    Some("interrupted") => Ok(TurnEnd::Cancelled),
                    Some("failed") => {
                        let reason = params
                            .pointer("/turn/error/message")
                            .and_then(Value::as_str)
                            .map(mapping::public_message)
                            .filter(|reason| !reason.is_empty())
                            .unwrap_or_else(|| "Codex turn failed".into());
                        let info = params.pointer("/turn/error/codexErrorInfo");
                        match info.and_then(Value::as_str) {
                            Some("usageLimitExceeded") => Err(ConnectionError::UsageLimit(reason)),
                            Some("unauthorized") => {
                                Ok(TurnEnd::Refused(crate::SignedOut::reason(&reason)))
                            }
                            _ => Ok(TurnEnd::Refused(reason)),
                        }
                    }
                    _ => Err(ConnectionError::Protocol("invalid Codex terminal status")),
                };
                self.finish(end);
                return;
            }
            "thread/tokenUsage/updated" => self.tokens.update(params).map(|()| {
                if let Some(report) = self.tokens.report(&self.model, limits) {
                    emit(report);
                }
            }),
            _ => mapping::event(method, params, &mut self.streamed, emit),
        };
        if let Err(error) = outcome {
            self.finish(Err(error));
        }
    }
}

#[derive(Default)]
struct State {
    active: Option<Active>,
    closed: Option<ConnectionError>,
    last_total: Option<u64>,
    /// The account's latest windows, carried by every usage report.
    limits: Option<Value>,
}

pub(super) struct Prompts {
    state: Mutex<State>,
    emit: Box<dyn Fn(HarnessEvent) + Send + Sync>,
}

struct Lease<'a>(&'a Prompts);

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        let mut state = self.0.state.lock().unwrap();
        if let Some(mut active) = state.active.take() {
            state.last_total = active.tokens.last_total();
            active.finish(Err(ConnectionError::Closed));
        }
    }
}

impl Prompts {
    pub(super) fn new(emit: impl Fn(HarnessEvent) + Send + Sync + 'static) -> Self {
        Self {
            state: Mutex::default(),
            emit: Box::new(emit),
        }
    }

    fn begin(
        &self,
        thread: &str,
        model: &str,
    ) -> Result<(Lease<'_>, oneshot::Receiver<Prompted>), ConnectionError> {
        let mut state = self.state.lock().unwrap();
        if let Some(error) = &state.closed {
            return Err(error.clone());
        }
        if state.active.is_some() {
            return Err(ConnectionError::Rpc(
                "Codex already has an active turn".into(),
            ));
        }
        let (send, receive) = oneshot::channel();
        state.active = Some(Active {
            thread: thread.into(),
            model: model.into(),
            turn: None,
            buffered: Vec::new(),
            streamed: HashSet::new(),
            tokens: mapping::TurnTokens::from_total(state.last_total),
            phase: watch::channel(Phase::Starting).0,
            end: Some(send),
        });
        Ok((Lease(self), receive))
    }

    fn bind(&self, id: String) {
        let mut state = self.state.lock().unwrap();
        let State {
            active,
            closed,
            limits,
            ..
        } = &mut *state;
        let Some(active) = active.as_mut() else {
            return;
        };
        active.turn = Some(id.clone());
        active.phase.send_replace(Phase::Running(id));
        for (method, params) in std::mem::take(&mut active.buffered) {
            active.dispatch(&method, &params, limits.as_ref(), &self.emit);
        }
        if let Some(error) = closed.clone() {
            active.finish(Err(error));
        }
    }

    /// Keeps the account's windows when Codex reports readable ones; a turn
    /// with a context figure reports them at once.
    pub(super) fn record_limits(&self, snapshot: &Value) {
        let Some(limits) = mapping::limits(snapshot) else {
            return;
        };
        let mut state = self.state.lock().unwrap();
        let report = state
            .active
            .as_ref()
            .filter(|active| active.turn.is_some() && active.end.is_some())
            .and_then(|active| active.tokens.report(&active.model, Some(&limits)));
        state.limits = Some(limits);
        if let Some(report) = report {
            (self.emit)(report);
        }
    }

    /// The opening's read, which can answer after a newer update: it only
    /// fills windows that are still unknown.
    pub(super) fn first_limits(&self, snapshot: &Value) {
        if self.state.lock().unwrap().limits.is_none() {
            self.record_limits(snapshot);
        }
    }

    pub(super) fn notification(&self, method: &str, params: Value) {
        match method {
            "shadows/permissionRefused" => {
                (self.emit)(HarnessEvent::PermissionRefused {
                    title: "Codex permission request".into(),
                    request: None,
                    reason: Some("Refused by Shadows".into()),
                });
                return;
            }
            "account/rateLimits/updated" => return self.record_limits(&params["rateLimits"]),
            "item/started"
            | "item/completed"
            | "item/agentMessage/delta"
            | "thread/tokenUsage/updated"
            | "turn/completed" => {}
            _ => return,
        }
        let mut state = self.state.lock().unwrap();
        let State { active, limits, .. } = &mut *state;
        let Some(active) = active.as_mut() else {
            return;
        };
        if params["threadId"].as_str() != Some(active.thread.as_str()) {
            return;
        }
        if active.turn.is_some() {
            active.dispatch(method, &params, limits.as_ref(), &self.emit);
        } else {
            active.buffered.push((method.into(), params));
        }
    }

    pub(super) fn close(&self, error: ConnectionError) {
        let mut state = self.state.lock().unwrap();
        state.closed = Some(error.clone());
        if let Some(active) = state.active.as_mut()
            && active.turn.is_some()
        {
            active.finish(Err(error));
        }
    }

    fn running(&self, thread: &str) -> Option<watch::Receiver<Phase>> {
        self.state
            .lock()
            .unwrap()
            .active
            .as_ref()
            .filter(|active| active.thread == thread)
            .map(|active| active.phase.subscribe())
    }
}

/// The acknowledged turn behind `phase`, once its start has been answered.
async fn acknowledged(mut phase: watch::Receiver<Phase>) -> Option<String> {
    let phase = phase
        .wait_for(|phase| !matches!(phase, Phase::Starting))
        .await
        .ok()?;
    match &*phase {
        Phase::Running(id) => Some(id.clone()),
        _ => None,
    }
}

impl Connection {
    pub fn prompt_capabilities(&self) -> PromptCapabilities {
        PromptCapabilities {
            image: true,
            image_reason: None,
        }
    }

    fn input(blocks: &[PromptBlock]) -> Result<Vec<Value>, ConnectionError> {
        use base64::Engine as _;
        blocks
            .iter()
            .map(|block| match block {
                PromptBlock::Text(text) => {
                    Ok(json!({"type":"text","text":text,"text_elements":[]}))
                }
                PromptBlock::Image(image) => {
                    let data = base64::engine::general_purpose::STANDARD.encode(&image.bytes);
                    let url = format!("data:{};base64,{data}", image.media_type);
                    Ok(json!({"type":"image","url":url}))
                }
            })
            .collect()
    }

    pub async fn prompt_blocks(&self, thread: &str, blocks: &[PromptBlock]) -> Prompted {
        let prompted = self.run_prompt(thread, blocks).await;
        prompted.unwrap_or_else(Prompted::from)
    }

    /// An error of its own is a prompt that never started, or was never answered for.
    async fn run_prompt(
        &self,
        thread: &str,
        blocks: &[PromptBlock],
    ) -> Result<Prompted, ConnectionError> {
        let settings = self.settings(thread)?;
        let input = Self::input(blocks)?;
        let (_lease, end) = self.prompts.begin(thread, &settings.model)?;
        let policy = super::session::Policy::of(&settings.mode)
            .ok_or(ConnectionError::Protocol("unknown Codex mode"))?;
        let mut params = json!({
            "threadId":thread, "input":input, "model":settings.model, "effort":settings.effort
        });
        if let (Value::Object(params), Value::Object(mode)) = (&mut params, policy.turn_params()) {
            params.extend(mode);
        }
        let started: Value = self.rpc.request("turn/start", params).await?;
        let id = started.pointer("/turn/id").and_then(Value::as_str).ok_or(
            ConnectionError::Protocol("Codex did not acknowledge a turn ID"),
        )?;
        self.prompts.bind(id.into());
        let answer = end.await.map_err(|_| ConnectionError::Closed)?;
        // A request still held belongs to the turn that ended: it is refused, not left.
        {
            let _guard = self.permissions.settlement.lock().await;
            let reason = if answer.end.is_err() {
                "closed"
            } else {
                "ended"
            };
            self.permissions.refuse_session(thread, reason);
        }
        Ok(answer)
    }

    /// Adds the person's message to the running turn, which then answers for
    /// it. With no turn running nothing is started.
    pub async fn steer_blocks(
        &self,
        thread: &str,
        blocks: &[PromptBlock],
    ) -> Result<Steer, ConnectionError> {
        let input = Self::input(blocks)?;
        let Some(phase) = self.prompts.running(thread) else {
            return Ok(Steer::PromptRequired);
        };
        let Some(turn) = acknowledged(phase).await else {
            return Ok(Steer::PromptRequired);
        };
        let _: Value = self
            .rpc
            .request(
                "turn/steer",
                json!({"threadId": thread, "expectedTurnId": turn, "input": input}),
            )
            .await?;
        Ok(Steer::Injected)
    }

    pub fn cancel(&self, thread: &str) {
        let Some(phase) = self.prompts.running(thread) else {
            return;
        };
        let rpc = self.rpc.clone();
        let thread = thread.to_owned();
        tokio::spawn(async move {
            let Some(id) = acknowledged(phase).await else {
                return;
            };
            let _ = rpc
                .request::<Value>(
                    "turn/interrupt",
                    json!({
                        "threadId":thread, "turnId":id
                    }),
                )
                .await;
        });
    }
}
