//! Owning the live adapter cache at session opening.
use super::assistant::Opening;
use super::commands::Commands;
use super::offers::Offers;
use super::sessions::{OpenError, OpenSession, Sessions};
use crate::Forget;
use crate::executor::ExecutorSession;
use core_threads::ThreadId;
use project_environment::EnvironmentValues;
use shadows_agent::codex::CodexProgram;
use shadows_agent::events::HarnessEvent;
use shadows_agent::{
    AccountKey,
    connection::{ConnectionError, ManagedConnection, SessionStart},
    policy,
};
use shadows_process::{self as process, ProcessHandle};
use std::collections::HashMap;
use std::sync::{Arc, atomic::Ordering};
use tokio::{
    sync::{Mutex, mpsc},
    time::Instant,
};

pub(super) struct Live {
    pub(super) handle: ProcessHandle,
    pub(super) opened: OpenSession,
    /// `None` while a turn or setting change has taken them.
    pub(super) events: Option<mpsc::UnboundedReceiver<HarnessEvent>>,
    pub(super) last_used: Instant,
    pub(super) window: Option<u32>,
    /// The project values and switches it was opened with.
    stamp: String,
    /// A failed replacement stays owned for cleanup but must not serve another prompt.
    usable: bool,
}

/// One thread's place in `Sessions`: empty until an adapter opens, and while
/// one is replaced. Its own lock is held through an opening, a close or a
/// stop; the map's lock only while a slot is found or added. A slot
/// is never removed, so two callers can never hold two slots for one thread.
pub(super) type Slot = Arc<Mutex<Option<Live>>>;

pub(super) type LiveMap = Mutex<HashMap<ThreadId, Slot>>;

impl Sessions {
    /// The values the thread's project gives its agents. AYLUL's agents have their own. What
    /// cannot be read opens the session without it: a person locked out of one secret still
    /// talks to their Planner.
    async fn project_values(&self, context: &core_threads::TurnContext) -> EnvironmentValues {
        if context.harness == policy::AYLUL {
            return EnvironmentValues::default();
        }
        match self.owners.environment.values(&context.project_id).await {
            Ok(values) => values,
            Err(error) => {
                tracing::warn!(project_id = %context.project_id, %error,
                    "sessions.project_values_unread");
                EnvironmentValues::default()
            }
        }
    }

    pub(super) async fn live_session_id(&self, thread: &ThreadId) -> Option<String> {
        let slot = self.live.lock().await.get(thread)?.clone();
        let live = slot.lock().await;
        live.as_ref()
            .filter(|live| live.usable)
            .map(|live| live.opened.session_id.clone())
    }

    /// The session the thread holds now, if it can still serve a prompt.
    pub(super) async fn live_opened(&self, thread: &ThreadId) -> Option<OpenSession> {
        let slot = self.live.lock().await.get(thread)?.clone();
        let mut live = slot.lock().await;
        let item = live.as_mut()?;
        let serves =
            item.usable && !item.handle.has_exited() && !item.opened.connection.is_closed();
        serves.then(|| item.opened.clone())
    }

    pub(super) async fn open_live(
        &self,
        thread: &ThreadId,
        has_images: bool,
    ) -> Result<OpenSession, OpenError> {
        self.open_selected(thread, has_images, None).await
    }

    pub(super) async fn open_selected(
        &self,
        thread: &ThreadId,
        has_images: bool,
        replacement: Option<(&OpenSession, &shadows_agent::choices::Offered)>,
    ) -> Result<OpenSession, OpenError> {
        let slot = self.slot(thread).await;
        let mut live = slot.lock().await;
        // Deletion commits before Stop/close. Even a cached adapter cannot
        // make a removed thread available to a new opening in that interval.
        let context = core_threads::Threads::turn_context_in(
            &mut *self
                .storage
                .reader()
                .begin()
                .await
                .map_err(core_db::StorageError::from)?,
            thread,
        )
        .await?;
        self.check_context(&context).await?;
        // Before a cached reuse, a replacement or any process: an executor thread
        // whose attempt is gone must not start an adapter only to be refused later.
        let executor = (self.setups)
            .executor_for_open(thread, context.kind)
            .map_err(OpenError::Start)?;
        let values = self.project_values(&context).await;
        let stamp = format!(
            "{}|{}",
            values.stamp(),
            self.setups.add_ons.stamp(&context.project_id).await
        );
        let preference = super::preference_key(&context.harness, context.profile.as_deref());
        let store = super::store::HarnessStore::with_storage(self.storage.clone());
        let mut fallback = None;
        loop {
            let replacement = fallback
                .as_ref()
                .map(|(opened, offered)| (opened, offered))
                .or(replacement);
            let mut resume = None;
            if let Some((expected, offered)) = replacement {
                let current = live
                    .as_mut()
                    .filter(|item| item.opened.generation == expected.generation)
                    .ok_or_else(|| OpenError::Start("the harness session closed".into()))?;
                let Some(snapshot) = &expected.aylul_usage else {
                    return Ok(expected.clone());
                };
                let provider = self
                    .owners
                    .providers
                    .provider(&snapshot.provider_slug)
                    .await?;
                let window = super::Harness::model_window(
                    &provider,
                    crate::model_name(&offered.current.model),
                )?;
                if current.window == Some(window) {
                    return Ok(expected.clone());
                }
                // A public change holds the events; a setup fallback has not exposed its session.
                if current.events.is_some() && fallback.is_none() {
                    return Err(OpenError::Start("the harness session is not leased".into()));
                }
                resume = Some(expected.session_id.clone());
                current.usable = false;
                current.opened.generation = self.generations.fetch_add(1, Ordering::Relaxed);
                current.opened.connection.refuse_held("closed").await;
                Self::stop_handle(&mut current.handle)
                    .await
                    .map_err(|error| OpenError::Start(error.to_string()))?;
                *live = None;
                self.forget(thread).await;
            }
            let mut remembered = store.remembered(&preference).await?;
            if let Some((opened, offered)) = replacement
                && opened.provider.is_some()
            {
                // A replaced session keeps its service, and `choose` starts there.
                self.pick(thread, &offered.current.model);
            }
            // Before anything is closed: a model that cannot run leaves the session as it is.
            let chosen = self.choose(thread, &context, &remembered).await?;
            if let Some(current) = live.as_mut() {
                // A variable or a secret the person just set reaches the conversation that
                // asked for it: an idle session opened without it is opened again, resumed.
                let outdated = (current.stamp != stamp || self.leaves(thread, &current.opened))
                    && current.events.is_some()
                    && current.opened.connection.held_permissions().is_empty()
                    && !self.tasks.running(thread);
                if current.usable
                    && !outdated
                    && !current.handle.has_exited()
                    && !current.opened.connection.is_closed()
                {
                    super::Harness::check_images(current.opened.connection(), has_images)?;
                    current.last_used = Instant::now();
                    return Ok(current.opened.clone());
                }
                current.opened.connection.refuse_held("closed").await;
                Self::stop_handle(&mut current.handle)
                    .await
                    .map_err(|e| OpenError::Start(format!("could not close dead adapter: {e}")))?;
                *live = None;
                self.forget(thread).await;
            }
            if context.harness == policy::CLAUDE_CODE {
                if let (Some(model), Some(effort)) = (&chosen.model, chosen.effort) {
                    remembered.efforts.insert(model.clone(), effort);
                }
                remembered.model = chosen.model;
            }
            let moves_from = chosen.moves_from;
            // A fork's first opening forks the source's session; once
            // the fork's first turn has recorded its own, it resumes that.
            let (how, start) = match (
                resume.or_else(|| context.harness_session_id.clone()),
                context.fork_session_id.clone(),
            ) {
                _ if moves_from.is_some() => ("new", SessionStart::New),
                (Some(id), _) => ("resume", SessionStart::Resume(id)),
                (None, Some(source)) => ("fork", SessionStart::Fork(source)),
                (None, None) => ("new", SessionStart::New),
            };
            let default_mode = policy::default_mode(&context.harness).ok_or_else(|| {
                OpenError::Start(format!("no mode policy for harness {}", context.harness))
            })?;
            if let Some((_, offered)) = replacement {
                remembered.model = Some(offered.current.model.clone());
                if let Some(effort) = &offered.current.effort {
                    remembered
                        .efforts
                        .insert(offered.current.model.clone(), effort.clone());
                }
            }
            let Opening {
                cwd,
                mut setup,
                acp_spec,
                aylul_models,
                aylul_usage,
                window,
            } = self
                .opening(
                    thread,
                    &context,
                    remembered.model.as_deref(),
                    chosen.provider,
                )
                .await?;
            if let Some((models, default)) = &aylul_models {
                if !remembered
                    .model
                    .as_ref()
                    .is_some_and(|m| models.contains(m))
                {
                    remembered.model = Some(default.clone());
                }
                self.offers
                    .restrict_models(thread, models.clone(), default.clone());
            }
            let selected_model = aylul_models.as_ref().and(remembered.model.clone());
            let is_codex = context.harness == policy::CODEX;
            let checked = if is_codex {
                Some(self.codex_checked().await.map_err(OpenError::Env)?)
            } else {
                None
            };
            let mut spec = if let Some(spec) = acp_spec {
                spec
            } else {
                let program = self
                    .config
                    .codex
                    .as_ref()
                    .ok_or_else(|| OpenError::Start("Codex is not configured".into()))?;
                setup = self
                    .setups
                    .for_opening(
                        thread,
                        &context.project_id,
                        context.kind,
                        context.design_origin.as_ref(),
                        &context.harness,
                        &cwd,
                    )
                    .await
                    .map_err(OpenError::Start)?;
                match program.process_spec(&cwd, &setup) {
                    Ok(spec) => spec,
                    Err(error) => {
                        self.forget(thread).await;
                        return Err(OpenError::Start(error.to_string()));
                    }
                }
            };
            // First, so what the harness sets for itself wins over a project's value.
            spec.env.splice(0..0, values.for_agents());
            if is_codex {
                CodexProgram::keep_project_env(&mut spec);
            }
            #[cfg(feature = "test-support")]
            self.spawned
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let mut handle = match process::spawn(spec) {
                Ok(handle) => handle,
                Err(error) => {
                    self.forget(thread).await;
                    return Err(OpenError::Start(error.to_string()));
                }
            };
            let (tx, rx) = mpsc::unbounded_channel();
            let events = Offers::intercept(self.offers.clone(), thread.clone(), tx);
            let events = super::Harness::keep_titles(self.storage.clone(), thread.clone(), events);
            let events = Commands::keep_commands(self.commands.clone(), thread.clone(), events);
            let events = super::tasks::Tasks::intercept(self.tasks.clone(), thread.clone(), events);
            // Only a session on a provider is ever told it, so every session passes here.
            let events = super::route::without_auto_notice(events);
            let claude = context.harness == policy::CLAUDE_CODE && aylul_usage.is_none();
            let events = super::route::notes_as_words(claude, events);
            let mut image_refusal = None;
            let mut expired: Option<String> = None;
            let deadline = Instant::now() + self.config.setup_wait;
            let setup = async {
                let connection = tokio::time::timeout_at(
                    deadline,
                    ManagedConnection::open(
                        &mut handle,
                        checked.as_ref().map(|checked| checked.version.as_str()),
                        // AYLUL's and the Planner's requests wait for the person; an
                        // executor runs unattended in its harness's executor mode, and what
                        // it still asks is refused.
                        if context.harness == policy::AYLUL
                            || context.kind == core_threads::ThreadKind::Planning
                        {
                            shadows_agent::acp::PermissionPolicy::Ask
                        } else {
                            shadows_agent::acp::PermissionPolicy::Refuse
                        },
                        events,
                    ),
                )
                .await
                .map_err(|_| "harness setup timed out".to_string())?;
                let connection = match connection {
                    Ok(connection) => connection,
                    Err(error) => {
                        self.forget_codex_check_if_changed(&error).await;
                        return Err(error.to_string());
                    }
                };
                if let Err(error) = super::Harness::check_images(&connection, has_images) {
                    let reason = error.to_string();
                    image_refusal = Some(error);
                    return Err(reason);
                }
                let selected_mode = match replacement {
                    Some((_, offered)) => offered.current.mode.clone(),
                    None => super::store::HarnessStore::with_storage(self.storage.clone())
                        .opening_mode(thread)
                        .await
                        .map_err(|e| e.to_string())?,
                };
                let setup = if context.harness == policy::AYLUL || is_codex {
                    setup
                } else {
                    self.setups
                        .for_opening(
                            thread,
                            &context.project_id,
                            context.kind,
                            context.design_origin.as_ref(),
                            &context.harness,
                            &cwd,
                        )
                        .await?
                };
                // A request still waiting at the deadline answers nothing; what the
                // harness last logged is then the only reason there is.
                let said = connection.clone();
                let tools = match context.design_origin {
                    Some(origin) => core_grants::Grants::designer_tools(origin),
                    None => core_grants::Grants::tools_for(
                        executor
                            .as_ref()
                            .map_or(core_grants::GrantKind::Thread, ExecutorSession::grant),
                    ),
                };
                // Grant issuance must finish before a timeout can revoke its held grant.
                let opened = tokio::time::timeout_at(deadline, async {
                    let (how, session) =
                        match connection.start_session(&cwd, start, &setup, tools).await {
                            // The harness deleted the stored conversation (Claude Code
                            // removes old transcripts): the thread goes on in a new
                            // session on this connection, and its next turn carries
                            // the context again (`forget_heard`, below).
                            Err(ConnectionError::SessionNotFound(gone)) => {
                                tracing::warn!(thread_id = %thread, session_id = %gone,
                                    "sessions.resume_not_found");
                                let session = connection
                                    .start_session(&cwd, SessionStart::New, &setup, tools)
                                    .await
                                    .map_err(|e| e.to_string())?;
                                expired = Some(gone);
                                ("new", session)
                            }
                            other => (how, other.map_err(|e| e.to_string())?),
                        };
                    let opened = OpenSession {
                        session_id: session.session_id,
                        provider: aylul_usage
                            .as_ref()
                            .filter(|_| context.harness == policy::CLAUDE_CODE)
                            .map(|usage: &super::AylulUsageSnapshot| usage.provider_slug.clone()),
                        aylul_usage,
                        how,
                        connection,
                        generation: self.generations.fetch_add(1, Ordering::Relaxed),
                        account: None,
                    };
                    let mut offered = self.offers.record(thread, &session.options);
                    if let Some((models, default)) = &aylul_models {
                        if !models.iter().all(|id| offered.offers_model(id)) {
                            return Err("adapter did not offer all provider models".into());
                        }
                        if !models.contains(&session.options.current.model) {
                            offered = self
                                .set_option(thread, &opened, &offered.ids.model, default)
                                .await
                                .map_err(|e| e.to_string())?;
                        }
                    }
                    let opening_mode = if offered.offers_mode(&selected_mode) {
                        selected_mode.as_str()
                    } else {
                        super::store::HarnessStore::with_storage(self.storage.clone())
                            .forget_mode(thread)
                            .await
                            .map_err(|error| error.to_string())?;
                        default_mode
                    };
                    self.apply_opening_settings(thread, &opened, offered, opening_mode, remembered)
                        .await
                        .map_err(|e| e.to_string())?;
                    Ok::<_, String>(opened)
                })
                .await
                .unwrap_or_else(|_| {
                    Err(match said.last_error() {
                        Some(reason) => {
                            format!("harness setup timed out; the harness logged: {reason}")
                        }
                        None => "harness setup timed out".into(),
                    })
                })?;
                if let Some(expired) = expired.take() {
                    let session = opened.session_id.clone();
                    self.forget_heard(thread, Forget::SessionExpired { expired, session })
                        .await
                        .map_err(|e| e.to_string())?;
                }
                Ok(opened)
            };
            // Beside the opening, so the account costs a Claude opening no time.
            let claude = async {
                if is_codex || aylul_models.is_some() {
                    return None;
                }
                self.signed_in(policy::CLAUDE_CODE).await
            };
            let (setup, claude) = tokio::join!(setup, claude);
            let mut opened = match setup {
                Ok(opened) => opened,
                Err(error) => {
                    self.forget(thread).await;
                    if let Err(cleanup) = Self::stop_handle(&mut handle).await {
                        tracing::error!(%cleanup, "sessions.failed_open_cleanup");
                    }
                    return Err(match image_refusal {
                        Some(refusal) => OpenError::Env(refusal),
                        None => OpenError::Start(error),
                    });
                }
            };
            opened.account = match &opened.aylul_usage {
                Some(usage) => Some(AccountKey::of_provider(&usage.provider_slug)),
                None if is_codex => self.account_now(&opened).await,
                None => claude,
            };
            match &opened.provider {
                Some(provider) => {
                    // Without it a restart would look for this session on the account.
                    if let Err(error) = store
                        .keep_session_provider(&opened.session_id, provider)
                        .await
                    {
                        self.forget(thread).await;
                        if let Err(cleanup) = Self::stop_handle(&mut handle).await {
                            tracing::error!(%cleanup, "sessions.failed_open_cleanup");
                        }
                        return Err(error.into());
                    }
                }
                None => {
                    self.saw_account(&context.harness, opened.account.as_ref())
                        .await;
                }
            }
            // A first turn that a crash or a forced stop cut left no session to resume: the new
            // one is told what was said. A move tells it once a turn runs on it.
            if opened.how == "new" && moves_from.is_none() {
                match self.said_before(thread).await {
                    Ok(said) => self.setups.hand_over(thread, said),
                    Err(error) => {
                        tracing::error!(thread_id = %thread, %error, "sessions.said_before_unread");
                    }
                }
            }
            self.routes.moved(thread, moves_from);
            *live = Some(Live {
                handle,
                opened: opened.clone(),
                events: Some(rx),
                last_used: Instant::now(),
                window,
                stamp: stamp.clone(),
                usable: true,
            });
            if let Some(selected) = selected_model
                && let Some(offered) = self.offers.get(thread)
                && offered.current.model != selected
            {
                if fallback.is_some() {
                    let current = live.as_mut().expect("opened adapter");
                    current.usable = false;
                    current.opened.generation = self.generations.fetch_add(1, Ordering::Relaxed);
                    current.opened.connection.refuse_held("closed").await;
                    Self::stop_handle(&mut current.handle)
                        .await
                        .map_err(|error| OpenError::Start(error.to_string()))?;
                    *live = None;
                    self.forget(thread).await;
                    return Err(OpenError::Start(
                        "the harness did not keep its accepted model".into(),
                    ));
                }
                // Match the accepted model's process limits before exposing the session.
                fallback = Some((opened, offered));
                continue;
            }
            return Ok(opened);
        }
    }
}
