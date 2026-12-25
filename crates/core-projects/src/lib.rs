//! One job: the projects and the folders a person picks them from — the
//! `Projects` service.
//!
//! A project's directory is resolved (absolute, canonical, a directory)
//! before the fingerprint is taken, so two spellings of one folder are one
//! request and a bad path is refused before any write. A mode change is
//! checked against Shadows' policy for each harness, and each list is a set.
//!
//! `model` holds the types, `directory` the check that makes a
//! `ProjectDirectory`, `harness_policy` which harness a thread or a project's
//! modes may name, `browse` the disk a person picks from,
//! `repository_settings` what the settings a repository carries would start,
//! `git_programs` the programs its Git settings name, `git_answer` the person's
//! answer to those, `lasting` what the person allowed there for good, and
//! `store` the queries.

mod browse;
mod directory;
mod git_answer;
mod git_programs;
mod harness_policy;
mod lasting;
mod model;
mod repository_settings;
mod store;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use shadows_agent::policy;

pub use browse::{DirectoryEntry, DirectoryListing};
pub use directory::{DirectoryError, ProjectDirectory};
pub use git_answer::GitPrograms;
pub use lasting::{Allows, FolderPermissions, LastingPermission};
pub use model::{Project, ProjectId, ToolAccess};
use repository_settings::{Answer, LocalRule};
pub use repository_settings::{RepositorySettings, SettingsFile, SettingsItem, SettingsProblem};

mod error;
use core_db::{CommandContext, Storage, StorageError};
pub use error::ProjectsError;
use store::ProjectsStore;

/// Project registration over its private store.
#[derive(Clone)]
pub struct Projects {
    store: ProjectsStore,
}

impl Projects {
    pub fn new(storage: Arc<Storage>) -> Self {
        Self {
            store: ProjectsStore::new(storage),
        }
    }

    /// Every project, oldest first.
    pub async fn list(&self) -> Result<Vec<Project>, ProjectsError> {
        Ok(self.store.list().await?)
    }

    /// The project, `NotFound` once removed.
    pub async fn get(&self, id: &ProjectId) -> Result<Project, ProjectsError> {
        Ok(self.store.get(id).await?)
    }

    /// The live project `slug`, whether or not it is AYLUL's. `None` when no
    /// live project holds it.
    pub async fn by_slug(&self, slug: &str) -> Result<Option<Project>, ProjectsError> {
        Ok(self.store.by_slug(slug).await?)
    }

    /// The modes `project` allows for `harness`; empty when it names none,
    /// so no turn may start on that harness.
    pub async fn allowed_modes(
        &self,
        project: &ProjectId,
        harness: &str,
    ) -> Result<Vec<String>, ProjectsError> {
        let mut found = self.get(project).await?;
        Ok(found.allowed_modes.remove(harness).unwrap_or_default())
    }

    /// Live projects, most recently used first: by the newest
    /// operation among their threads, or by their creation for one with none.
    /// Computed from the journal, so no caller joins another service's table.
    pub async fn by_recent_activity(&self) -> Result<Vec<Project>, ProjectsError> {
        Ok(self.store.by_recent_activity().await?)
    }

    /// AYLUL's project: the live project `slug`, created over `directory`
    /// when absent and marked `assistant`. Idempotent: a second call returns
    /// the same project. A project that already holds the slug and is not
    /// AYLUL's is returned unchanged, never claimed.
    pub async fn ensure_assistant(
        &self,
        slug: &str,
        name: &str,
        directory: &Path,
    ) -> Result<Project, ProjectsError> {
        if let Some(found) = self.by_slug(slug).await? {
            if !found.assistant {
                tracing::warn!(slug, "projects.assistant_slug_taken");
            }
            return Ok(found);
        }
        // A removed AYLUL project keeps its slug (UNIQUE) and a replay of the
        // creation command would answer that dead row: bring the row back.
        if let Some(restored) = self.store.restore_assistant(slug).await? {
            return Ok(restored);
        }
        let directory = ProjectDirectory::resolve(directory)?;
        let params = serde_json::json!({
            "slug": slug, "name": name, "directory": directory.as_str(),
        });
        let c = CommandContext::user(
            format!("assistant-project-{slug}"),
            "project.create",
            params,
        );
        self.store
            .create(&c, slug, name, &directory, &policy::default_modes())
            .await?;
        let marked = self.store.mark_assistant(slug).await?;
        marked.ok_or_else(|| StorageError::NotFound("project").into())
    }

    /// Creates a project owning an existing directory: "project.create",
    /// params { "slug", "name", "directory" }, the directory as resolved.
    pub async fn create(
        &self,
        command_id: String,
        slug: &str,
        name: &str,
        directory: &str,
    ) -> Result<Project, ProjectsError> {
        // Resolved before the fingerprint is taken, so two spellings of one
        // folder are one request, and a bad path is refused before any write.
        let directory = ProjectDirectory::resolve(Path::new(directory))?;
        let params = serde_json::json!({
            "slug": slug, "name": name, "directory": directory.as_str(),
        });
        let c = CommandContext::user(command_id, "project.create", params);
        let project = self
            .store
            .create(&c, slug, name, &directory, &policy::default_modes())
            .await?;
        Ok(project)
    }

    /// Sets the modes the project allows, per harness: every
    /// harness known and every mode in its policy, each list deduplicated and
    /// sorted. "project.modes", params { "project", "allowed_modes" }.
    pub async fn set_modes(
        &self,
        command_id: String,
        project: &ProjectId,
        allowed_modes: BTreeMap<String, Vec<String>>,
    ) -> Result<Project, ProjectsError> {
        let mut modes = BTreeMap::new();
        for (harness, list) in allowed_modes {
            Self::known_harness(&harness)?;
            let policy = policy::allowed_modes(&harness);
            let mut set: Vec<String> = Vec::new();
            for mode in list {
                if !policy.contains(&mode.as_str()) {
                    return Err(ProjectsError::SettingNotOffered {
                        what: "mode".into(),
                        id: mode,
                        detail: None,
                    });
                }
                if !set.contains(&mode) {
                    set.push(mode);
                }
            }
            // A set: the order it was sent in is not part of the request.
            set.sort();
            modes.insert(harness, set);
        }
        let params = serde_json::json!({ "project": project, "allowed_modes": modes });
        let c = CommandContext::user(command_id, "project.modes", params);
        Ok(self.store.set_modes(&c, project, &modes).await?)
    }

    /// Sets whether the Planner reads the project's CLAUDE.md.
    /// "project.planner_claude_md", params { "project", "enabled" }.
    pub async fn set_planner_claude_md(
        &self,
        command_id: String,
        project: &ProjectId,
        enabled: bool,
    ) -> Result<Project, ProjectsError> {
        let params = serde_json::json!({ "project": project, "enabled": enabled });
        let c = CommandContext::user(command_id, "project.planner_claude_md", params);
        Ok(self
            .store
            .set_planner_claude_md(&c, project, enabled)
            .await?)
    }

    /// Sets what the project's agents open with.
    /// "project.agent_tools", params { "project", "tools" }.
    pub async fn set_agent_tools(
        &self,
        command_id: String,
        project: &ProjectId,
        tools: ToolAccess,
    ) -> Result<Project, ProjectsError> {
        let params = serde_json::json!({ "project": project, "tools": tools });
        let c = CommandContext::user(command_id, "project.agent_tools", params);
        Ok(self.store.set_agent_tools(&c, project, tools).await?)
    }

    /// What the Claude Code settings and the Git settings in the project's folder would start,
    /// and whether the person accepted exactly that. A project with no folder has none.
    pub async fn repository_settings(
        &self,
        project: &ProjectId,
    ) -> Result<RepositorySettings, ProjectsError> {
        Ok(self.settings_now(project).await?.0)
    }

    /// The same, with the rules the local settings hold.
    async fn settings_now(
        &self,
        project: &ProjectId,
    ) -> Result<(RepositorySettings, Option<Vec<LocalRule>>), ProjectsError> {
        let folder = self.get(project).await?.directory;
        let kept = self.store.kept_settings(project).await?;
        Ok(match folder {
            Some(folder) => {
                let git = GitPrograms::read(Path::new(&folder), &kept).await;
                let (settings, rules) = Self::settings_of(folder.into(), kept).await?;
                (RepositorySettings { git, ..settings }, rules)
            }
            None => Default::default(),
        })
    }

    /// Accepts the content `digest` names, which is that of the Claude Code settings or that of
    /// the Git programs, or withdraws every answer when it is absent. Refused when the files are
    /// no longer what `digest` names: the person accepts what they were shown.
    /// "project.repository_settings", params { "project", "digest" }.
    pub async fn accept_repository_settings(
        &self,
        command_id: String,
        project: &ProjectId,
        digest: Option<String>,
    ) -> Result<RepositorySettings, ProjectsError> {
        let params = serde_json::json!({ "project": project, "digest": digest });
        self.answer_settings(command_id, params, project, digest, true)
            .await
    }

    /// Says no to the content `digest` names, which stops asking about it; an acceptance of it
    /// ends. The same command, with "refused" beside its params.
    pub async fn refuse_repository_settings(
        &self,
        command_id: String,
        project: &ProjectId,
        digest: String,
    ) -> Result<RepositorySettings, ProjectsError> {
        let params = serde_json::json!({ "project": project, "digest": digest, "refused": true });
        self.answer_settings(command_id, params, project, Some(digest), false)
            .await
    }

    async fn answer_settings(
        &self,
        command_id: String,
        params: serde_json::Value,
        project: &ProjectId,
        digest: Option<String>,
        accept: bool,
    ) -> Result<RepositorySettings, ProjectsError> {
        let c = CommandContext::user(command_id, "project.repository_settings", params);
        let (now, rules) = self.settings_now(project).await?;
        let answer = match &digest {
            None => Some(Answer::Nothing),
            Some(named) if now.digest.as_ref() == Some(named) => match accept {
                true => now.accepted_files().map(Answer::Accepted),
                false => Some(Answer::Refused(named.clone())),
            },
            Some(named) if now.git.digest.as_ref() == Some(named) => match accept {
                true => now.git.keys().map(Answer::GitAccepted),
                false => Some(Answer::GitRefused(named.clone())),
            },
            Some(_) => None,
        };
        let store = &self.store;
        if !store.answer_settings(&c, project, answer, rules).await? {
            return Err(ProjectsError::SettingNotOffered {
                what: "repository settings".into(),
                id: digest.unwrap_or_default(),
                detail: Some(
                    "the files changed since they were shown: read them again before answering"
                        .into(),
                ),
            });
        }
        self.repository_settings(project).await
    }

    async fn settings_of(
        folder: std::path::PathBuf,
        kept: repository_settings::Kept,
    ) -> Result<(RepositorySettings, Option<Vec<LocalRule>>), StorageError> {
        RepositorySettings::read(folder, kept)
            .await
            .map_err(|_| StorageError::Unavailable("the project's settings were not read".into()))
    }

    /// A directory's immediate subdirectories, or the roots when `path` is
    /// absent or empty. Read on a blocking thread.
    pub async fn list_dirs(&self, path: Option<String>) -> Result<DirectoryListing, ProjectsError> {
        let path = path.filter(|p| !p.is_empty());
        Ok(
            browse::Browser::blocking(move || {
                browse::Browser::list(path.as_deref().map(Path::new))
            })
            .await?,
        )
    }

    /// Creates `name` inside `parent`, one new directory to choose. Made on a
    /// blocking thread.
    pub async fn create_dir(
        &self,
        parent: String,
        name: String,
    ) -> Result<DirectoryEntry, ProjectsError> {
        Ok(browse::Browser::blocking(move || {
            browse::Browser::create_subdirectory(Path::new(&parent), &name)
        })
        .await?)
    }
}

/// What the tests drive below the public methods: a write with the command
/// context the test built, which `create` and `set_modes` derive themselves.
#[cfg(feature = "test-support")]
impl Projects {
    pub async fn create_for_test(
        &self,
        ctx: &CommandContext,
        slug: &str,
        name: &str,
        directory: &ProjectDirectory,
        default_modes: &BTreeMap<String, Vec<String>>,
    ) -> Result<Project, StorageError> {
        self.store
            .create(ctx, slug, name, directory, default_modes)
            .await
    }

    pub async fn set_modes_for_test(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
        modes: &BTreeMap<String, Vec<String>>,
    ) -> Result<Project, StorageError> {
        self.store.set_modes(ctx, project, modes).await
    }
}
