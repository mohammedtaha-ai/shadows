//! One job: one request to the model, as its provider takes it.
//!
//! Every provider Shadows saves speaks Anthropic's Messages API. What only Anthropic's own
//! service has (effort, its web tools, its fallback) is sent to it alone.
use anthropic::types::beta::messages::{
    BetaAllowedCaller, BetaCacheControl, BetaContentBlock, BetaEffortLevel, BetaFallbacksParam,
    BetaMessage, BetaMessageParam, BetaOutputConfig, BetaTextBlockParam,
    BetaThinkingConfigAdaptive, BetaToolUnion, BetaWebFetchTool20260318, BetaWebSearchTool20260318,
    MessageCreateParams,
};
use anthropic::{CallError, Client, ClientBuilder, StreamError};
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
        let older = [
            "claude-3",
            "haiku-4",
            "sonnet-4-5",
            "sonnet-4-0",
            "opus-4-5",
            "opus-4-1",
        ];
        self.anthropic && model.starts_with("claude-") && !older.iter().any(|o| model.contains(o))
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
        let mut params =
            MessageCreateParams::new(ask.model, ask.messages, i64::from(room.min(MAX_OUTPUT)))
                .system([system]);
        if !tools.is_empty() {
            params = params.tools(tools);
        }
        if self.anthropic {
            // And one on the end of the conversation.
            params = params.cache_control(BetaCacheControl::ephemeral());
        }
        if new {
            params = params
                .thinking(BetaThinkingConfigAdaptive::new())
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

    /// Sends `ask` and hands each piece of text to `text` as it arrives.
    pub(crate) async fn answer(
        &self,
        ask: Ask<'_>,
        mut text: impl FnMut(&str),
    ) -> Result<BetaMessage, String> {
        let params = self.params(ask);
        let messages = self.client.beta().messages();
        let mut stream = messages
            .create_stream(params)
            .accumulate()
            .await
            .map_err(said)?;
        while let Some(event) = stream.try_next().await.map_err(cut)? {
            if let Some(piece) = event.text_delta() {
                text(piece);
            }
        }
        let mut message = stream.final_message().await.map_err(cut)?;
        keep_sendable(&mut message.content);
        Ok(message)
    }
}

/// What the API takes back in a request: no empty text, and nothing a model that refused
/// thought or asked for before another took over.
fn keep_sendable(content: &mut Vec<BetaContentBlock>) {
    let took_over = content.iter().rposition(|b| b.kind() == "fallback");
    let mut at = 0;
    content.retain(|block| {
        let before = took_over.is_some_and(|fallback| at < fallback);
        at += 1;
        match block {
            BetaContentBlock::Text(text) => !text.text.is_empty(),
            BetaContentBlock::Thinking(_)
            | BetaContentBlock::RedactedThinking(_)
            | BetaContentBlock::ToolUse(_)
            | BetaContentBlock::ServerToolUse(_) => !before,
            _ => true,
        }
    });
}

/// A refusal in the provider's own words where it gave any.
fn said(error: CallError) -> String {
    match &error {
        CallError::Api(api) => match api.message() {
            Some(message) => format!("{message} ({})", api.status().as_u16()),
            None => format!("The provider answered {}.", api.status()),
        },
        CallError::Timeout(_) => "The provider did not answer in time.".into(),
        CallError::Connection(_) => "The provider could not be reached.".into(),
        _ => error.to_string(),
    }
}

fn cut(error: StreamError) -> String {
    format!("The answer was cut off: {error}")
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
        });
        serde_json::to_value(&params).unwrap()
    }

    #[test]
    fn only_anthropic_is_sent_what_only_it_has() {
        let own = sent(true, "claude-opus-5-6");
        assert_eq!(own["output_config"]["effort"], "high", "{own}");
        assert_eq!(own["thinking"]["type"], "adaptive");
        assert_eq!(own["fallbacks"], "default");
        assert_eq!(own["tools"].as_array().unwrap().len(), 3);
        assert_eq!(own["max_tokens"], 10_000);
        let older = sent(true, "claude-haiku-4-5");
        assert!(older.get("output_config").is_none(), "{older}");
        let other = sent(false, "MiniMax-M3");
        for only in ["output_config", "thinking", "fallbacks", "cache_control"] {
            assert!(other.get(only).is_none(), "{only}: {other}");
        }
        assert_eq!(other["tools"].as_array().unwrap().len(), 1);
    }
}
