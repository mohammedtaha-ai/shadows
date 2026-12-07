//! Select the executor for the newest version's task.
use core_db::{Actor, CommandContext};
use core_grants::{Grant, GrantKind};
use core_plans::WorkflowId;

use crate::{Chooser, ExecutorChoice, ExecutorInput, Runs, RunsError};

impl Runs {
    #[cfg(feature = "test-support")]
    pub fn pause_next_save_for_test(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        self.inner.store.pause_next_save()
    }

    #[cfg(feature = "test-support")]
    pub async fn choose_executor_for_test(
        &self,
        workflow: &WorkflowId,
        task: u32,
        harness: &str,
        model: &str,
        effort: Option<&str>,
    ) -> Result<(), RunsError> {
        self.inner
            .store
            .choose_executor_for_test(
                workflow,
                task,
                ExecutorInput {
                    harness: harness.into(),
                    model: model.into(),
                    effort: effort.map(str::to_owned),
                },
            )
            .await
    }

    pub async fn set_executor(
        &self,
        command_id: String,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        input: ExecutorInput,
    ) -> Result<ExecutorChoice, RunsError> {
        self.plan(workflow, version).await?;
        let mut saved = self
            .save_executors(command_id, workflow, &[task], input, None)
            .await?;
        saved.pop().ok_or(RunsError::NotFound)
    }

    /// Who a grant's choice is recorded as: a Planner by its thread, an external
    /// agent by its project grant.
    pub(crate) fn chooser_of(grant: &Grant) -> Result<(Chooser, Actor), RunsError> {
        match grant.kind {
            GrantKind::Thread => {
                let thread = grant.thread_id.as_ref().ok_or(RunsError::NotFound)?;
                Ok((
                    Chooser::Planner,
                    Actor {
                        kind: "Thread".into(),
                        id: thread.as_str().into(),
                    },
                ))
            }
            GrantKind::Project => Ok((
                Chooser::External,
                Actor {
                    kind: "Grant".into(),
                    id: grant.id.to_string(),
                },
            )),
            _ => Err(RunsError::NotFound),
        }
    }

    /// One choice for every task of `tasks`, under one command: the early replay read (so a
    /// call whose write committed answers its choices even with the catalog down), then the
    /// harness and the catalog once, then one write for all of them.
    pub(crate) async fn save_executors(
        &self,
        command_id: String,
        workflow: &WorkflowId,
        tasks: &[u32],
        input: ExecutorInput,
        grant: Option<&Grant>,
    ) -> Result<Vec<ExecutorChoice>, RunsError> {
        let tasks: Vec<u32> = tasks
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let first = tasks.first().ok_or(RunsError::NotFound)?;
        let kind = "run.executor_set";
        let mut params = serde_json::json!({
            "workflow": workflow, "harness": input.harness,
            "model": input.model, "effort": input.effort,
        });
        if grant.is_some() {
            params["tasks"] = serde_json::json!(tasks);
        } else {
            // Settings requests retain the fingerprint used by their recorded commands.
            params["task"] = serde_json::json!(first);
        }
        let mut command = CommandContext::user(command_id, kind, params);
        if let Some(grant) = grant {
            let actor = Self::chooser_of(grant)?.1;
            command.principal_kind = actor.kind;
            command.principal_id = actor.id;
        }
        let store = &self.inner.store;
        if let Some(saved) = store.replay_executor_save(&command).await? {
            return Ok(saved);
        }
        let targets = store.executor_targets(workflow, &tasks).await?;
        if !shadows_agent::policy::EXECUTOR_HARNESSES.contains(&input.harness.as_str()) {
            return Err(RunsError::ExecutorNotOffered(format!(
                "harness: {}",
                input.harness
            )));
        }
        let catalog = self
            .inner
            .harness
            .catalog(&input.harness)
            .await
            .map_err(|error| RunsError::CatalogUnavailable(error.to_string()))?;
        let model = catalog
            .models
            .iter()
            .find(|model| model.id == input.model)
            .ok_or_else(|| RunsError::ExecutorNotOffered(format!("model: {}", input.model)))?;
        match &input.effort {
            None if !model.efforts.is_empty() => {
                return Err(RunsError::ExecutorNotOffered("effort: required".into()));
            }
            Some(effort)
                if !model
                    .efforts
                    .iter()
                    .any(|item| item.id == *effort && item.enabled) =>
            {
                return Err(RunsError::ExecutorNotOffered(format!("effort: {effort}")));
            }
            _ => {}
        }
        store
            .record_executor_saves(command, workflow.clone(), targets, input, grant.cloned())
            .await
    }
}
