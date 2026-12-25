//! What a project needs to run on this machine, and its commands that are running.
//!
//! `Environment` owns the variables, the secrets' scope, the setup script and the named
//! commands of each project, and every process started from them. A secret's value enters
//! here and leaves only in a process's environment: never in an answer, an event or a log.
mod content;
mod error;
mod file;
mod model;
mod output;
mod run;
mod store;
mod suggest;
mod terminal;
mod values;

pub use core_secrets::Redactor;
pub use error::EnvironmentError;
pub use model::{
    CommandKind, CommandLine, EnvironmentContent, EnvironmentEvent, EnvironmentSource,
    EnvironmentSuggestion, EnvironmentView, RunCommand, RunOutput, RunState, RunView, SetupScripts,
    SetupWaits, TerminalView, Variable,
};
pub use run::EnvironmentWatch;
pub use terminal::{TerminalFrame, TerminalViewer};
pub use values::EnvironmentValues;

use core_db::{CommandContext, Storage, StorageError};
use core_grants::Writer;
use core_projects::{ProjectId, Projects};
use core_secrets::{EnvEntry, Secrets};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use store::EnvironmentStore;

#[derive(Clone)]
pub struct Environment {
    inner: Arc<Inner>,
}

struct Inner {
    store: EnvironmentStore,
    projects: Projects,
    secrets: Arc<Secrets>,
    runs: run::Runs,
    terminals: terminal::Terminals,
}

impl Environment {
    pub fn new(storage: Arc<Storage>, projects: Projects, secrets: Arc<Secrets>) -> Self {
        Self {
            inner: Arc::new(Inner {
                store: EnvironmentStore::new(storage),
                projects,
                secrets,
                runs: run::Runs::default(),
                terminals: terminal::Terminals::default(),
            }),
        }
    }

    pub async fn view(&self, project: &ProjectId) -> Result<EnvironmentView, EnvironmentError> {
        let root = self.root(project).await?;
        let saved = self.inner.store.saved(project).await?;
        let (source, revision, content, file_error) = match saved {
            Some((revision, content)) => (EnvironmentSource::Saved, revision, content, None),
            None => match file::read(&root) {
                Ok(Some(content)) => (EnvironmentSource::File, 0, content, None),
                Ok(None) => (EnvironmentSource::Empty, 0, Default::default(), None),
                Err(error) => (EnvironmentSource::Empty, 0, Default::default(), Some(error)),
            },
        };
        let secrets = self.inner.secrets.project_secrets(project.as_str()).await?;
        let missing_secrets = content
            .secret_names
            .iter()
            .filter(|name| !secrets.iter().any(|set| set.name == **name))
            .cloned()
            .collect();
        let kept_from_agents = content
            .variables
            .iter()
            .map(|variable| &variable.name)
            .chain(secrets.iter().map(|secret| &secret.name))
            .filter(|name| EnvironmentValues::kept_from_agents(name))
            .cloned()
            .collect();
        // The person releases the script they were shown, so the two are one here.
        let shown = content.setup.here().map(Self::digest);
        let (_, waits) = self.inner.store.setup(project).await?;
        Ok(EnvironmentView {
            source,
            revision,
            content,
            secrets,
            missing_secrets,
            unreadable_secrets: (self.inner.secrets)
                .unreadable_of_project(project.as_str())
                .await?,
            secrets_available: self.inner.secrets.available(),
            kept_from_agents,
            platform: match std::env::consts::OS {
                os @ ("windows" | "macos") => os.into(),
                _ => "linux".into(),
            },
            file_error,
            setup_waits: waits.filter(|waits| Some(&waits.digest) == shown.as_ref()),
            runs: self.runs(project),
        })
    }

    /// Replaces the whole content. `expected` is the revision the writer read, 0 before the
    /// first save. A setup script an agent changes here waits for the person before a task
    /// runs it.
    pub async fn save(
        &self,
        command_id: String,
        project: &ProjectId,
        writer: &Writer,
        expected: i64,
        content: EnvironmentContent,
    ) -> Result<EnvironmentView, EnvironmentError> {
        let content = content.checked()?;
        let mut command = CommandContext::user(
            command_id,
            "environment.save",
            serde_json::json!({"project": project, "expected": expected, "content": content}),
        );
        let (kind, id) = writer.principal();
        command.principal_kind = kind.into();
        command.principal_id = id;
        let revision = self
            .inner
            .store
            .save(command, project, writer, expected, content)
            .await?;
        self.inner
            .runs
            .tell(project, EnvironmentEvent::Changed { revision });
        self.view(project).await
    }

    /// Stores a secret's value. Only its name and date come back, now and later.
    pub async fn set_secret(
        &self,
        command_id: String,
        project: &ProjectId,
        name: &str,
        value: &str,
    ) -> Result<EnvEntry, EnvironmentError> {
        let write =
            self.inner
                .secrets
                .project_secret_write(command_id, project.as_str(), name, value)?;
        let entry = self.inner.store.put_secret(project, write).await?;
        self.secret_changed(project).await?;
        Ok(entry)
    }

    pub async fn remove_secret(
        &self,
        command_id: String,
        project: &ProjectId,
        name: &str,
    ) -> Result<(), EnvironmentError> {
        let removal =
            self.inner
                .secrets
                .project_secret_removal(command_id, project.as_str(), name)?;
        self.inner.store.remove_secret(project, removal).await?;
        self.secret_changed(project).await
    }

    async fn secret_changed(&self, project: &ProjectId) -> Result<(), EnvironmentError> {
        let revision = self
            .inner
            .store
            .saved(project)
            .await?
            .map_or(0, |(revision, _)| revision);
        self.inner
            .runs
            .tell(project, EnvironmentEvent::Changed { revision });
        Ok(())
    }

    /// Writes the content to `.shadows/environment.json`, for the repository to carry. It
    /// holds secret names and no value.
    pub async fn write_file(&self, project: &ProjectId) -> Result<String, EnvironmentError> {
        let root = self.root(project).await?;
        let (content, _) = self.current(project, &root).await?;
        file::write(&root, &content).map_err(|error| {
            EnvironmentError::Invalid(format!("the file was not written: {error}"))
        })?;
        Ok(file::PATH.into())
    }

    /// What the project's own files say it runs, to save the person typing it.
    pub async fn suggestion(
        &self,
        project: &ProjectId,
    ) -> Result<EnvironmentSuggestion, EnvironmentError> {
        let root = self.root(project).await?;
        tokio::task::spawn_blocking(move || suggest::read(&root))
            .await
            .map_err(|_| StorageError::Unavailable("the suggestion was not read".into()).into())
    }

    /// The saved variables and the secrets in clear, for a process started now. The
    /// variables a repository's file suggests are not among them: nobody accepted them yet,
    /// and an agent's session would run under them.
    pub async fn values(&self, project: &ProjectId) -> Result<EnvironmentValues, EnvironmentError> {
        let (revision, content) = self.inner.store.saved(project).await?.unwrap_or_default();
        let entries = self.inner.secrets.project_secrets(project.as_str()).await?;
        let secrets = if entries.is_empty() {
            Vec::new()
        } else {
            self.inner.secrets.resolve_project(project.as_str()).await?
        };
        let mut stamp = revision.to_string();
        for entry in &entries {
            stamp.push_str(&format!(";{}@{}", entry.name, entry.updated_at));
        }
        Ok(EnvironmentValues {
            variables: content
                .variables
                .into_iter()
                .map(|v| (v.name, v.value))
                .collect(),
            secrets,
            stamp,
        })
    }

    /// The content that holds now: the saved one, else the repository's file, else nothing.
    async fn current(
        &self,
        project: &ProjectId,
        root: &Path,
    ) -> Result<(EnvironmentContent, i64), EnvironmentError> {
        if let Some((revision, content)) = self.inner.store.saved(project).await? {
            return Ok((content, revision));
        }
        let content = file::read(root).map_err(EnvironmentError::Invalid)?;
        Ok((content.unwrap_or_default(), 0))
    }

    /// The project's folder as it stands now, which every command and terminal starts in.
    pub async fn root(&self, project: &ProjectId) -> Result<PathBuf, EnvironmentError> {
        let project = self
            .inner
            .projects
            .get(project)
            .await
            .map_err(Self::project_error)?;
        let directory = project.directory.ok_or(EnvironmentError::NoDirectory)?;
        dunce::canonicalize(directory)
            .ok()
            .filter(|path| path.is_dir())
            .ok_or(EnvironmentError::NoDirectory)
    }

    async fn require_live(&self, project: &ProjectId) -> Result<(), EnvironmentError> {
        self.inner
            .projects
            .get(project)
            .await
            .map(|_| ())
            .map_err(Self::project_error)
    }

    fn project_error(error: core_projects::ProjectsError) -> EnvironmentError {
        match error {
            core_projects::ProjectsError::Storage(error) => error.into(),
            other => EnvironmentError::Invalid(other.to_string()),
        }
    }
}
