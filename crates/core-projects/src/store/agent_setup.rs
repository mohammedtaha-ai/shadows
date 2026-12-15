//! Persist the outcome of a person's Claude agent setup command.

use core_db::{CommandContext, Storage, StorageError};

use super::{ProjectsStore, load_project};
use crate::agent_setup::{AgentSetup, AgentSetupAction, AgentSetupStatus};
use crate::{ProjectId, Projects, ProjectsError};

impl ProjectsStore {
    pub(crate) async fn agent_setup(
        &self,
        project: &ProjectId,
    ) -> Result<(Option<String>, AgentSetupStatus), StorageError> {
        let mut snapshot = self.storage.reader().begin().await?;
        let directory = Projects::get_in(&mut snapshot, project).await?.directory;
        let status: Option<String> =
            sqlx::query_scalar("SELECT status FROM project_agent_setup WHERE project_id = ?")
                .bind(project.as_str())
                .fetch_optional(&mut *snapshot)
                .await?;
        let status = match status {
            Some(status) => decode(&status)?,
            None => AgentSetupStatus::Pending,
        };
        Ok((directory, status))
    }

    pub(crate) async fn set_agent_setup(
        &self,
        command: CommandContext,
        project: ProjectId,
        action: AgentSetupAction,
    ) -> Result<AgentSetupStatus, ProjectsError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let scope = project.as_str();
                    if let Some(outcome) =
                        CommandContext::classify(conn, &command, "Project", scope).await?
                    {
                        return Ok(decode(&outcome)?);
                    }
                    Projects::require_live_in(conn, &project).await?;
                    let status = match action {
                        AgentSetupAction::Skip => AgentSetupStatus::Skipped,
                        AgentSetupAction::Install | AgentSetupAction::Update => {
                            let directory = load_project(conn, &project).await?.directory;
                            AgentSetup::inspect_on_disk(directory, Some(action)).await?
                        }
                    };
                    // Update replaces only an earlier shipped asset; any other file stays
                    // as it is and the request is refused.
                    if action == AgentSetupAction::Update && status != AgentSetupStatus::Installed {
                        return Err(StorageError::TransitionConflict {
                            expected: encode(AgentSetupStatus::UpdateAvailable).into(),
                            found: encode(status).into(),
                        }
                        .into());
                    }
                    let status_text = encode(status);
                    // An older shipped copy is still the person's consent to install.
                    let decision = match status {
                        AgentSetupStatus::UpdateAvailable => AgentSetupStatus::Installed,
                        status => status,
                    };
                    sqlx::query(
                        "INSERT INTO project_agent_setup(project_id, status) VALUES (?, ?)
                     ON CONFLICT(project_id) DO UPDATE SET status = excluded.status",
                    )
                    .bind(scope)
                    .bind(encode(decision))
                    .execute(&mut *conn)
                    .await
                    .map_err(StorageError::from)?;
                    CommandContext::record_command(
                        conn,
                        &command,
                        "Project",
                        scope,
                        "ProjectAgentSetup",
                        status_text,
                        &Storage::now(),
                    )
                    .await?;
                    Ok(status)
                })
            })
            .await
    }
}

fn encode(status: AgentSetupStatus) -> &'static str {
    match status {
        AgentSetupStatus::Pending => "pending",
        AgentSetupStatus::Installed => "installed",
        AgentSetupStatus::UpdateAvailable => "update_available",
        AgentSetupStatus::Skipped => "skipped",
        AgentSetupStatus::Conflict => "conflict",
    }
}

fn decode(status: &str) -> Result<AgentSetupStatus, StorageError> {
    match status {
        "pending" => Ok(AgentSetupStatus::Pending),
        "installed" => Ok(AgentSetupStatus::Installed),
        "update_available" => Ok(AgentSetupStatus::UpdateAvailable),
        "skipped" => Ok(AgentSetupStatus::Skipped),
        "conflict" => Ok(AgentSetupStatus::Conflict),
        _ => Err(StorageError::Unavailable(
            "invalid project agent setup status".into(),
        )),
    }
}
