//! Opening an assistant on the agent's provider configuration.
use super::sessions::{OpenError, Sessions};
use crate::HarnessError;
use core_agents::AgentEngine;
use core_extensions::AddOnRole;
use core_threads::TurnContext;
use shadows_agent::assistant::{Launch, LaunchModel};
use shadows_agent::{connection::SessionSetup, policy, profile::ClaudeProfile};
use shadows_process::ProcessSpec;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AylulConfig {
    pub home_root: PathBuf,
    pub project_slug: String,
}

impl Sessions {
    fn aylul_setup() -> SessionSetup {
        SessionSetup {
            directories: vec![],
            mcp: vec![],
            append: None,
            allowed_tools: vec![],
            tools: None,
            setting_sources: Some(vec!["user".into()]),
            permissions: vec![],
            denied: vec![],
            plugins: vec![],
            skills: None,
            ..SessionSetup::default()
        }
    }
}

pub(super) struct Opening {
    pub(super) cwd: PathBuf,
    pub(super) setup: SessionSetup,
    pub(super) acp_spec: Option<ProcessSpec>,
    pub(super) aylul_usage: Option<super::AylulUsageSnapshot>,
    pub(super) aylul_models: Option<(Vec<String>, String)>,
    pub(super) window: Option<u32>,
}

impl Sessions {
    pub(crate) async fn harness_available(&self, kind: &str) -> Result<bool, HarnessError> {
        if kind == policy::CODEX {
            if self.config.codex.is_none() {
                return Ok(false);
            }
            self.codex_checked().await?;
            return Ok(true);
        }
        let configured =
            self.config.aylul.is_some() && !self.owners.agents.agents().await?.is_empty();
        Ok(policy::is_available_with(kind, configured))
    }

    /// What a person can do about an unavailable harness. A configured Codex that failed its
    /// protocol check is reported by `harness_available`'s refusal instead; the others are not
    /// yet runnable here.
    pub(crate) fn unavailable_reason(kind: &str) -> &'static str {
        if kind == policy::CODEX {
            "Start Shadows with --codex and --codex-home to use Codex"
        } else {
            "Coming later"
        }
    }

    pub(crate) async fn check_context(&self, context: &TurnContext) -> Result<(), HarnessError> {
        if context.harness == policy::AYLUL {
            let slug = context
                .profile
                .as_deref()
                .ok_or_else(|| HarnessError::AylulProfileNotFound("agent required".into()))?;
            let agent = self.owners.agents.agent(slug).await?;
            if agent.deleted {
                return Err(HarnessError::AylulProfileNotFound(slug.into()));
            }
            self.owners.providers.provider(&agent.provider).await?;
        }
        Ok(())
    }

    pub(super) async fn opening(
        &self,
        thread: &core_threads::ThreadId,
        context: &TurnContext,
        selected: Option<&str>,
        provider: Option<core_providers::Provider>,
    ) -> Result<Opening, OpenError> {
        if context.harness != policy::AYLUL {
            let cwd = workspace(context).map_err(OpenError::Workspace)?;
            if let Some(provider) = provider {
                let model = selected.map(crate::model_name).ok_or_else(|| {
                    HarnessError::ProfileInvalid(format!("{} offers no model", provider.name))
                })?;
                return self.provider_opening(thread, cwd, provider, model).await;
            }
            let setup = SessionSetup::default();
            return Ok(Opening {
                acp_spec: (context.harness != policy::CODEX)
                    .then(|| self.adapter.process_spec(&cwd)),
                cwd,
                setup,
                aylul_usage: None,
                aylul_models: None,
                window: None,
            });
        }
        self.check_context(context).await?;
        let config = self
            .config
            .aylul
            .as_ref()
            .ok_or(HarnessError::AylulNotConfigured)?;
        let slug = context
            .profile
            .as_deref()
            .ok_or(HarnessError::AylulNotConfigured)?;
        let agent = self.owners.agents.agent(slug).await?;
        let provider = self.owners.providers.provider(&agent.provider).await?;
        let home = self.owners.agents.home(slug)?;
        let models: Vec<_> = provider.models.iter().map(|m| m.id.clone()).collect();
        let model = selected
            .filter(|model| models.iter().any(|id| id == model))
            .unwrap_or(&agent.default_model);
        let window = super::Harness::model_window(&provider, model)?;
        let mcp = self
            .homes
            .write_extensions(
                &self.owners.agents,
                &self.owners.extensions,
                &config.home_root,
                &home,
                slug,
            )
            .await?;
        self.homes
            .write_models(&home, &models, &agent.default_model)
            .await?;
        let secrets = self
            .config
            .secrets
            .as_ref()
            .ok_or(HarnessError::SecretsUnavailable)?;
        let stored = secrets.resolve_env(slug).await?;
        let token = secrets
            .resolve_provider_key(&provider.slug)
            .await?
            .ok_or_else(|| HarnessError::AylulKeyMissing(provider.slug.clone()))?;
        let engine = agent.engine;
        let aylul_usage = Some(super::AylulUsageSnapshot {
            agent_slug: slug.into(),
            provider_slug: provider.slug.clone(),
            provider_name: provider.name.clone(),
            label: provider.label.clone(),
            preset: provider.preset.clone(),
        });
        if engine == AgentEngine::Shadows {
            let mut setup = SessionSetup {
                mcp,
                ..SessionSetup::default()
            };
            let ours = (self.setups)
                .assistant_server(thread, &context.project_id)
                .await?;
            setup.mcp.extend(ours);
            // The provider is asked through the daemon, which alone holds the key.
            let launch = Launch {
                base_url: self.relay_address()?,
                pass: self.passes.issue(thread, &provider.slug),
                home: home.clone(),
                models: provider
                    .models
                    .iter()
                    .map(|model| LaunchModel {
                        id: model.id.clone(),
                        window: model.context_window,
                    })
                    .collect(),
                model: model.to_owned(),
                anthropic: provider.is_anthropic(),
            };
            let spec = self.config.assistant.process_spec(&home, &launch, &stored);
            // A conversation this engine does not hold (another engine had it, or its first
            // turn was cut) goes on from its latest messages.
            let held = (context.harness_session_id.as_ref())
                .is_some_and(|session| shadows_agent::assistant::holds(&home, session));
            if !held {
                setup.append = self.said_before(thread).await?;
            }
            self.person_and_add_ons(&mut setup, context, &home).await?;
            return Ok(Opening {
                cwd: home,
                setup,
                acp_spec: Some(spec),
                aylul_usage,
                aylul_models: Some((models, agent.default_model)),
                window: Some(window),
            });
        }
        let mut env = vec![("ANTHROPIC_BASE_URL".into(), provider.base_url)];
        for name in [
            "ANTHROPIC_MODEL",
            "ANTHROPIC_DEFAULT_OPUS_MODEL",
            "ANTHROPIC_DEFAULT_SONNET_MODEL",
            "ANTHROPIC_DEFAULT_HAIKU_MODEL",
        ] {
            env.push((name.into(), agent.default_model.clone()));
        }
        env.extend(window_env(window));
        let profile = ClaudeProfile::new(slug.into(), home.clone(), env);
        let spec = self
            .adapter
            .process_spec_with(&home, Some(&profile), &stored, Some(token.as_str()))
            .map_err(|_| HarnessError::AylulKeyMissing(provider.slug))?;
        let mut setup = Self::aylul_setup();
        setup.mcp = mcp;
        self.person_and_add_ons(&mut setup, context, &home).await?;
        Ok(Opening {
            cwd: home,
            setup,
            acp_spec: Some(spec),
            aylul_usage,
            aylul_models: Some((models, agent.default_model)),
            window: Some(window),
        })
    }
}

impl Sessions {
    /// What both engines are told of the person, and the add-ons they switched on.
    async fn person_and_add_ons(
        &self,
        setup: &mut SessionSetup,
        context: &TurnContext,
        home: &std::path::Path,
    ) -> Result<(), OpenError> {
        let person = self.owners.person.person().await?;
        if let Some(name) = person.aylul_calls_me.or(person.name) {
            let quoted = serde_json::to_string(&name)
                .map_err(|_| HarnessError::ProfileInvalid("invalid person name".into()))?;
            let append = setup.append.get_or_insert_default();
            if !append.is_empty() {
                append.push_str("\n\n");
            }
            append.push_str(&format!("Call the person {quoted}."));
        }
        self.setups
            .add_ons
            .join(setup, &context.project_id, AddOnRole::Aylul, home)
            .await;
        Ok(())
    }
}

/// How much the CLI may hold of a model it does not know.
pub(super) fn window_env(window: u32) -> Vec<(String, String)> {
    let mut env = vec![("CLAUDE_CODE_MAX_CONTEXT_TOKENS".into(), window.to_string())];
    if window >= 100_000 {
        env.push((
            "CLAUDE_CODE_AUTO_COMPACT_WINDOW".into(),
            window.min(1_000_000).to_string(),
        ));
    }
    env
}

impl super::Harness {
    pub(super) fn model_window(
        provider: &core_providers::Provider,
        model: &str,
    ) -> Result<u32, HarnessError> {
        provider
            .models
            .iter()
            .find(|candidate| candidate.id == model)
            .map(|candidate| candidate.context_window)
            .ok_or_else(|| HarnessError::ProfileInvalid("model is not offered".into()))
    }
}

/// Resolve the project's directory at opening, so a moved or deleted directory
/// fails instead of running in the daemon's own working directory.
fn workspace(context: &TurnContext) -> Result<PathBuf, String> {
    let Some(dir) = &context.project_directory else {
        return Err(
            "the project has no directory: it was created before projects owned one".into(),
        );
    };
    if !dir.is_dir() {
        return Err(format!(
            "the project directory is missing or no longer a directory: {}",
            dir.display()
        ));
    }
    Ok(dir.clone())
}
