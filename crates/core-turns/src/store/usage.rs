//! Atomically record one ended turn's measured counters.
use crate::OperationId;
use core_db::StorageError;
use core_harness::Harness;
use core_projects::Projects;
use core_threads::{PlanningThread, ThreadId, ThreadKind, Threads};
use core_usage::{ProjectSession, ProjectTurnRecord, TokenCounts, Usage, UsageRecord};
use shadows_agent::events::TurnUsage;
use shadows_agent::policy;
use sqlx::SqliteConnection;

/// What a turn was heard to spend by the time it ended, whatever ended it.
#[derive(Debug, Clone, Default)]
pub struct Heard {
    pub usage: Option<TurnUsage>,
    /// The model that answered, when the program named it.
    pub model: Option<String>,
}

impl super::TurnsStore {
    /// Leaves the one row of an ended turn, in the write that ends it. A turn that never started
    /// has none.
    pub(crate) async fn record_usage_in(
        conn: &mut SqliteConnection,
        op: &OperationId,
        heard: &Heard,
        ts: &str,
    ) -> Result<(), StorageError> {
        let Some(thread_id) = core_operations::Operations::started_thread_in(conn, op).await?
        else {
            return Ok(());
        };
        let tokens = heard.usage.as_ref().map(|u| TokenCounts {
            input: u.input_tokens,
            output: u.output_tokens,
            cached_read: u.cached_read_tokens,
            cached_write: u.cached_write_tokens,
            total: u.total_tokens,
        });
        if let Some(row) = Harness::invocation_usage_in(conn, op.as_str()).await? {
            let cost = heard.usage.as_ref().and_then(|u| u.cost.as_ref());
            let record = UsageRecord {
                operation_id: op.as_str().to_owned(),
                thread_id,
                agent_slug: row.agent_slug,
                provider_slug: row.provider_slug,
                provider_name: row.provider_name,
                label: row.label,
                preset: row.preset,
                model: row.model,
                tokens,
                cost: cost.map(|c| (c.amount, c.currency.clone())),
            };
            return Usage::record_in(conn, record, ts).await;
        }
        let Some(ran) = Harness::invocation_ran_in(conn, op.as_str()).await? else {
            return Ok(());
        };
        if ran.harness == policy::AYLUL {
            return Ok(());
        }
        let thread = Threads::get_in(conn, &ThreadId::from_recorded(thread_id)).await?;
        let (project_name, ..) = Projects::retained_metadata_in(conn, &thread.project_id)
            .await?
            .ok_or(StorageError::NotFound("project"))?;
        let record = ProjectTurnRecord {
            operation_id: op.as_str().to_owned(),
            session: Self::session_of(&thread),
            thread_id: thread.id.as_str().to_owned(),
            project_id: thread.project_id.as_str().to_owned(),
            project_name,
            harness: ran.harness,
            model: heard.model.clone().unwrap_or(ran.model),
            on_subscription: ran.on_subscription,
            tokens,
        };
        Usage::record_project_turn_in(conn, record, ts).await
    }

    fn session_of(thread: &PlanningThread) -> ProjectSession {
        match thread.kind {
            ThreadKind::Executor => ProjectSession::Executor,
            ThreadKind::Planning if thread.design_origin.is_some() => ProjectSession::Designer,
            ThreadKind::Planning => ProjectSession::Planner,
        }
    }
}
