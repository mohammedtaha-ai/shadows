//! Inspect or publish the managed Claude role after a person acts.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use core_db::{CommandContext, StorageError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;

use crate::{DirectoryError, ProjectDirectory, ProjectId, Projects, ProjectsError};

const AGENT_PATH: &str = ".claude/agents/ui-ux.md";
const AGENT: &[u8] = include_bytes!("../assets/ui-ux.md");
/// Published beside the agent: Shadows rewrites `ui-ux.md` on update, so it is this machine's
/// file, not the project's. Ignoring both files keeps `git status` clean and keeps a later
/// `git add -A` from committing them, with or without a repository yet.
const IGNORE: &[u8] =
    b"# Shadows manages ui-ux.md and rewrites it; it stays out of the repository.\n\
/ui-ux.md\n\
/.gitignore\n";
/// SHA-256 of every asset Shadows shipped before the current one. A copy equal to
/// one of them is ours, only older, so the person is offered an update instead of
/// being told the file is theirs. Changing the asset appends the outgoing hash.
const EARLIER_AGENTS: &[&str] = &[
    "52909ff4d7d7226442bed3274f1daf435d30b8a8023cd57a3cfc5920cda7dd9c",
    "237026e8d4797eb44a00bc33b28c0cf07013d23bbd00a086412767fcd3d9f603",
];
/// Larger files are never a shipped asset, so they are not read.
const MAX_AGENT_LEN: u64 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AgentSetupStatus {
    Pending,
    Installed,
    /// The file is an earlier shipped asset; it still runs until the person updates it.
    UpdateAvailable,
    Skipped,
    Conflict,
}

impl AgentSetupStatus {
    /// Whether the Claude designer may open or resume with the file on disk.
    pub fn runs_designer(self) -> bool {
        matches!(self, Self::Installed | Self::UpdateAvailable)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AgentSetupAction {
    Install,
    /// Replaces an earlier shipped asset with the current one, and nothing else.
    Update,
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
        let on_disk = AgentSetup::inspect_on_disk(directory, None).await?;
        let status = match (decision, on_disk) {
            (_, AgentSetupStatus::Conflict) => AgentSetupStatus::Conflict,
            (AgentSetupStatus::Installed, on_disk) if on_disk.runs_designer() => on_disk,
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
    /// Reads the managed file, or with `write` acts on it: `Install` publishes a missing
    /// file, `Update` replaces an earlier shipped asset. Neither touches other bytes.
    pub(super) async fn inspect_on_disk(
        directory: Option<String>,
        write: Option<AgentSetupAction>,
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
            inspect(&canonical, write).map_err(ProjectsError::from)
        })
        .await
        .map_err(|error| StorageError::Unavailable(error.to_string()))?
    }
}

fn inspect(
    root: &Path,
    write: Option<AgentSetupAction>,
) -> Result<AgentSetupStatus, DirectoryError> {
    let status = inspect_agent(root, write)?;
    if write.is_some_and(|action| action != AgentSetupAction::Skip) && status.runs_designer() {
        publish_ignore(&root.join(".claude").join("agents"))?;
    }
    Ok(status)
}

/// Publishes the agents folder's `.gitignore` once; a file already there with other bytes is
/// the person's and is left as it is.
fn publish_ignore(parent: &Path) -> Result<(), DirectoryError> {
    let path = parent.join(".gitignore");
    if metadata(&path)?.is_some() {
        return Ok(());
    }
    let mut temp = tempfile::NamedTempFile::new_in(parent)
        .map_err(|error| DirectoryError::from_io(parent, error))?;
    temp.as_file_mut()
        .write_all(IGNORE)
        .and_then(|()| temp.as_file().sync_all())
        .map_err(|error| DirectoryError::from_io(&path, error))?;
    match temp.persist_noclobber(&path) {
        Ok(_) => Ok(()),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(DirectoryError::from_io(&path, error.error)),
    }
}

fn inspect_agent(
    root: &Path,
    write: Option<AgentSetupAction>,
) -> Result<AgentSetupStatus, DirectoryError> {
    let install = write == Some(AgentSetupAction::Install);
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
    let replace = match (write, status) {
        (Some(AgentSetupAction::Install), AgentSetupStatus::Pending) => false,
        (Some(AgentSetupAction::Update), AgentSetupStatus::UpdateAvailable) => true,
        _ => return Ok(status),
    };
    let mut temp = tempfile::NamedTempFile::new_in(&parent)
        .map_err(|error| DirectoryError::from_io(&parent, error))?;
    temp.as_file_mut()
        .write_all(AGENT)
        .and_then(|()| temp.as_file().sync_all())
        .map_err(|error| DirectoryError::from_io(&path, error))?;
    if replace {
        // The person may have edited the file since it was read; keep their bytes.
        let current = agent_file(&path)?;
        if current != AgentSetupStatus::UpdateAvailable {
            return Ok(current);
        }
        return match temp.persist(&path) {
            Ok(_) => Ok(AgentSetupStatus::Installed),
            Err(error) => Err(DirectoryError::from_io(&path, error.error)),
        };
    }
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
    if redirected(&metadata) || !metadata.is_file() || metadata.len() > MAX_AGENT_LEN {
        return Ok(AgentSetupStatus::Conflict);
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    fs::File::open(path)
        .and_then(|file| file.take(MAX_AGENT_LEN + 1).read_to_end(&mut bytes))
        .map_err(|error| DirectoryError::from_io(path, error))?;
    if bytes == AGENT {
        return Ok(AgentSetupStatus::Installed);
    }
    let hash = format!("{:x}", Sha256::digest(&bytes));
    Ok(if EARLIER_AGENTS.contains(&hash.as_str()) {
        AgentSetupStatus::UpdateAvailable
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

#[cfg(test)]
mod tests {
    use super::{AGENT, EARLIER_AGENTS};
    use sha2::{Digest, Sha256};

    /// SHA-256 of the asset as shipped now. When `ui-ux.md` changes, this test
    /// fails until this hash is appended to `EARLIER_AGENTS` and the new one is
    /// pinned here, so an installed copy of the outgoing asset is still offered
    /// an update instead of being reported as the person's own file.
    const CURRENT_AGENT: &str = "fdc1e47d09956aaf09f8e36f7bb9c7e4d5fc9cc9828b6014ffece7c57d7ddadc";

    #[test]
    fn a_changed_asset_keeps_its_previous_hash() {
        let current = format!("{:x}", Sha256::digest(AGENT));
        assert_eq!(
            current, CURRENT_AGENT,
            "ui-ux.md changed: append {CURRENT_AGENT} to EARLIER_AGENTS, then pin {current}"
        );
        assert!(!EARLIER_AGENTS.contains(&CURRENT_AGENT));
    }
}
