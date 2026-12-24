//! Removal composes table owners in one serialized transaction.
use crate::ProjectLifecycleError;
use code_record::CodeRecord;
use codebase::Codebase;
use core_db::{Actor, CommandContext, JournalEntry, Storage};
use core_grants::Grants;
use core_operations::Operations;
use core_plans::Plans;
use core_projects::{Project, ProjectId, Projects};
use core_threads::Threads;
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct ProjectLifecycleStore {
    storage: Arc<Storage>,
}

impl ProjectLifecycleStore {
    pub(super) fn with_storage(storage: Arc<Storage>) -> Self {
        Self { storage }
    }

    pub(super) async fn remove(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
    ) -> Result<Project, ProjectLifecycleError> {
        let (ctx, id, ts) = (ctx.clone(), project.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if CommandContext::classify(conn, &ctx, "Project", id.as_str())
                        .await?
                        .is_some()
                    {
                        return Ok(Projects::retained_in(conn, &id).await?);
                    }
                    Projects::require_live_in(conn, &id).await?;
                    if Threads::has_live_project_threads_in(conn, &id).await? {
                        return Err(ProjectLifecycleError::ProjectHasThreads);
                    }
                    // Nobody can remove an executor's or a reader's thread: only one that
                    // works now holds the project.
                    for thread in Threads::unattended_in(conn, &id).await? {
                        if Operations::has_open_in(conn, &thread).await? {
                            return Err(ProjectLifecycleError::ProjectHasThreads);
                        }
                    }
                    Projects::mark_removed_in(conn, &id, &ts).await?;
                    let actor = Actor::user(&ctx.principal_id);
                    Plans::notify_project_dependencies_in(conn, &id, &actor, &ts).await?;
                    Codebase::delete_code_index_in(conn, &id).await?;
                    CodeRecord::delete_project_in(conn, &id).await?;
                    Codebase::delete_code_links_in(conn, &id).await?;
                    Grants::revoke_project_grants_in(conn, &id, actor.clone(), &ts).await?;
                    JournalEntry::append_event(
                        conn,
                        JournalEntry::new("ProjectRemoved", actor).with_project(id.as_str()),
                        &ts,
                    )
                    .await?;
                    let key = id.as_str();
                    CommandContext::record_command(conn, &ctx, "Project", key, "Project", key, &ts)
                        .await?;
                    Ok(Projects::retained_in(conn, &id).await?)
                })
            })
            .await
    }
}
