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
        let project = &context.project_id;
        let intake = if designer {
            None
        } else {
            let planned = core_plans::Plans::planned_in(&mut conn, project).await?;
            core_intake::IntakeRecord::line_in(&mut conn, project, planned).await?
        };
        // A project nobody read has no stage yet: design would begin on a guess.
        if let Some((state, line)) = &intake
            && !state.settled()
        {
            return Ok(line.clone());
        }
        let stage = core_design::Design::stage_line_in(&mut conn, project, designer)
            .await
            .map_err(|error| match error {
                core_design::DesignError::Storage(error) => error,
                other => StorageError::Unavailable(other.to_string()),
            })?;
        Ok(match intake {
            Some((_, line)) => format!("{line}\n{stage}"),
            None => stage,
        })
    }
}
