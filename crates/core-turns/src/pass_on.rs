//! One job: words begun from an AYLUL agent's reply, passed to a Planner by the person as their
//! own message.
//!
//! The Planner hears the words and nothing of where they came from. The card is the way back, for
//! the person alone.

use super::{SendTurn, Turns, TurnsError};
use crate::model::{Notice, Queued};
use core_threads::{ThreadEntryId, ThreadId, Threads};

impl Turns {
    /// Queues `turn` on `thread`, a Planner's conversation in a project the reply's agent may
    /// read now. The same command again answers what became of the first, whatever the person
    /// took back since.
    pub async fn pass_on(
        &self,
        thread: ThreadId,
        turn: SendTurn,
        reply: &ThreadEntryId,
    ) -> Result<Queued, TurnsError> {
        let (agent, notice) = self.begun_from(reply).await?;
        if let Some(before) = self.passed_before(&thread, &turn, &notice).await? {
            return Ok(before);
        }
        let project = {
            let mut conn = self.storage.reader().begin().await?;
            let project = Threads::project_in(&mut conn, &thread).await?;
            Self::check_design_parent(&mut conn, &project, &thread).await?;
            project
        };
        if !self.sessions.may_read(&agent, &project).await? {
            return Err(TurnsError::InvalidCommand(
                "The agent may not read this project, so its words cannot be passed to it. Choose \
                 the project in the agent's settings first."
                    .into(),
            ));
        }
        Box::pin(self.queue_with(thread, turn, Some(notice))).await
    }

    /// The agent that wrote `reply`, and the way back to it.
    async fn begun_from(&self, reply: &ThreadEntryId) -> Result<(String, Notice), TurnsError> {
        let mut conn = self.storage.reader().begin().await?;
        let (chat, ordinal) = Threads::entry_in(&mut conn, reply).await?;
        let from = Threads::get_in(&mut conn, &chat).await?;
        let agent = from.profile.ok_or_else(|| {
            TurnsError::InvalidCommand("These words were not begun from an AYLUL agent's.".into())
        })?;
        let card = serde_json::json!({
            "kind": "passed_on",
            "agent": agent,
            "project_id": from.project_id,
            "thread_id": chat,
            "ordinal": ordinal,
        });
        Ok((
            agent,
            Notice {
                executor: None,
                card,
                waits: false,
                person: true,
            },
        ))
    }
}
