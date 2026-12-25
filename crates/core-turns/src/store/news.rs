//! One job: news that waits for a thread's next turn: which there is, and that a turn told it.

use crate::TurnsError;
use crate::model::{Notice, OperationId, QueuedMessage};
use core_db::{Actor, Storage, StorageError};
use core_threads::{NewThreadEntry, ThreadEntryKind, ThreadId, Threads};

impl super::TurnsStore {
    /// What `thread`'s next turn has to tell, in `position` order.
    pub(crate) async fn waiting_news(
        &self,
        thread: &ThreadId,
    ) -> Result<Vec<QueuedMessage>, StorageError> {
        let waiting = self.queued_messages(thread).await?;
        Ok(waiting.into_iter().filter(QueuedMessage::waits).collect())
    }

    /// `turn` told its agent `news`: each leaves the queue as an entry of that turn, in its
    /// sender's name. One that Send now took meanwhile has its entry already.
    pub(crate) async fn news_told(
        &self,
        thread: &ThreadId,
        turn: &OperationId,
        news: Vec<QueuedMessage>,
    ) -> Result<(), TurnsError> {
        let (thread, turn, ts) = (thread.clone(), turn.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    for message in news {
                        let notice = match Self::take_queued_in(conn, &thread, &message.id).await {
                            Err(TurnsError::QueuedMessageGone) => continue,
                            taken => taken?,
                        };
                        let entry = Threads::append_entry_in(
                            conn,
                            &thread,
                            NewThreadEntry {
                                kind: ThreadEntryKind::UserMessage,
                                author: notice.as_ref().map_or_else(Actor::system, Notice::actor),
                                body: &message.prompt,
                                refs: &[],
                                card: notice.as_ref().map(|notice| &notice.card),
                                operation_id: Some(turn.as_str()),
                            },
                            &ts,
                        )
                        .await?;
                        let payload = serde_json::json!({
                            "queued_id": message.id.as_str(), "how": "with_turn",
                            "entry_id": entry.id.as_str(),
                        });
                        let kind = "QueuedMessageSent";
                        Self::event(conn, kind, &thread, Actor::system(), payload, &ts).await?;
                    }
                    Ok(())
                })
            })
            .await
    }
}
