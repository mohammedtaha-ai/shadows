//! Opening a live call in a conversation: who the person will be talking to and what was said
//! there before, for the voice that speaks for that agent.
use crate::{AppCore, CoreError, ErrorCode, ThreadEntry, ThreadEntryKind, ThreadId};
use core_speech::{LiveBriefing, LiveCall, LiveCut};
use core_threads::ThreadKind;

/// How much of the conversation the voice hears about, its latest messages first to be kept. The
/// voice holds 128k tokens, and the call itself needs most of them.
const MESSAGES: u32 = 200;
const MESSAGE_CHARS: usize = 4_000;
const BRIEFING_CHARS: usize = 60_000;

impl AppCore {
    /// With `cut` the call goes on from one its key's limit cut off.
    pub async fn open_live_call(
        &self,
        thread: &ThreadId,
        cut: Option<LiveCut>,
    ) -> Result<LiveCall, CoreError> {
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
        let said = briefed(&said);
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
            .open_live_call(
                LiveBriefing {
                    agent,
                    project,
                    said,
                    open_questions,
                    goes_on: cut.is_some(),
                },
                cut,
            )
            .await?)
    }
}

/// The latest messages that fit, oldest first, one line for each.
fn briefed(said: &[ThreadEntry]) -> Vec<String> {
    let mut room = BRIEFING_CHARS;
    let mut lines: Vec<_> = said
        .iter()
        .rev()
        .map(|entry| {
            let body: String = entry.body.chars().take(MESSAGE_CHARS).collect();
            format!("{}: {}", entry.told_as(), body.replace('\n', " "))
        })
        .take_while(|line| {
            let size = line.chars().count();
            let fits = size <= room;
            room = room.saturating_sub(size);
            fits
        })
        .collect();
    lines.reverse();
    lines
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
