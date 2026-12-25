//! One job: one turn: the model answers, its tools run, and it answers again until it is done.
use crate::model::{Ask, Brain};
use crate::prompt;
use crate::session::History;
use crate::tools::{Leave, Toolbox};
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    ContentBlock, ContentChunk, PermissionOption, PermissionOptionKind, RequestPermissionOutcome,
    RequestPermissionRequest, SessionNotification, SessionUpdate, StopReason, TextContent,
    ToolCall, ToolCallUpdate, ToolKind, UsageUpdate,
};
use agent_client_protocol::{Client, Error};
use anthropic::types::beta::messages::{
    BetaContentBlock, BetaContentBlockParam, BetaMessage, BetaMessageContentParam,
    BetaMessageParam, BetaStopReason, BetaTextBlockParam, BetaToolUseBlock,
};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

/// The most times a turn goes back to the model, so one that goes in circles ends.
const ROUNDS: usize = 80;
/// How full the conversation may be, in hundredths, before it is summed up.
const FULL: u64 = 75;

const SUM_UP: &str = "[Shadows] This conversation is about to be cut to fit. Write what you \
    need to go on from it: who the person is and how they want to be spoken to, what was asked \
    and decided and why, what is still open, what you were doing, and the names, ids and links \
    that matter. Leave out what can be looked up again. Write only that.";

/// What a person chose for a conversation.
#[derive(Clone)]
pub(crate) struct Settings {
    pub(crate) model: String,
    pub(crate) effort: String,
    pub(crate) mode: String,
}

pub(crate) struct Session {
    pub(crate) id: String,
    pub(crate) system: String,
    pub(crate) tools: Toolbox,
    pub(crate) settings: Mutex<Settings>,
    /// Held through a turn, so there is one at a time.
    pub(crate) history: tokio::sync::Mutex<History>,
    /// Tools the person allowed for the rest of this conversation.
    pub(crate) always: Mutex<HashSet<String>>,
    pub(crate) cancel: watch::Sender<bool>,
    /// What the person says while a turn runs; `None` when none does.
    pub(crate) steer: Mutex<Option<Vec<BetaContentBlockParam>>>,
}

/// What a turn used, added up over its rounds.
#[derive(Default, Clone, Copy)]
pub(crate) struct Used {
    input: u64,
    output: u64,
    read: u64,
    written: u64,
}

impl Used {
    fn add(&mut self, message: &BetaMessage) -> u64 {
        let count = |n: Option<i64>| u64::try_from(n.unwrap_or(0)).unwrap_or(0);
        let usage = &message.usage;
        let input = count(Some(usage.input_tokens));
        let output = count(Some(usage.output_tokens));
        let read = count(usage.cache_read_input_tokens);
        let written = count(usage.cache_creation_input_tokens);
        self.input += input;
        self.output += output;
        self.read += read;
        self.written += written;
        input + output + read + written
    }

    /// As ACP words it.
    pub(crate) fn wire(self) -> Value {
        json!({
            "inputTokens": self.input, "outputTokens": self.output,
            "cachedReadTokens": self.read, "cachedWriteTokens": self.written,
            "totalTokens": self.input + self.output + self.read + self.written,
        })
    }
}

pub(crate) struct Turn {
    pub(crate) session: Arc<Session>,
    pub(crate) brain: Arc<Brain>,
    pub(crate) cx: ConnectionTo<Client>,
}

enum Round {
    Answered(Box<BetaMessage>),
    Cancelled,
}

impl Turn {
    pub(crate) async fn run(
        &self,
        said: Vec<BetaContentBlockParam>,
    ) -> Result<(StopReason, Used), Error> {
        let mut history = self.session.history.lock().await;
        self.session.cancel.send_replace(false);
        *self.steer() = Some(vec![]);
        let mut used = Used::default();
        let ended = self.rounds(&mut history, said, &mut used).await;
        // What came after the last look belongs to the next turn, which the answer to the
        // steering already refused to promise.
        *self.steer() = None;
        ended.map(|stop| (stop, used))
    }

    fn steer(&self) -> std::sync::MutexGuard<'_, Option<Vec<BetaContentBlockParam>>> {
        self.session.steer.lock().expect("steer")
    }

    fn settings(&self) -> Settings {
        self.session.settings.lock().expect("settings").clone()
    }

    async fn rounds(
        &self,
        history: &mut History,
        said: Vec<BetaContentBlockParam>,
        used: &mut Used,
    ) -> Result<StopReason, Error> {
        let mut said = said;
        said.push(BetaTextBlockParam::new(prompt::now()).into());
        history.push(BetaMessageParam::user(said)).map_err(disk)?;
        for round in 0..ROUNDS {
            let answered = self.ask(history).await;
            let message = match answered {
                Ok(Round::Answered(message)) => *message,
                Ok(Round::Cancelled) => return Ok(StopReason::Cancelled),
                Err(reason) => {
                    if round == 0 {
                        history.unsay().map_err(disk)?;
                    }
                    return Err(refused(reason));
                }
            };
            let held = used.add(&message);
            self.show_usage(held)?;
            let stop = message.stop_reason.clone();
            // Only a reply that stopped to use tools holds whole calls.
            let calls: Vec<BetaToolUseBlock> = match stop {
                Some(BetaStopReason::ToolUse) => message.tool_uses().cloned().collect(),
                _ => vec![],
            };
            self.show_web(&message.content)?;
            if !message.content.is_empty() {
                history.push(message).map_err(disk)?;
            }
            let end = match stop {
                Some(BetaStopReason::ToolUse) if !calls.is_empty() => {
                    let mut results = self.run_tools(&calls).await?;
                    if *self.session.cancel.borrow() {
                        history
                            .push(BetaMessageParam::user(results))
                            .map_err(disk)?;
                        return Ok(StopReason::Cancelled);
                    }
                    results.append(&mut self.heard(false));
                    history
                        .push(BetaMessageParam::user(results))
                        .map_err(disk)?;
                    self.make_room(history, held, used).await?;
                    continue;
                }
                // The provider paused its own work; it goes on from the same place.
                Some(BetaStopReason::PauseTurn) => continue,
                Some(BetaStopReason::MaxTokens) => {
                    // A call cut in the middle never runs.
                    let why = "This call was cut off and did not run.";
                    history.answer_open_calls(why).map_err(disk)?;
                    StopReason::MaxTokens
                }
                Some(BetaStopReason::Refusal) => StopReason::Refusal,
                _ => StopReason::EndTurn,
            };
            let more = self.heard(true);
            if more.is_empty() {
                self.make_room(history, held, used).await?;
                return Ok(end);
            }
            history.push(BetaMessageParam::user(more)).map_err(disk)?;
        }
        Ok(StopReason::MaxTurnRequests)
    }

    /// What the person said meanwhile. `last` closes the turn to more when there is nothing,
    /// in one step, so nothing said is lost between the two.
    fn heard(&self, last: bool) -> Vec<BetaContentBlockParam> {
        let mut steer = self.steer();
        let heard = steer.as_mut().map(std::mem::take).unwrap_or_default();
        if last && heard.is_empty() {
            *steer = None;
        }
        heard
    }

    async fn ask(&self, history: &mut History) -> Result<Round, String> {
        let settings = self.settings();
        let id = uuid::Uuid::new_v4().to_string();
        let shown = Mutex::new(String::new());
        let answer = self.brain.answer(
            Ask {
                model: &settings.model,
                effort: Some(&settings.effort),
                system: &self.session.system,
                tools: self.session.tools.offered(),
                messages: history.messages().to_vec(),
            },
            |piece| {
                shown.lock().expect("shown").push_str(piece);
                let text = ContentBlock::Text(TextContent::new(piece));
                let chunk = ContentChunk::new(text).message_id(id.as_str());
                let _ = self.update(SessionUpdate::AgentMessageChunk(chunk));
            },
        );
        let answered = tokio::select! {
            answered = answer => Some(answered),
            () = self.cancelled() => None,
        };
        match answered {
            Some(answered) => answered.map(|message| Round::Answered(Box::new(message))),
            None => {
                // The person saw these words, so the conversation holds them.
                let shown = shown.into_inner().expect("shown");
                if !shown.trim().is_empty() {
                    let partly = json!({"role": "assistant", "content": [
                        {"type": "text", "text": format!("{} [stopped here]", shown.trim_end())}
                    ]});
                    let kept = history.push(BetaMessageParam::from_raw(partly));
                    kept.map_err(|error| error.to_string())?;
                }
                Ok(Round::Cancelled)
            }
        }
    }

    async fn cancelled(&self) {
        let mut cancel = self.session.cancel.subscribe();
        if cancel.wait_for(|cancel| *cancel).await.is_err() {
            std::future::pending::<()>().await;
        }
    }

    async fn run_tools(
        &self,
        calls: &[BetaToolUseBlock],
    ) -> Result<Vec<BetaContentBlockParam>, Error> {
        let results = futures_util::future::join_all(calls.iter().map(|call| self.run_tool(call)));
        results.await.into_iter().collect()
    }

    async fn run_tool(&self, call: &BetaToolUseBlock) -> Result<BetaContentBlockParam, Error> {
        let input = &call.input;
        let (title, kind) = self.session.tools.describe(&call.name, input);
        self.show_call(&call.id, &call.name, &title, kind, input)?;
        let answered = tokio::select! {
            answered = self.allowed_call(call, &title, input) => answered?,
            () = self.cancelled() => Err("The person stopped this."),
        };
        let answer = match answered {
            Ok(answer) => answer,
            Err(refusal) => {
                self.show_result(&call.id, "failed", refusal)?;
                return Ok(call.error_result(refusal).into());
            }
        };
        let status = if answer.failed { "failed" } else { "completed" };
        self.show_result(&call.id, status, &answer.text)?;
        let mut parts = vec![json!({"type": "text", "text": match answer.text.as_str() {
            "" if answer.images.is_empty() => "(nothing)",
            "" => "(a picture)",
            text => text,
        }})];
        for (media_type, data) in &answer.images {
            parts.push(json!({"type": "image", "source": {
                "type": "base64", "media_type": media_type, "data": data
            }}));
        }
        Ok(BetaContentBlockParam::from_raw(json!({
            "type": "tool_result", "tool_use_id": call.id, "content": parts,
            "is_error": answer.failed,
        })))
    }

    /// Runs the call once it may, or says why it did not.
    async fn allowed_call(
        &self,
        call: &BetaToolUseBlock,
        title: &str,
        input: &Value,
    ) -> Result<Result<crate::tools::Answer, &'static str>, Error> {
        if !input.is_object() {
            return Ok(Err("The arguments of this call were not a JSON object."));
        }
        let unattended = self.settings().mode == "auto";
        let leave = self.session.tools.leave(&call.name, unattended);
        let always = |name: &str| self.session.always.lock().expect("always").contains(name);
        match leave {
            Leave::Refuse => return Ok(Err("The person's rules refuse this tool.")),
            Leave::Ask if !always(&call.name) => {
                match self.ask_person(call, title, input).await?.as_deref() {
                    Some("allow_once") => {}
                    Some("allow_always") => {
                        let mut always = self.session.always.lock().expect("always");
                        always.insert(call.name.clone());
                    }
                    _ => return Ok(Err("The person refused this.")),
                }
            }
            _ => {}
        }
        Ok(Ok(self.session.tools.call(&call.name, input).await))
    }

    async fn ask_person(
        &self,
        call: &BetaToolUseBlock,
        title: &str,
        input: &Value,
    ) -> Result<Option<String>, Error> {
        let told: ToolCallUpdate = serde_json::from_value(json!({
            "toolCallId": call.id, "title": asked(title, input), "rawInput": input,
        }))
        .map_err(|error| refused(error.to_string()))?;
        let option = |id: &str, name: &str, kind| PermissionOption::new(id.to_owned(), name, kind);
        let request = RequestPermissionRequest::new(
            self.session.id.clone(),
            told,
            vec![
                option("allow_once", "Allow", PermissionOptionKind::AllowOnce),
                option(
                    "allow_always",
                    "Allow in this conversation",
                    PermissionOptionKind::AllowAlways,
                ),
                option("reject_once", "Reject", PermissionOptionKind::RejectOnce),
            ],
        );
        let answer = self.cx.send_request(request).block_task().await?;
        Ok(match answer.outcome {
            RequestPermissionOutcome::Selected(chosen) => Some(chosen.option_id.to_string()),
            _ => None,
        })
    }

    /// Sums the conversation up when the next request may not fit its model.
    async fn make_room(
        &self,
        history: &mut History,
        held: u64,
        used: &mut Used,
    ) -> Result<(), Error> {
        let settings = self.settings();
        let window = u64::from(self.brain.window(&settings.model));
        if held * 100 < window * FULL {
            return Ok(());
        }
        let mut messages = history.messages().to_vec();
        let working = matches!(messages.last(), Some(BetaMessageParam::User(_)));
        let request: BetaContentBlockParam = BetaTextBlockParam::new(SUM_UP).into();
        if let Some(BetaMessageParam::User(last)) = messages.last_mut()
            && let BetaMessageContentParam::Blocks(blocks) = &mut last.content
        {
            blocks.push(request);
        } else {
            messages.push(BetaMessageParam::user([request]));
        }
        let call = format!("sum-up-{}", uuid::Uuid::new_v4());
        self.show_summing(&call, false)?;
        let answer = self.brain.answer(
            Ask {
                model: &settings.model,
                effort: Some("low"),
                system: &self.session.system,
                tools: self.session.tools.offered(),
                messages,
            },
            |_| {},
        );
        let summary = tokio::select! {
            answered = answer => answered,
            () = self.cancelled() => return Ok(()),
        };
        match summary {
            Ok(message) if !message.text().trim().is_empty() => {
                used.add(&message);
                let mut text = format!(
                    "[Shadows] What was said before was summed up by you:\n\n{}",
                    message.text()
                );
                if working {
                    text.push_str("\n\n[Shadows] You were in the middle of a turn: go on with it.");
                }
                history.reset(text).map_err(disk)?;
                self.show_summing(&call, true)
            }
            // The conversation goes on as it is; the provider says when it no longer fits.
            other => {
                tracing::warn!(failed = ?other.err(), "assistant.summary_failed");
                self.show_result(&call, "failed", "The conversation could not be summed up.")
            }
        }
    }

    fn update(&self, update: SessionUpdate) -> Result<(), Error> {
        let session = self.session.id.clone();
        (self.cx).send_notification(SessionNotification::new(session, update))
    }

    fn show_usage(&self, held: u64) -> Result<(), Error> {
        let model = self.settings().model;
        let window = u64::from(self.brain.window(&model));
        let meta = json!({"_claude/model": model});
        let usage = UsageUpdate::new(held, window).meta(meta.as_object().cloned());
        self.update(SessionUpdate::UsageUpdate(usage))
    }

    fn show_call(
        &self,
        id: &str,
        tool: &str,
        title: &str,
        kind: ToolKind,
        input: &Value,
    ) -> Result<(), Error> {
        let call: ToolCall = serde_json::from_value(json!({
            "toolCallId": id, "title": title, "kind": kind, "status": "in_progress",
            "rawInput": input, "_meta": {"claudeCode": {"toolName": tool}},
        }))
        .map_err(|error| refused(error.to_string()))?;
        self.update(SessionUpdate::ToolCall(call))
    }

    fn show_result(&self, id: &str, status: &str, text: &str) -> Result<(), Error> {
        let done: ToolCallUpdate = serde_json::from_value(json!({
            "toolCallId": id, "status": status,
            "content": [{"type": "content", "content": {"type": "text", "text": text}}],
        }))
        .map_err(|error| refused(error.to_string()))?;
        self.update(SessionUpdate::ToolCallUpdate(done))
    }

    /// Searches and pages the provider looked up itself, inside the answer.
    fn show_web(&self, content: &[BetaContentBlock]) -> Result<(), Error> {
        for block in content {
            let BetaContentBlock::ServerToolUse(call) = block else {
                continue;
            };
            let call = serde_json::to_value(call).unwrap_or_default();
            let input = &call["input"];
            let (tool, title, kind) = match (input["query"].as_str(), input["url"].as_str()) {
                (Some(query), _) => ("WebSearch", query.to_owned(), ToolKind::Search),
                (_, Some(url)) => ("WebFetch", url.to_owned(), ToolKind::Fetch),
                _ => continue,
            };
            let id = call["id"].as_str().unwrap_or_default();
            self.show_call(id, tool, &title, kind, input)?;
            let done = json!({"toolCallId": id, "status": "completed"});
            if let Ok(done) = serde_json::from_value(done) {
                self.update(SessionUpdate::ToolCallUpdate(done))?;
            }
        }
        Ok(())
    }

    fn show_summing(&self, id: &str, done: bool) -> Result<(), Error> {
        let mut call = json!({
            "toolCallId": id, "title": "Sum up the conversation", "kind": "think",
            "status": if done { "completed" } else { "in_progress" },
            "_meta": {
                "contextCompaction": {"version": 1},
                "claudeCode": {"toolName": "compact"},
            },
        });
        if done {
            call["_meta"]["contextCompaction"]["trigger"] = "automatic".into();
            let done = serde_json::from_value(call).map_err(|e| refused(e.to_string()))?;
            return self.update(SessionUpdate::ToolCallUpdate(done));
        }
        let call = serde_json::from_value(call).map_err(|e| refused(e.to_string()))?;
        self.update(SessionUpdate::ToolCall(call))
    }
}

/// What a person is asked to allow: the tool and what it was given, each on a line, since a
/// yes to "send mail" is a yes to that mail.
fn asked(title: &str, input: &Value) -> String {
    const SHOWN: usize = 1_500;
    let mut text = title.to_owned();
    for (name, value) in input.as_object().into_iter().flatten() {
        let value = match value {
            Value::String(value) => value.clone(),
            other => other.to_string(),
        };
        let shown: String = value.chars().take(SHOWN).collect();
        let more = value.chars().count() - shown.chars().count();
        text.push_str(&format!("\n{name}: {shown}"));
        if more > 0 {
            text.push_str(&format!(" [and {more} more characters]"));
        }
    }
    text
}

/// A person's message as the model takes it.
pub(crate) fn blocks(said: &[ContentBlock]) -> Vec<BetaContentBlockParam> {
    said.iter()
        .filter_map(|block| match block {
            ContentBlock::Text(text) if !text.text.trim().is_empty() => {
                Some(BetaTextBlockParam::new(text.text.clone()).into())
            }
            ContentBlock::Image(image) => Some(BetaContentBlockParam::from_raw(
                json!({"type": "image", "source": {
                    "type": "base64", "media_type": image.mime_type, "data": image.data
                }}),
            )),
            _ => None,
        })
        .collect()
}

fn refused(reason: String) -> Error {
    Error::new(-32603, reason)
}

fn disk(error: std::io::Error) -> Error {
    refused(format!("The conversation could not be saved: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_sees_what_they_allow() {
        let long = "x".repeat(1_600);
        let text = asked("mail: send mail", &json!({"body": long, "to": ["a", "b"]}));
        assert!(text.starts_with("mail: send mail\nbody: xxx"));
        assert!(text.contains("[and 100 more characters]"));
        assert!(text.ends_with("to: [\"a\",\"b\"]"));
    }
}
