//! One job: end, at startup, the turns an earlier runtime left open, with what they had said.
use super::Turns;
use super::store::{Heard, TurnsStore};
use core_db::{Storage, StorageError};
use core_operations::{Operations, ReconcileReport};
use core_runtime::RuntimeInstanceId;

impl Turns {
    /// Interrupts them before any turn can start. What each had used died with its program, so
    /// its row gives no numbers.
    pub async fn recover(
        storage: &Storage,
        current: &RuntimeInstanceId,
    ) -> Result<ReconcileReport, StorageError> {
        let (current, ts) = (current.clone(), Storage::now());
        let recovered = storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    let recovered = Operations::recover_in(conn, &current, &ts).await?;
                    for op in &recovered.report.interrupted {
                        TurnsStore::record_usage_in(conn, op, &Heard::default(), &ts).await?;
                    }
                    TurnsStore::recover_words_in(conn, &ts).await?;
                    Ok(recovered)
                })
            })
            .await?;
        recovered.log();
        Ok(recovered.report)
    }
}
