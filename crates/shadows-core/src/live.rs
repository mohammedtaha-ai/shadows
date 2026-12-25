//! Opening a live call in a conversation: who the person will be talking to and what was said
//! there before, for the voice that speaks for that agent.
use crate::{AppCore, CoreError, ErrorCode, ThreadEntryKind, ThreadId};
use core_speech::{LiveBriefing, LiveCall};
use core_threads::ThreadKind;

/// How much of the conversation the voice hears about.
const MESSAGES: u32 = 14;
const MESSAGE_CHARS: usize = 1_200;

impl AppCore {
    pub async fn open_live_call(&self, thread: &ThreadId) -> Result<LiveCall, CoreError> {
        let found = self.threads().get(thread).await?;
        if found.kind != ThreadKind::Planning || found.removed_at.is_some() {
            return Err(CoreError::Refused {
                code: ErrorCode::InvalidCommand,
                message: "This conversation takes no messages, so there is no one to call.".into(),
            });
        }
        let (agent, project) = match (&found.profile, found.agent_role.as_deref()) {
            (Some(profile), _) => (self.agents().agent(profile).await?.name, None),
            (None, role) => (
                (if role == Some("ui_ux") {
                    "the Designer"
                } else {
                    "the Planner"
                })
                .to_owned(),
                Some(self.projects().get(&found.project_id).await?.name),
            ),
        };
        let said = self.threads().latest_messages(thread, MESSAGES).await?;
        let said = said
            .iter()
            .map(|entry| {
                let by = if entry.author.kind == "User" {
                    "The person"
                } else if entry.kind == ThreadEntryKind::AgentMessage {
                    "You"
                } else {
                    "Another agent"
                };
                let body: String = entry.body.chars().take(MESSAGE_CHARS).collect();
                format!("{by}: {}", body.replace('\n', " "))
            })
            .collect();
        let open_questions = self
            .threads()
            .entries(thread)
            .await?
            .iter()
            .filter(|entry| entry.kind == ThreadEntryKind::PersonQuestion)
            .filter_map(|entry| open_question(entry.card.as_ref()?))
            .collect();
        Ok(self
            .speech()
            .open_live_call(LiveBriefing {
                agent,
                project,
                said,
                open_questions,
            })
            .await?)
    }
}

/// A question card as the voice takes it, while the person has not chosen.
fn open_question(card: &serde_json::Value) -> Option<serde_json::Value> {
    if !card["chosen"].is_null() {
        return None;
    }
    let choices: Vec<_> = (card["options"].as_array()?.iter())
        .map(|option| option["label"].clone())
        .collect();
    Some(serde_json::json!({
        "question_id": card["question_id"], "question": card["question"], "choices": choices,
    }))
}
