//! The project fact that ends both normal and steered prompts.
use crate::Turns;
use core_db::{Storage, StorageError};
use core_threads::{ThreadId, Threads};

impl Turns {
    pub(super) async fn stage_line(
        storage: &Storage,
        thread: &ThreadId,
    ) -> Result<String, StorageError> {
        let mut conn = storage.reader().begin().await?;
        let context = Threads::turn_context_in(&mut conn, thread).await?;
        // The stage guides a Planner's conversation; an executor works one task.
        if context.harness == shadows_agent::policy::AYLUL
            || context.kind == core_threads::ThreadKind::Executor
        {
            return Ok(String::new());
        }
        let designer = Threads::is_designer_in(&mut conn, thread).await?;
        core_design::Design::stage_line_in(&mut conn, &context.project_id, designer)
            .await
            .map_err(|error| match error {
                core_design::DesignError::Storage(error) => error,
                other => StorageError::Unavailable(other.to_string()),
            })
    }
}
