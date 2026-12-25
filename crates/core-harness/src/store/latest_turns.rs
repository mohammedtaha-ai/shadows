//! The newest turns one CLI ran, whatever the conversation.
use super::HarnessStore;
use core_db::StorageError;
use shadows_agent::AccountKey;

pub(crate) struct TurnOn {
    pub(crate) operation: String,
    /// `None` when it was unknown.
    pub(crate) account: Option<AccountKey>,
    /// Whether the CLI reported a context for it, as it does once its model answers.
    pub(crate) model_answered: bool,
}

impl HarnessStore {
    /// The last `limit` turns of `kind`, newest first.
    pub(crate) async fn latest_turns_on(
        &self,
        kind: &str,
        limit: u32,
    ) -> Result<Vec<TurnOn>, StorageError> {
        let rows: Vec<(String, String, bool)> = sqlx::query_as(
            "SELECT operation_id, COALESCE(account, ''), context_used IS NOT NULL
               FROM agent_invocation WHERE harness_kind = ?
              ORDER BY created_at DESC, id DESC LIMIT ?",
        )
        .bind(kind)
        .bind(limit)
        .fetch_all(self.storage.reader())
        .await?;
        let rows = rows.into_iter();
        Ok(rows
            .map(|(operation, account, model_answered)| TurnOn {
                operation,
                account: AccountKey::from_recorded(account),
                model_answered,
            })
            .collect())
    }
}
