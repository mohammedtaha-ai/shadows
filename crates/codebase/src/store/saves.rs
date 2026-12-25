//! One job: the record of the files a person saved.

use super::CodeStore;
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError};
use core_projects::ProjectId;

const SCOPE: &str = "Project";

impl CodeStore {
    /// The digest the save `ctx` names wrote, when it is recorded: the same
    /// command again. The same id with another request is the conflict.
    pub(in super::super) async fn saved_file(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
    ) -> Result<Option<String>, StorageError> {
        let mut conn = self.storage.reader().acquire().await?;
        CommandContext::classify(&mut conn, ctx, SCOPE, project.as_str()).await
    }

    /// One write: the save's journal event and its command record. The file is
    /// on disk by then; without this record the same command finds it there.
    pub(in super::super) async fn record_save(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
        path: &str,
        hash: &str,
    ) -> Result<(), StorageError> {
        let (ctx, project, ts) = (ctx.clone(), project.clone(), Storage::now());
        let (path, hash) = (path.to_string(), hash.to_string());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    let entry =
                        JournalEntry::new("ProjectFileSaved", Actor::user(&ctx.principal_id))
                            .with_project(project.as_str())
                            .with_payload(serde_json::json!({ "path": path, "hash": hash }));
                    JournalEntry::append_event(conn, entry, &ts).await?;
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        SCOPE,
                        project.as_str(),
                        "ProjectFile",
                        &hash,
                        &ts,
                    )
                    .await
                })
            })
            .await
    }
}
