//! Thread harness sessions and the context each invocation heard.
//!
//! Harness checks availability, then durable busyness before touching a session.
//! A lease protects setting changes from a turn that acquired the session after
//! those checks. Sessions is a private cache; other services use Harness methods.

#[cfg(feature = "test-support")]
pub const TEST_PROMPT: &str = include_str!("prompt.txt");

mod access;
mod error;
pub use error::HarnessError;
mod assistant;
mod catalog;
mod codex_check;
mod commands;
mod context_record;
mod executor;
mod extension_home;
mod fork;
mod live;
mod mode;
mod model;
mod offers;
mod owners;
mod permissions;
mod planner_skills;
pub use owners::AylulOwners;
mod profile_home;
mod sessions;
mod settings;
mod setup;
mod standards;
mod store;
mod tasks;
mod titles;
mod tool_rules_home;
pub use tasks::BackgroundTask;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use shadows_agent::Transcript;
use shadows_agent::choices::{Offered, SessionChoices};
use shadows_agent::events::{AccountLimits, SlashCommand};
use shadows_agent::policy;
use tokio::sync::broadcast;

pub use assistant::AylulConfig;
pub use model::{
    AylulUsageSnapshot, CarriedContext, CatalogModel, ContextSource, Forget, HarnessCatalog,
    HarnessInfo, HarnessMode, InvocationVersions, InvocationView, PlanningContextState,
    RememberedSettings,
};
use sessions::Sessions;
pub use sessions::{LeaseError, OpenError, OpenSession, SessionsConfig};
pub use setup::{ContextFacts, InvocationContext};

pub use model::InvocationUsage;
pub use model::NewInvocation;
pub use model::{PermissionAnswer, WaitingPermission};
use settings::SettingRefused;
pub use shadows_agent::events::PermissionOption;

use core_db::{Storage, StorageError};
use core_extensions::Extensions;
use core_projects::Projects;
use core_threads::ThreadId;

/// Harness: what storage holds, and the sessions each open thread has.
pub struct Harness {
    store: store::HarnessStore,
    operations: core_operations::Operations,
    sessions: Arc<Sessions>,
    projects: Projects,
    catalogs: catalog::Catalogs,
}

impl Harness {
    /// A CLI transcript in the executor's launch environment. Codex discovery
    /// uses disk I/O, so callers do this on a blocking worker.
    pub fn transcript(&self, harness: &str, cwd: &Path, session: &str) -> Option<Transcript> {
        match harness {
            policy::CLAUDE_CODE => {
                let spec = self.sessions.adapter.process_spec(cwd);
                let home_var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
                let config = spec
                    .env
                    .iter()
                    .rev()
                    .find(|(name, _)| name == "CLAUDE_CONFIG_DIR")
                    .map(|(_, value)| PathBuf::from(value))
                    .or_else(|| {
                        std::env::var_os(home_var).map(|home| PathBuf::from(home).join(".claude"))
                    })?;
                Some(Transcript::claude(&config, cwd, session))
            }
            policy::CODEX => self.sessions.config.codex.as_ref()?.transcript(session),
            _ => None,
        }
    }

    /// The open session's id before Turns has recorded it.
    pub async fn live_session_id(&self, thread: &ThreadId) -> Option<String> {
        self.sessions.live_session_id(thread).await
    }

    /// How many times this daemon run has checked the Codex protocol.
    #[cfg(feature = "test-support")]
    pub fn codex_checks_for_test(&self) -> usize {
        self.sessions.codex_check.checks()
    }

    /// The configured AYLUL profile, without exposing its environment.
    pub fn aylul_profile(&self) -> Result<&str, HarnessError> {
        self.sessions
            .config
            .aylul
            .as_ref()
            .map(|_| "aylul")
            .ok_or(HarnessError::AylulNotConfigured)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn with_owners(
        adapter: Arc<shadows_agent::claude::ClaudeAdapter>,
        storage: Arc<Storage>,
        config: SessionsConfig,
        owners: crate::AylulOwners,
        instructions: core_instructions::Instructions,
        grants: core_grants::Grants,
        operations: core_operations::Operations,
        projects: Projects,
    ) -> Arc<Self> {
        let sessions = Sessions::with_owners(
            adapter,
            storage.clone(),
            config,
            owners,
            instructions,
            grants,
            projects.clone(),
        );
        Arc::new(Self {
            store: store::HarnessStore::with_storage(storage),
            operations,
            sessions,
            projects,
            catalogs: catalog::Catalogs::default(),
        })
    }

    /// Changes the durable harness, then closes the adapter if its kind changed.
    pub async fn set_thread_harness(
        &self,
        command_id: String,
        thread: &ThreadId,
        harness: &str,
    ) -> Result<core_threads::PlanningThread, HarnessError> {
        Projects::known_harness(harness)?;
        let mut conn = self
            .store
            .storage
            .reader()
            .begin()
            .await
            .map_err(StorageError::from)?;
        let context = core_threads::Threads::turn_context_in(&mut conn, thread).await?;
        drop(conn);
        self.projects
            .harness_fits(&context.project_id, harness)
            .await?;
        let before = context.harness;
        let command = core_db::CommandContext::user(
            command_id,
            "thread.harness",
            serde_json::json!({"thread_id": thread, "harness": harness}),
        );
        let updated = self
            .store
            .set_thread_harness(&command, thread, harness)
            .await?;
        if updated.harness != before
            && let Err(error) = self.close_session(thread).await
        {
            tracing::error!(%error, thread_id = %thread, "thread.harness_change_close_failed");
        }
        Ok(updated)
    }

    /// Deletes an agent and closes its live adapters. The one way an agent is
    /// deleted: its adapters are live state this service owns. The tombstone, its
    /// variables and its extension switches go in one write, before any close.
    pub async fn delete_agent(&self, command_id: String, slug: &str) -> Result<(), HarnessError> {
        let agents = self.sessions.owners.agents.clone();
        let owned = slug.to_owned();
        self.store
            .storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    agents.delete_in(conn, command_id, &owned).await?;
                    Ok::<_, HarnessError>(Extensions::remove_agent_in(conn, &owned).await?)
                })
            })
            .await?;
        self.sessions.close_agent(slug).await
    }

    /// Every harness Shadows knows, runnable or not, with the model and effort
    /// last used on it and the account limits it last reported.
    pub async fn list(&self) -> Result<Vec<HarnessInfo>, HarnessError> {
        let mut list = Vec::new();
        for kind in policy::KNOWN {
            let (available, reason) = match self.sessions.harness_available(kind).await {
                Ok(available) => (
                    available,
                    (!available).then(|| Sessions::unavailable_reason(kind).to_string()),
                ),
                Err(HarnessError::HarnessStartFailed(reason)) => (false, Some(reason)),
                Err(error) => return Err(error),
            };
            let remembered = self
                .store
                .remembered_settings(kind)
                .await?
                .map(|(model, effort)| RememberedSettings { model, effort });
            list.push(HarnessInfo {
                kind: kind.to_string(),
                label: Self::label(kind).to_string(),
                available,
                executor: policy::EXECUTOR_HARNESSES.contains(&kind),
                reason,
                remembered,
                limits: self.store.latest_limits(kind).await?,
                modes: policy::modes(kind)
                    .iter()
                    .map(|m| HarnessMode {
                        id: m.id.to_string(),
                        label: m.label.to_string(),
                        description: m.description.to_string(),
                    })
                    .collect(),
                initial_mode: policy::default_mode(kind).map(str::to_string),
                unattended_mode: policy::unattended_mode(kind).map(str::to_string),
            });
        }
        Ok(list)
    }

    /// Opens the thread's harness session and answers what it
    /// offers. Idempotent: an open session answers what it holds.
    pub async fn open_session(&self, thread: &ThreadId) -> Result<SessionChoices, HarnessError> {
        let context = core_threads::Threads::turn_context_in(
            &mut *self
                .store
                .storage
                .reader()
                .begin()
                .await
                .map_err(core_db::StorageError::from)?,
            thread,
        )
        .await?;
        self.check_available(&context).await?;
        self.sessions.open(thread).await?;
        self.apply_idle_mode(thread).await?;
        let offered = self.sessions.offered(thread).await.ok_or_else(|| {
            HarnessError::HarnessStartFailed("the session closed as it opened".into())
        })?;
        self.choices(thread, &offered).await
    }

    /// Sets the thread's session to `model`, opening it first if
    /// it is not open, and answers its choices as `open_session` does. The
    /// harness is checked, then the thread's busyness, before the session is
    /// touched: a running turn's session is not changed. When the
    /// session moves to the model it is set to that model's remembered effort,
    /// if still offered. The change itself writes nothing durable (an
    /// opening it causes issues the thread's grant, as any opening does), and
    /// nothing is remembered: a turn started is.
    pub async fn change_model(
        &self,
        thread: &ThreadId,
        model: &str,
    ) -> Result<SessionChoices, HarnessError> {
        let (harness, opened) = self.open_idle(thread).await?;
        let effort = self.store.remembered(&harness).await?.efforts.remove(model);
        let changed = self
            .sessions
            .change_model(thread, &opened, model, effort.as_deref());
        let offered = changed.await.map_err(|r| refusal("model", model, r))?;
        self.choices(thread, &offered).await
    }

    /// Sets the thread's session to `effort`, exactly as
    /// `change_model` sets a model: same checks in the same order, nothing
    /// durable, nothing remembered. An effort the session's model does not
    /// offer, or one the harness refuses, is SettingNotOffered.
    pub async fn change_effort(
        &self,
        thread: &ThreadId,
        effort: &str,
    ) -> Result<SessionChoices, HarnessError> {
        let (_, opened) = self.open_idle(thread).await?;
        let changed = self.sessions.change_effort(thread, &opened, effort);
        let offered = changed.await.map_err(|r| refusal("effort", effort, r))?;
        self.choices(thread, &offered).await
    }

    /// The order before a person's change: the thread's harness is
    /// available, then no operation is open on it, then its session is opened.
    /// Answers the harness kind and the open session.
    async fn open_idle(&self, thread: &ThreadId) -> Result<(String, OpenSession), HarnessError> {
        let context = core_threads::Threads::turn_context_in(
            &mut *self
                .store
                .storage
                .reader()
                .begin()
                .await
                .map_err(core_db::StorageError::from)?,
            thread,
        )
        .await?;
        self.check_idle(thread, &context).await?;
        let opened = self.sessions.open(thread).await?;
        Ok((
            preference_key(&context.harness, context.profile.as_deref()),
            opened,
        ))
    }

    async fn check_available(
        &self,
        context: &core_threads::TurnContext,
    ) -> Result<(), HarnessError> {
        self.sessions.check_context(context).await?;
        if !self.sessions.harness_available(&context.harness).await? {
            return Err(HarnessError::HarnessUnavailable(context.harness.clone()));
        }
        Ok(())
    }

    pub async fn check_idle(
        &self,
        thread: &ThreadId,
        context: &core_threads::TurnContext,
    ) -> Result<(), HarnessError> {
        self.check_available(context).await?;
        if self.operations.thread_is_busy(thread).await? {
            return Err(HarnessError::ThreadBusy);
        }
        Ok(())
    }

    /// Closes the thread's open session, if it has one: its adapter's
    /// tree is ended and its grant revoked. Turns calls it after thread removal.
    pub async fn close_session(&self, thread: &ThreadId) -> std::io::Result<()> {
        self.sessions.terminate(thread).await
    }

    /// Every change to any thread's offer, as it happens. `Events` takes it
    /// for each subscriber, before the journal is read.
    pub fn watch_options(&self) -> broadcast::Receiver<(ThreadId, Offered)> {
        self.sessions.watch_options()
    }

    /// The thread's latest `/` list, if its open session sent one.
    pub fn commands_of(&self, thread: &ThreadId) -> Option<Vec<SlashCommand>> {
        self.sessions.commands.get(thread)
    }

    /// Every change to any thread's `/` list, as it happens. `Events` takes
    /// it for each subscriber, before the journal is read.
    pub fn watch_commands(&self) -> broadcast::Receiver<(ThreadId, Vec<SlashCommand>)> {
        self.sessions.commands.subscribe()
    }

    /// The account limits the thread's harness last reported, which a
    /// turn's watcher recorded before it published the usage that asks. `None`
    /// when unknown, or when the thread or the limits cannot be read.
    pub async fn limits_of(&self, thread: &ThreadId) -> Option<AccountLimits> {
        let context = core_threads::Threads::turn_context_in(
            &mut *self.store.storage.reader().begin().await.ok()?,
            thread,
        )
        .await
        .ok()?;
        self.store
            .latest_limits(&context.harness)
            .await
            .ok()
            .flatten()
    }

    /// What a client is offered on `thread`: the session's choices after the
    /// policy of the thread's harness and its project's allowed modes.
    /// `Events` calls it for each offer it delivers.
    pub async fn choices(
        &self,
        thread: &ThreadId,
        offered: &Offered,
    ) -> Result<SessionChoices, HarnessError> {
        let context = core_threads::Threads::turn_context_in(
            &mut *self
                .store
                .storage
                .reader()
                .begin()
                .await
                .map_err(core_db::StorageError::from)?,
            thread,
        )
        .await?;
        let allowed = self
            .projects
            .allowed_modes(&context.project_id, &context.harness)
            .await?;
        let mut choices = offered.for_client(&context.harness, &allowed);
        let slot = self.sessions.slot(thread).await;
        let live = slot.lock().await;
        if let Some(item) = live.as_ref() {
            choices.capabilities = item.opened.connection().prompt_capabilities();
        }
        // A busy session has not applied a deferred pick. An idle session's
        // reported mode can differ because its model moved it.
        if live.as_ref().is_some_and(|item| item.events.is_none())
            || self.operations.thread_is_busy(thread).await?
        {
            choices.current.mode = self.selected_mode(thread).await?;
        }
        Ok(choices)
    }
}

/// A refused change of `what` to `id`, as a caller meets it.
fn refusal(what: &str, id: &str, refused: SettingRefused) -> HarnessError {
    let not_offered = |detail| HarnessError::SettingNotOffered {
        what: what.into(),
        id: id.into(),
        detail,
    };
    match refused {
        SettingRefused::NotOffered => not_offered(None),
        SettingRefused::Harness(message) => not_offered(Some(message)),
        SettingRefused::Lease(LeaseError::Busy) => HarnessError::ThreadBusy,
        SettingRefused::Lease(e @ LeaseError::Closed) => {
            HarnessError::HarnessStartFailed(e.to_string())
        }
    }
}

fn preference_key(harness: &str, profile: Option<&str>) -> String {
    if harness == policy::AYLUL {
        format!("aylul:{}", profile.unwrap_or("aylul"))
    } else {
        harness.into()
    }
}
