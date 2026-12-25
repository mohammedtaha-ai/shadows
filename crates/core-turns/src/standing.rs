//! One job: what a read of every project at once needs of the turns: the questions still
//! open, what the running turns last did, and what waits behind them.
use crate::{Turns, TurnsError};
use core_threads::ThreadId;
use std::collections::HashMap;

/// A question that still waits for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenQuestion {
    pub id: crate::QuestionId,
    pub thread_id: ThreadId,
    pub question: String,
    pub asked_at: String,
}

/// The last sign of a running turn, as this process saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnSign {
    /// When its agent last reported anything, in Unix seconds.
    pub heard_at: i64,
    /// The tool call begun last among those still open.
    pub tool: Option<OpenTool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenTool {
    pub title: String,
    pub started_at: String,
}

impl Turns {
    /// The unanswered questions of live conversations, oldest first. One the person wrote
    /// after is no longer open: what they wrote is the answer the agent went on with. One about
    /// a guarded change stays: a later message does not say whether to keep it.
    pub async fn open_questions(&self) -> Result<Vec<OpenQuestion>, TurnsError> {
        self.store.open_questions().await
    }

    /// How many messages wait behind each conversation's turn; one with none is left out.
    pub async fn queued_counts(&self) -> Result<HashMap<ThreadId, u32>, TurnsError> {
        self.store.queued_counts().await
    }

    /// The last sign of every running turn, by its conversation.
    pub async fn signs(&self) -> HashMap<ThreadId, TurnSign> {
        let registry = self.handles.0.lock().await;
        registry
            .turns
            .values()
            .map(|turn| {
                let activity = turn
                    .activity
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                let tool = activity
                    .tools
                    .iter()
                    .max_by(|a, b| (&a.started_at, &a.id).cmp(&(&b.started_at, &b.id)))
                    .map(|tool| OpenTool {
                        title: tool.title.clone(),
                        started_at: tool.started_at.clone(),
                    });
                let sign = TurnSign {
                    heard_at: turn.heard.at(),
                    tool,
                };
                (turn.thread_id.clone(), sign)
            })
            .collect()
    }
}
