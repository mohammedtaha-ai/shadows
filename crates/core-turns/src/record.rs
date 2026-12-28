//! One job: the checks and the one transaction that commit a turn
//! — the offer's checks on the turn's settings, then `TurnsStore::start_turn`.

use shadows_agent::TurnSettings;
use shadows_agent::choices::Offered;

use super::Turns;
use super::store::{Dequeue, NewTurn, StartedTurn};
use crate::TurnsError;
use core_db::{CommandContext, StorageError};
use core_harness::OpenSession;
use core_plans::Focus;
use core_threads::{ThreadId, ThreadKind, TurnContext};

/// What the person asked for: the command and what it records.
pub(super) struct Turn<'a> {
    pub(super) command: &'a CommandContext,
    pub(super) prompt: &'a str,
    pub(super) attachments: &'a [core_threads::AttachmentId],
    pub(super) settings: &'a TurnSettings,
    pub(super) focus: Option<&'a Focus>,
    pub(super) dequeue: Option<Dequeue<'a>>,
    pub(super) begun_by: core_harness::BegunBy,
}

impl Turns {
    /// Commits against the offer settled before this session's events were leased.
    pub(super) async fn record(
        &self,
        thread_id: &ThreadId,
        opened: &OpenSession,
        context: &TurnContext,
        turn: Turn<'_>,
        offered: &Offered,
    ) -> Result<StartedTurn, TurnsError> {
        self.start(thread_id, context, turn, offered, opened).await
    }

    /// The offer's checks on the turn's settings, then `start_turn`.
    async fn start(
        &self,
        thread_id: &ThreadId,
        context: &TurnContext,
        turn: Turn<'_>,
        offered: &Offered,
        opened: &OpenSession,
    ) -> Result<StartedTurn, TurnsError> {
        let Turn {
            command,
            attachments,
            prompt,
            settings,
            focus,
            dequeue,
            begun_by,
        } = turn;
        if let Some((what, id)) = offered.refusal(&context.harness, settings) {
            return Err(TurnsError::SettingNotOffered {
                what: what.to_string(),
                id,
                detail: None,
            });
        }
        // An executor or a reader runs in its own mode and no other: the modes a project
        // allows its planning threads never decide how an attempt runs.
        let allowed = match context.kind {
            ThreadKind::Executor => {
                use shadows_agent::policy::{executor_mode, reader_mode};
                [
                    executor_mode(&context.harness),
                    reader_mode(&context.harness),
                ]
                .into_iter()
                .flatten()
                .map(str::to_owned)
                .collect()
            }
            ThreadKind::Planning => {
                self.projects
                    .allowed_modes(&context.project_id, &context.harness)
                    .await?
            }
        };
        if !allowed.contains(&settings.mode) {
            return Err(TurnsError::ModeNotAllowed(settings.mode.clone()));
        }

        let adapter = self.sessions.adapter();
        let (harness_path, agent_path) = (
            adapter.adapter().to_string_lossy().into_owned(),
            adapter.agent().to_string_lossy().into_owned(),
        );
        // recorded so a later turn tells the session only what changed.
        let instructions = self.instructions.current(&context.project_id).await?;
        let standards = self.standards.standards(&context.project_id).await?;
        let started = self
            .store
            .start_turn(
                command,
                NewTurn {
                    aylul_usage: opened.aylul_usage.as_ref(),
                    account: opened.account.as_ref(),
                    thread_id,
                    runtime: self.runtime.instance_id(),
                    prompt,
                    attachments,
                    role: if context.design_origin.is_some() {
                        "Designer"
                    } else {
                        "Planner"
                    },
                    harness_kind: &context.harness,
                    harness_path: &harness_path,
                    harness_version: adapter.adapter_version(),
                    agent_path: &agent_path,
                    agent_version: adapter.agent_version(),
                    settings,
                    prompt_version: Some(core_harness::Harness::prompt_version()),
                    instructions_version: instructions.as_ref().map(|v| v.id.as_str()),
                    standards_version: Some(standards.base.version),
                    standards_additions_version: standards
                        .additions
                        .as_ref()
                        .map(|v| v.id.as_str()),
                    focus,
                    dequeue,
                    begun_by,
                },
            )
            .await;
        match started {
            Ok(started) => Ok(started),
            Err(TurnsError::Storage(StorageError::TransitionConflict { .. }))
                if self.handles.is_closed().await =>
            {
                Err(TurnsError::RuntimeStopping)
            }
            Err(e) => Err(e),
        }
    }
}
