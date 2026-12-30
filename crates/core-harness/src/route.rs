//! One job: whether a thread's session runs on the account its CLI is signed in to or on a
//! saved provider, and moving it from one to the other.
//!
//! A CLI session's transcript holds what its own service signed, and another service may refuse
//! it. So a conversation that moves starts a new CLI session there, which is told what was said.
use super::assistant::Opening;
use super::sessions::{OpenError, Sessions};
use super::store::{HarnessStore, Remembered};
use super::{AylulUsageSnapshot, OpenSession};
use crate::provider_home::PersonConfig;
use crate::provider_model::{provider_model_id, provider_of, split_provider_model};
use crate::{Forget, HarnessError};
use core_providers::Provider;
use core_threads::{ThreadId, ThreadKind, Threads, TurnContext};
use shadows_agent::choices::Choice;
use shadows_agent::events::HarnessEvent;
use shadows_agent::profile::ClaudeProfile;
use shadows_agent::{connection::SessionSetup, policy};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// How much of a conversation a session that takes it over is told.
const TOLD: usize = 24_000;
const TOLD_EACH: usize = 4_000;

#[derive(Default)]
pub(super) struct Routes {
    /// The model last asked of each thread, which its next opening starts on.
    picks: Mutex<HashMap<ThreadId, String>>,
    /// A thread's recorded session, while the open one took its place and no turn ran yet.
    moved: Mutex<HashMap<ThreadId, String>>,
}

/// Where a Claude Code session opens.
#[derive(Default)]
pub(super) struct Chosen {
    /// `None` runs on the account the CLI is signed in to.
    pub(super) provider: Option<Provider>,
    /// The model to start on; `None` leaves the CLI's own.
    pub(super) model: Option<String>,
    pub(super) effort: Option<String>,
    /// The thread's session is another service's: the opening starts a new one.
    pub(super) moves_from: Option<String>,
}

impl Routes {
    fn pick(&self, thread: &ThreadId) -> Option<String> {
        self.picks.lock().expect("picks").get(thread).cloned()
    }
    pub(super) fn moved(&self, thread: &ThreadId, from: Option<String>) {
        let mut moved = self.moved.lock().expect("moves");
        match from {
            Some(from) => moved.insert(thread.clone(), from),
            None => moved.remove(thread),
        };
    }
}

impl Sessions {
    /// The next opening of `thread` starts on `model`, and an idle session elsewhere is
    /// replaced. Answers what was asked before, for `unpick`.
    pub(super) fn pick(&self, thread: &ThreadId, model: &str) -> Option<String> {
        let mut picks = self.routes.picks.lock().expect("picks");
        picks.insert(thread.clone(), model.to_owned())
    }

    pub(super) fn unpick(&self, thread: &ThreadId, before: Option<String>) {
        let mut picks = self.routes.picks.lock().expect("picks");
        match before {
            Some(model) => picks.insert(thread.clone(), model),
            None => picks.remove(thread),
        };
    }

    /// Whether the model asked of `thread` runs somewhere else than `opened`.
    pub(super) fn leaves(&self, thread: &ThreadId, opened: &OpenSession) -> bool {
        self.routes
            .pick(thread)
            .is_some_and(|model| !opened.runs(&model))
    }

    /// The service and the model `thread` opens on, in this order: what was asked of it, where
    /// its conversation is, the default of its role, what was used last.
    pub(super) async fn choose(
        &self,
        thread: &ThreadId,
        context: &TurnContext,
        remembered: &Remembered,
    ) -> Result<Chosen, OpenError> {
        if context.harness != policy::CLAUDE_CODE {
            return Ok(Chosen::default());
        }
        let store = HarnessStore::with_storage(self.storage.clone());
        let recorded = context
            .harness_session_id
            .clone()
            .or_else(|| context.fork_session_id.clone());
        let held = match &recorded {
            Some(session) => store.session_provider(session).await?,
            None => None,
        };
        let last = store.last_model(thread).await?;
        let mut effort = None;
        let wanted = match self.routes.pick(thread) {
            Some(model) => Some(model),
            None if recorded.is_some() || last.is_some() => {
                let at = match &recorded {
                    Some(_) => held.as_deref(),
                    None => last.as_deref().and_then(provider_of),
                };
                [remembered.model.clone(), last.clone()]
                    .into_iter()
                    .flatten()
                    .find(|model| provider_of(model) == at)
            }
            None => {
                let role = super::Role::of(context.kind, context.design_origin.is_some());
                let default = store.role_model(&context.project_id, role).await?;
                match default.filter(|choice| choice.harness == context.harness) {
                    Some(choice) if self.still_offered(&choice.model).await? => {
                        effort = choice.effort;
                        Some(choice.model)
                    }
                    _ => match remembered.model.clone() {
                        Some(model) if self.still_offered(&model).await? => Some(model),
                        _ => None,
                    },
                }
            }
        };
        let slug = match &wanted {
            Some(model) => provider_of(model).map(str::to_owned),
            None => held.clone(),
        };
        let provider = match &slug {
            Some(slug) => Some(self.provider_ready(slug, wanted.as_deref()).await?),
            None => None,
        };
        let model = wanted.or_else(|| {
            let provider = provider.as_ref()?;
            let first = provider.models.first()?;
            Some(provider_model_id(&provider.slug, &first.id))
        });
        Ok(Chosen {
            moves_from: recorded.filter(|_| slug != held),
            provider,
            model,
            effort,
        })
    }

    /// The saved provider with its key there and `model` among its models.
    async fn provider_ready(
        &self,
        slug: &str,
        model: Option<&str>,
    ) -> Result<Provider, HarnessError> {
        let gone = |detail: String| HarnessError::SettingNotOffered {
            what: "model".into(),
            id: model.unwrap_or(slug).into(),
            detail: Some(detail),
        };
        let provider = match self.owners.providers.provider(slug).await {
            Err(core_providers::ProvidersError::NotFound(_)) => {
                return Err(gone(format!(
                    "the provider {slug} was removed. Choose another model."
                )));
            }
            other => other?,
        };
        if !provider.key_set {
            return Err(HarnessError::AylulKeyMissing(provider.name));
        }
        if let Some((_, name)) = model.and_then(split_provider_model)
            && !provider.models.iter().any(|m| m.id == name)
        {
            return Err(gone(format!(
                "{} no longer lists {name}. Choose another model.",
                provider.name
            )));
        }
        Ok(provider)
    }

    /// Whether a default or a remembered model still runs: one whose provider went is passed
    /// over, since nobody asked for it now.
    async fn still_offered(&self, model: &str) -> Result<bool, HarnessError> {
        let Some(slug) = provider_of(model) else {
            return Ok(true);
        };
        match self.provider_ready(slug, Some(model)).await {
            Ok(_) => Ok(true),
            Err(HarnessError::SettingNotOffered { .. } | HarnessError::AylulKeyMissing(_)) => {
                tracing::info!(model, "sessions.provider_model_gone: passed over");
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    /// Every model of every saved provider that has a key.
    pub(super) async fn provider_choices(&self) -> Result<Vec<Choice>, HarnessError> {
        let providers = self.owners.providers.providers().await?;
        Ok(providers
            .into_iter()
            .filter(|provider| provider.key_set)
            .flat_map(|provider| {
                let name = provider.label.clone().unwrap_or(provider.name);
                let slug = provider.slug;
                provider.models.into_iter().map(move |model| Choice {
                    id: provider_model_id(&slug, &model.id),
                    label: model.id,
                    description: None,
                    enabled: true,
                    reason: None,
                    provider: Some(name.clone()),
                })
            })
            .collect())
    }

    /// Where a session calls its provider: this daemon, which adds the key.
    pub(super) fn relay_address(&self) -> Result<String, OpenError> {
        self.config
            .mcp_url
            .as_deref()
            .and_then(|url| url.strip_suffix("/mcp"))
            .map(|origin| format!("{origin}{}", crate::RELAY_PATH))
            .ok_or_else(|| OpenError::Start("Shadows serves no address for providers".into()))
    }

    /// Claude Code in the project's folder with `provider` as its API, the project's setup as
    /// any session has it, and a configuration folder without the person's sign-in.
    pub(super) async fn provider_opening(
        &self,
        thread: &ThreadId,
        cwd: PathBuf,
        provider: Provider,
        model: &str,
    ) -> Result<Opening, OpenError> {
        let relay = self.relay_address()?;
        let names: Vec<String> = provider.models.iter().map(|m| m.id.clone()).collect();
        let person = PersonConfig::find();
        let plugins = person.as_ref().map(|person| person.dir.join("plugins"));
        let home = self
            .homes
            .write_provider_home(&self.config.catalog_root, person, &provider.slug, &names)
            .await?;
        let window = super::Harness::model_window(&provider, model)?;
        let mut env = vec![("ANTHROPIC_BASE_URL".into(), relay)];
        // The CLI writes titles and summaries, runs subagents and judges `auto` on models it
        // names by these; left out, each would ask for a Claude model.
        for name in [
            "ANTHROPIC_MODEL",
            "ANTHROPIC_DEFAULT_OPUS_MODEL",
            "ANTHROPIC_DEFAULT_SONNET_MODEL",
            "ANTHROPIC_DEFAULT_HAIKU_MODEL",
            "ANTHROPIC_DEFAULT_FABLE_MODEL",
            "ANTHROPIC_SMALL_FAST_MODEL",
            "CLAUDE_CODE_SUBAGENT_MODEL",
        ] {
            env.push((name.into(), model.to_owned()));
        }
        // A repository's settings may name another address or key; the CLI then ignores them.
        env.push(("CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST".into(), "1".into()));
        env.push((
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".into(),
            "1".into(),
        ));
        env.extend(super::assistant::window_env(window));
        if let Some(plugins) = plugins.filter(|dir| dir.is_dir()) {
            env.push((
                "CLAUDE_CODE_PLUGIN_CACHE_DIR".into(),
                plugins.to_string_lossy().into_owned(),
            ));
        }
        let profile = ClaudeProfile::new(provider.slug.clone(), home, env);
        let pass = self.passes.issue(thread, &provider.slug);
        let spec = self
            .adapter
            .process_spec_with(&cwd, Some(&profile), &[], Some(&pass))
            .map_err(|_| HarnessError::AylulKeyMissing(provider.name.clone()))?;
        let ids = names
            .iter()
            .map(|name| provider_model_id(&provider.slug, name))
            .collect();
        Ok(Opening {
            cwd,
            setup: SessionSetup::default(),
            acp_spec: Some(spec),
            aylul_usage: Some(AylulUsageSnapshot {
                agent_slug: "Planner".into(),
                provider_slug: provider.slug.clone(),
                provider_name: provider.name,
                label: provider.label,
                preset: provider.preset,
            }),
            aylul_models: Some((ids, provider_model_id(&provider.slug, model))),
            window: Some(window),
        })
    }

    /// A turn is about to run on the session that took a moved conversation over: from here it
    /// is the thread's, and the turn tells it what was said.
    pub(super) async fn settle_move(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
    ) -> Result<(), HarnessError> {
        let moved = self
            .routes
            .moved
            .lock()
            .expect("moves")
            .get(thread)
            .cloned();
        let Some(expired) = moved else { return Ok(()) };
        let session = opened.session_id.clone();
        self.forget_heard(thread, Forget::SessionExpired { expired, session })
            .await?;
        self.routes.moved(thread, None);
        self.setups
            .hand_over(thread, self.said_before(thread).await?);
        Ok(())
    }

    /// The configuration folder `session`'s transcript is in, when a provider's holds it.
    pub(super) fn provider_transcript(
        &self,
        cwd: &Path,
        session: &str,
    ) -> Option<shadows_agent::Transcript> {
        std::fs::read_dir(crate::provider_home::root(&self.config.catalog_root))
            .ok()?
            .flatten()
            .map(|home| shadows_agent::Transcript::claude(&home.path(), cwd, session))
            .find(shadows_agent::Transcript::exists)
    }
}

impl OpenSession {
    /// Only Claude Code on the account or on a provider changes service; Codex and an AYLUL
    /// agent keep theirs.
    pub(crate) fn can_move(&self) -> bool {
        use shadows_agent::connection::ManagedConnection::Acp;
        matches!(self.connection(), Acp(_))
            && (self.provider.is_some() || self.aylul_usage.is_none())
    }

    /// Whether this session can run `model`: it is of the service the session opened on.
    pub(crate) fn runs(&self, model: &str) -> bool {
        provider_of(model) == self.provider.as_deref()
    }
}

/// Claude Code says this in each session on another company's model, as if the agent had written
/// it. Settings, Providers says it once, so the conversation is spared it.
const AUTO_NOTICE: &str = "**Warning:** We're changing auto mode to no longer charge";

pub(super) fn without_auto_notice(
    next: impl Fn(HarnessEvent) + Clone + Send + Sync + 'static,
) -> impl Fn(HarnessEvent) + Clone + Send + Sync + 'static {
    move |event| match &event {
        HarnessEvent::Chunk { text, .. } if text.trim_start().starts_with(AUTO_NOTICE) => {
            tracing::debug!("sessions.auto_notice");
        }
        _ => next(event),
    }
}

/// What Claude's own models say between two steps comes as a thought: on the account (`claude`) it
/// is an ordinary message. Anywhere else a thought may be the model's reasoning, never shown.
pub(super) fn notes_as_words(
    claude: bool,
    next: impl Fn(HarnessEvent) + Clone + Send + Sync + 'static,
) -> impl Fn(HarnessEvent) + Clone + Send + Sync + 'static {
    move |event| match event {
        HarnessEvent::Note { message_id, text } if claude => {
            next(HarnessEvent::Chunk { message_id, text });
        }
        HarnessEvent::Note { .. } => {}
        _ => next(event),
    }
}

impl Sessions {
    /// What was said in `thread`, for a session that takes its conversation over.
    pub(super) async fn said_before(
        &self,
        thread: &ThreadId,
    ) -> Result<Option<String>, core_db::StorageError> {
        let mut read = self.storage.reader().begin().await?;
        let said = Threads::latest_messages_in(&mut read, thread, 80).await?;
        Ok(handover(&said))
    }
}

/// The conversation's end, newest messages first to be kept, in the order they were said.
fn handover(said: &[core_threads::ThreadEntry]) -> Option<String> {
    let mut kept = Vec::new();
    let mut size = 0;
    for entry in said.iter().rev() {
        let by = entry.told_as();
        let mut body: String = entry.body.chars().take(TOLD_EACH).collect();
        if body.len() < entry.body.len() {
            body.push_str(" [cut]");
        }
        size += body.len();
        if size > TOLD {
            break;
        }
        kept.push(format!("{by}: {body}"));
    }
    if kept.is_empty() {
        return None;
    }
    let left_out = if kept.len() < said.len() {
        " Earlier messages are left out."
    } else {
        ""
    };
    kept.reverse();
    Some(format!(
        "[Shadows] Your session is new, but this conversation is not. \
         These are its latest messages, oldest first; go on from them.{left_out}\n\n{}",
        kept.join("\n\n")
    ))
}

impl super::Role {
    pub(crate) fn of(kind: ThreadKind, designer: bool) -> Self {
        match kind {
            ThreadKind::Executor => Self::Executor,
            _ if designer => Self::Designer,
            _ => Self::Planner,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// What leaves a session that sent a note and then words, as (message id, text).
    fn leaves(claude: bool) -> Vec<(Option<String>, String)> {
        let out = Arc::new(Mutex::new(Vec::new()));
        let kept = out.clone();
        let events = notes_as_words(claude, move |event| match event {
            HarnessEvent::Chunk { message_id, text } => {
                kept.lock().unwrap().push((message_id, text));
            }
            other => panic!("only words leave: {other:?}"),
        });
        events(HarnessEvent::Note {
            message_id: Some("m1".into()),
            text: "I read it first.".into(),
        });
        events(HarnessEvent::Chunk {
            message_id: Some("m2".into()),
            text: "Done.".into(),
        });
        out.lock().unwrap().clone()
    }

    #[test]
    fn a_note_is_a_message_on_the_account_and_never_leaves_a_provider() {
        let note = (Some("m1".into()), "I read it first.".into());
        let words = (Some("m2".into()), "Done.".into());
        assert_eq!(leaves(true), [note, words.clone()]);
        assert_eq!(leaves(false), [words]);
    }
}
