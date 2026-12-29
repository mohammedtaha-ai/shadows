//! One job: one request to the model, as its provider takes it.
//!
//! Every provider Shadows saves speaks Anthropic's Messages API. What only Anthropic's own
//! service has (effort, its web tools, its fallback) is sent to it alone.
use anthropic::types::beta::messages::{
    BetaAllowedCaller, BetaCacheControl, BetaContentBlock, BetaEffortLevel, BetaFallbacksParam,
    BetaMessage, BetaMessageParam, BetaMessageStreamEvent, BetaOutputConfig, BetaTextBlockParam,
    BetaThinkingBlockBinding, BetaThinkingConfigAdaptive, BetaThinkingPrefixMismatchBehavior,
    BetaToolChoiceNone, BetaToolUnion, BetaWebFetchTool20260318, BetaWebSearchTool20260318,
    MessageCreateParams,
};
use anthropic::{ApiErrorKind, CallError, Client, ClientBuilder, StreamError};
use shadows_agent::assistant::{Launch, LaunchModel};

/// The efforts offered, in the order a person reads them.
pub(crate) const EFFORTS: [(&str, &str); 4] = [
    ("low", "Low"),
    ("medium", "Medium"),
    ("high", "High"),
    ("max", "Max"),
];
pub(crate) const DEFAULT_EFFORT: &str = "medium";
const MAX_OUTPUT: u32 = 32_000;

pub(crate) struct Brain {
    client: Client,
    anthropic: bool,
    models: Vec<LaunchModel>,
}

/// What one request says.
pub(crate) struct Ask<'a> {
    pub(crate) model: &'a str,
    pub(crate) effort: Option<&'a str>,
    pub(crate) system: &'a str,
    pub(crate) tools: Vec<BetaToolUnion>,
    pub(crate) messages: Vec<BetaMessageParam>,
    /// The answer is words only: no tool is called.
    pub(crate) words: bool,
}

/// What arrives of an answer before it is whole.
pub(crate) enum Piece<'a> {
    /// The provider took the request and counted it.
    Started(&'a BetaMessage),
    Text(&'a str),
}

/// Why there is no answer.
pub(crate) struct Failure {
    pub(crate) reason: String,
    /// The provider refused what was sent, so it would refuse it again. Any other failure is
    /// of the moment: the same request may pass later.
    pub(crate) content: bool,
}

impl Brain {
    pub(crate) fn new(launch: &Launch) -> anyhow::Result<Self> {
        let client = ClientBuilder::new()
            .base_url(&launch.base_url)
            .auth_token(&launch.pass)
            .build()?;
        Ok(Self {
            client,
            anthropic: launch.anthropic,
            models: launch.models.clone(),
        })
    }

    pub(crate) fn models(&self) -> &[LaunchModel] {
        &self.models
    }

    pub(crate) fn window(&self, model: &str) -> u32 {
        let held = self.models.iter().find(|held| held.id == model);
        held.map_or(200_000, |held| held.window)
    }

    /// Whether `model` takes an effort, and with it the rest of what Claude 4.6 brought.
    pub(crate) fn has_effort(&self, model: &str) -> bool {
        self.anthropic
            && model
                .strip_prefix("claude-")
                .is_some_and(|name| generation(name).is_none_or(|held| held >= (4, 6)))
    }

    fn params(&self, ask: Ask<'_>) -> MessageCreateParams {
        let room = self.window(ask.model) / 4;
        let mut tools = ask.tools;
        // One mark on the instructions keeps them and the tools before them in the cache.
        let system =
            BetaTextBlockParam::new(ask.system).cache_control(BetaCacheControl::ephemeral());
        let new = self.has_effort(ask.model);
        if new && !tools.is_empty() {
            // Called by the model itself, so no container of the provider's is started.
            let direct = || vec![BetaAllowedCaller::Direct];
            tools.push(
                BetaWebSearchTool20260318::new()
                    .allowed_callers(direct())
                    .into(),
            );
            tools.push(
                BetaWebFetchTool20260318::new()
                    .allowed_callers(direct())
                    .into(),
            );
        }
        let room = i64::from(room.min(MAX_OUTPUT));
        let mut params =
            MessageCreateParams::new(sent_name(ask.model), ask.messages, room).system([system]);
        if !tools.is_empty() {
            params = params.tools(tools);
        }
        if ask.words {
            params = params.tool_choice(BetaToolChoiceNone::new());
        }
        if self.anthropic {
            // And one on the end of the conversation.
            params = params.cache_control(BetaCacheControl::ephemeral());
        }
        if new {
            // A model's thinking holds only after the very instructions and tools it was thought
            // with, and those change when the person edits the agent or a server starts late.
            // What no longer holds is left out; without this the conversation is refused for good.
            let binding = BetaThinkingBlockBinding::new()
                .prefix_mismatch_behavior(BetaThinkingPrefixMismatchBehavior::DropBlock);
            params = params
                .thinking(BetaThinkingConfigAdaptive::new().block_binding(binding))
                .add_beta("thinking-binding-controls-2026-08-01")
                .add_beta("server-side-fallback-2026-07-01")
                .fallbacks(BetaFallbacksParam::Default);
            let level = match ask.effort.unwrap_or(DEFAULT_EFFORT) {
                "low" => BetaEffortLevel::Low,
                "high" => BetaEffortLevel::High,
                "max" => BetaEffortLevel::Max,
                _ => BetaEffortLevel::Medium,
            };
            params = params.output_config(BetaOutputConfig::new().effort(level));
        }
        params
    }

    /// Sends `ask` and hands over what arrives as it does.
    pub(crate) async fn answer(
        &self,
        ask: Ask<'_>,
        mut piece: impl FnMut(Piece<'_>),
    ) -> Result<BetaMessage, Failure> {
        let params = self.params(ask);
        let messages = self.client.beta().messages();
        let mut stream = messages
            .create_stream(params)
            .accumulate()
            .await
            .map_err(said)?;
        while let Some(event) = stream.try_next().await.map_err(cut)? {
            if let BetaMessageStreamEvent::MessageStart(start) = &event {
                piece(Piece::Started(&start.message));
            } else if let Some(text) = event.text_delta() {
                piece(Piece::Text(text));
            }
        }
        let mut message = stream.final_message().await.map_err(cut)?;
        keep_sendable(&mut message.content);
        Ok(message)
    }
}

/// The name the provider knows. `[1m]` at its end is Claude Code's own mark for a window of a
/// million, which it takes off before it asks; a saved model keeps it for the agents on
/// Claude Code, and its window is saved beside it.
fn sent_name(model: &str) -> &str {
    model.strip_suffix("[1m]").unwrap_or(model)
}

/// The version in a model's name after `claude-`: `opus-4-1-20250805` is 4.1, `sonnet-4-20250514`
/// is 4.0 and `3-5-haiku-latest` is 3.5. `None` when the name holds none.
fn generation(name: &str) -> Option<(u32, u32)> {
    // A longer number is a date.
    let mut numbers = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| part.len() <= 2)
        .filter_map(|part| part.parse().ok());
    Some((numbers.next()?, numbers.next().unwrap_or(0)))
}

/// What the API takes back in a request: no empty text, nothing a model that refused thought
/// or asked for before another took over, and no thought alone, from an answer that was cut
/// before it said a word. A search of the provider's own stays with its result.
fn keep_sendable(content: &mut Vec<BetaContentBlock>) {
    let took_over = content.iter().rposition(|b| b.kind() == "fallback");
    let wire = serde_json::to_value(&*content).unwrap_or_default();
    let answered = |id: &str| {
        let mut blocks = wire.as_array().into_iter().flatten();
        blocks.any(|block| block["tool_use_id"] == id)
    };
    let thought = |block: &BetaContentBlock| {
        matches!(
            block,
            BetaContentBlock::Thinking(_) | BetaContentBlock::RedactedThinking(_)
        )
    };
    let mut at = 0;
    content.retain(|block| {
        let before = took_over.is_some_and(|fallback| at < fallback);
        at += 1;
        match block {
            BetaContentBlock::Text(text) => !text.text.is_empty(),
            BetaContentBlock::ToolUse(_) => !before,
            BetaContentBlock::ServerToolUse(call) => !before || answered(&call.id),
            block if thought(block) => !before,
            _ => true,
        }
    });
    if content.iter().all(thought) {
        content.clear();
    }
}

/// The kinds of refusal that are about what was sent, not about the moment or the account.
fn of_content(kind: ApiErrorKind) -> bool {
    matches!(
        kind,
        ApiErrorKind::BadRequest
            | ApiErrorKind::ContentTooLarge
            | ApiErrorKind::UnprocessableEntity
    )
}

/// A refusal in the provider's own words where it gave any.
fn said(error: CallError) -> Failure {
    let content = matches!(&error, CallError::Api(api) if of_content(api.kind()));
    let reason = match &error {
        CallError::Api(api) => match api.message() {
            Some(message) => format!("{message} ({})", api.status().as_u16()),
            None => format!("The provider answered {}.", api.status()),
        },
        CallError::Timeout(_) => "The provider did not answer in time.".into(),
        CallError::Connection(_) => "The provider could not be reached.".into(),
        _ => error.to_string(),
    };
    Failure { reason, content }
}

fn cut(error: StreamError) -> Failure {
    Failure {
        content: matches!(&error, StreamError::Event(event) if of_content(event.kind())),
        reason: format!("The answer was cut off: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn sent(anthropic: bool, model: &str) -> Value {
        let brain = Brain::new(&Launch {
            base_url: "http://127.0.0.1:1/provider".into(),
            pass: "pass".into(),
            home: "/home".into(),
            models: vec![LaunchModel {
                id: model.into(),
                window: 40_000,
            }],
            model: model.into(),
            anthropic,
        })
        .unwrap();
        let tool = BetaToolUnion::from_raw(json!({"name": "look", "input_schema": {}}));
        let params = brain.params(Ask {
            model,
            effort: Some("high"),
            system: "You help.",
            tools: vec![tool],
            messages: vec![BetaMessageParam::user("Hi")],
            words: false,
        });
        serde_json::to_value(&params).unwrap()
    }

    #[test]
    fn only_anthropic_is_sent_what_only_it_has() {
        let own = sent(true, "claude-opus-5-6");
        assert_eq!(own["output_config"]["effort"], "high", "{own}");
        assert_eq!(own["thinking"]["type"], "adaptive");
        assert_eq!(
            own["thinking"]["block_binding"]["prefix_mismatch_behavior"],
            "drop_block"
        );
        assert_eq!(own["fallbacks"], "default");
        assert_eq!(own["tools"].as_array().unwrap().len(), 3);
        assert_eq!(own["max_tokens"], 10_000);
        for older in [
            "claude-haiku-4-5",
            "claude-sonnet-4-20250514",
            "claude-opus-4-5-20251101",
            "claude-3-5-sonnet-20241022",
        ] {
            let older = sent(true, older);
            assert!(older.get("output_config").is_none(), "{older}");
        }
        for newer in ["claude-sonnet-4-6", "claude-sonnet-5", "claude-haiku-5-5"] {
            assert!(sent(true, newer).get("output_config").is_some(), "{newer}");
        }
        let other = sent(false, "MiniMax-M3");
        for only in ["output_config", "thinking", "fallbacks", "cache_control"] {
            assert!(other.get(only).is_none(), "{only}: {other}");
        }
        assert_eq!(other["tools"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn claude_codes_mark_for_a_long_window_is_not_sent() {
        let marked = sent(false, "MiniMax-M3[1m]");
        assert_eq!(marked["model"], "MiniMax-M3");
        // The window is still the one saved for the marked name.
        assert_eq!(marked["max_tokens"], 10_000);
    }
}
