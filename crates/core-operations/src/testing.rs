use crate::{Operations, ReconcileReport};
use core_db::{Storage, StorageError};
use core_runtime::{RuntimeInstanceId, StopKind};

impl Operations {
    pub async fn recover_for_test(
        &self,
        current: &RuntimeInstanceId,
    ) -> Result<ReconcileReport, StorageError> {
        let (current, ts) = (current.clone(), Storage::now());
        let storage = &self.store.storage;
        let recovered = storage
            .write_txn(move |conn| {
                Box::pin(async move { Self::recover_in(conn, &current, &ts).await })
            })
            .await?;
        recovered.log();
        Ok(recovered.report)
    }

    pub async fn stop_runtime_instance_for_test(
        &self,
        id: &RuntimeInstanceId,
        kind: StopKind,
    ) -> Result<(), StorageError> {
        self.stop_runtime(id, kind).await
    }
}
