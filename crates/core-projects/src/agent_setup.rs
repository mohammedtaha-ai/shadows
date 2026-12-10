//! Inspect or publish the managed Claude role after a person acts.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use core_db::{CommandContext, StorageError};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{DirectoryError, ProjectDirectory, ProjectId, Projects, ProjectsError};

const AGENT_PATH: &str = ".claude/agents/ui-ux.md";
const AGENT: &[u8] = include_bytes!("../assets/ui-ux.md");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AgentSetupStatus {
    Pending,
    Installed,
    Skipped,
    Conflict,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AgentSetupAction {
    Install,
    Skip,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AgentSetup {
    pub status: AgentSetupStatus,
    pub path: &'static str,
}

impl AgentSetup {
    fn new(status: AgentSetupStatus) -> Self {
        Self {
            status,
            path: AGENT_PATH,
        }
    }
}

impl Projects {
    pub async fn agent_setup(&self, project: &ProjectId) -> Result<AgentSetup, ProjectsError> {
        let (directory, decision) = self.store.agent_setup(project).await?;
        if decision == AgentSetupStatus::Skipped {
            return Ok(AgentSetup::new(decision));
        }
        let on_disk = AgentSetup::inspect_on_disk(directory, false).await?;
        let status = match (decision, on_disk) {
            (_, AgentSetupStatus::Conflict) => AgentSetupStatus::Conflict,
            (AgentSetupStatus::Installed, AgentSetupStatus::Installed) => {
                AgentSetupStatus::Installed
            }
            _ => AgentSetupStatus::Pending,
        };
        Ok(AgentSetup::new(status))
    }

    pub async fn set_agent_setup(
        &self,
        command_id: String,
        project: &ProjectId,
        action: AgentSetupAction,
    ) -> Result<AgentSetup, ProjectsError> {
        let params = serde_json::json!({ "project": project, "action": action });
        let command = CommandContext::user(command_id, "project.agent_setup", params);
        let status = self
            .store
            .set_agent_setup(command, project.clone(), action)
            .await?;
        Ok(AgentSetup::new(status))
    }
}

impl AgentSetup {
    pub(super) async fn inspect_on_disk(
        directory: Option<String>,
        install: bool,
    ) -> Result<AgentSetupStatus, ProjectsError> {
        let Some(directory) = directory else {
            return Ok(AgentSetupStatus::Conflict);
        };
        tokio::task::spawn_blocking(move || {
            let registered = PathBuf::from(directory);
            let canonical = ProjectDirectory::canonical_dir(&registered)?;
            if registered != canonical {
                return Ok(AgentSetupStatus::Conflict);
            }
            inspect(&canonical, install).map_err(ProjectsError::from)
        })
        .await
        .map_err(|error| StorageError::Unavailable(error.to_string()))?
    }
}

fn inspect(root: &Path, install: bool) -> Result<AgentSetupStatus, DirectoryError> {
    let mut parent = root.to_owned();
    for component in [".claude", "agents"] {
        parent.push(component);
        if install {
            match fs::create_dir(&parent) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(DirectoryError::from_io(&parent, error)),
            }
        }
        match metadata(&parent)? {
            Some(metadata) if !redirected(&metadata) && metadata.is_dir() => {}
            Some(_) => return Ok(AgentSetupStatus::Conflict),
            None => return Ok(AgentSetupStatus::Pending),
        }
    }
    let path = parent.join("ui-ux.md");
    let status = agent_file(&path)?;
    if !install || status != AgentSetupStatus::Pending {
        return Ok(status);
    }
    let mut temp = tempfile::NamedTempFile::new_in(&parent)
        .map_err(|error| DirectoryError::from_io(&parent, error))?;
    temp.as_file_mut()
        .write_all(AGENT)
        .and_then(|()| temp.as_file().sync_all())
        .map_err(|error| DirectoryError::from_io(&path, error))?;
    match temp.persist_noclobber(&path) {
        Ok(_) => Ok(AgentSetupStatus::Installed),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => agent_file(&path),
        Err(error) => Err(DirectoryError::from_io(&path, error.error)),
    }
}

fn agent_file(path: &Path) -> Result<AgentSetupStatus, DirectoryError> {
    let Some(metadata) = metadata(path)? else {
        return Ok(AgentSetupStatus::Pending);
    };
    if redirected(&metadata) || !metadata.is_file() || metadata.len() != AGENT.len() as u64 {
        return Ok(AgentSetupStatus::Conflict);
    }
    let mut bytes = Vec::with_capacity(AGENT.len());
    fs::File::open(path)
        .and_then(|file| file.take(AGENT.len() as u64 + 1).read_to_end(&mut bytes))
        .map_err(|error| DirectoryError::from_io(path, error))?;
    Ok(if bytes == AGENT {
        AgentSetupStatus::Installed
    } else {
        AgentSetupStatus::Conflict
    })
}

fn metadata(path: &Path) -> Result<Option<fs::Metadata>, DirectoryError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(DirectoryError::from_io(path, error)),
    }
}

fn redirected(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.file_type().is_symlink()
}
