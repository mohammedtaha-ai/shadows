//! One job: keeping the Claude Code settings a repository carries out of a session until the
//! person accepts them.
use super::setup::Setups;
use core_projects::{ProjectId, Projects, RepositorySettings};
use core_threads::{ThreadKind, TurnContext};
use shadows_agent::choices::RepositorySettingsUse;
use shadows_agent::connection::SessionSetup;
use shadows_agent::policy;
use std::path::Path;

impl Setups {
    /// What the session's folder would start. Codex opens every project untrusted and AYLUL
    /// opens in a home of its own, so neither reads any of it.
    pub(super) async fn repository_settings(
        &self,
        context: &TurnContext,
        folder: &Path,
    ) -> Result<RepositorySettings, String> {
        if context.harness != policy::CLAUDE_CODE {
            return Ok(RepositorySettings::default());
        }
        Projects::repository_settings_for_session(&self.storage, &context.project_id, folder)
            .await
            .map_err(|e| e.to_string())
    }

    /// Takes the repository's own settings out of `setup` while `found` is not accepted, and
    /// says what the session does with them. The person's settings stay where they are read
    /// today: an executor never reads them. Claude Code reads CLAUDE.md with the settings it is
    /// kept from, so its text goes in as text.
    pub(super) fn keep_out(
        setup: &mut SessionSetup,
        found: &RepositorySettings,
        project: &ProjectId,
        kind: ThreadKind,
        folder: &Path,
    ) -> Option<RepositorySettingsUse> {
        // One held to the tools Shadows names opens without any settings already.
        if !setup.full || found.files.is_empty() {
            return None;
        }
        if !found.withheld() {
            return Some(RepositorySettingsUse::Loaded);
        }
        let person = matches!(kind, ThreadKind::Planning).then(|| "user".to_owned());
        // Claude Code writes "don't ask again" into the local file, and without it asks again.
        let answers = (!found.local_counts()).then(|| "local".to_owned());
        setup.setting_sources = Some(person.into_iter().chain(answers).collect());
        if let Some(text) = Self::claude_md(project, folder) {
            let append = setup.append.get_or_insert_default();
            append.push_str(&format!("\n\n## The project's CLAUDE.md\n\n{text}"));
        }
        tracing::info!(project_id = %project, files = found.files.len(),
            "sessions.repository_settings_withheld");
        Some(RepositorySettingsUse::Withheld)
    }
}
