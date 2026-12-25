//! SQL for the environment's document and its recorded processes.
use crate::{Environment, EnvironmentContent, EnvironmentError, SetupWaits};
use core_db::{CommandContext, JournalEntry, Storage, StorageError};
use core_grants::Writer;
use core_projects::{ProjectId, Projects};
use core_secrets::{EnvEntry, EnvRemoval, EnvWrite, Secrets};
use shadows_process::ProcessIdentity;
use std::path::Path;
use std::sync::Arc;

const SCOPE: &str = "Project";

pub(crate) struct EnvironmentStore {
    storage: Arc<Storage>,
}

impl EnvironmentStore {
    pub(crate) fn new(storage: Arc<Storage>) -> Self {
        Self { storage }
    }

    pub(crate) async fn saved(
        &self,
        project: &ProjectId,
    ) -> Result<Option<(i64, EnvironmentContent)>, StorageError> {
        let row: Option<(i64, String)> = sqlx::query_as(
            "SELECT revision, content_json FROM project_environment WHERE project_id = ?",
        )
        .bind(project.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        row.map(|(revision, content)| Ok((revision, serde_json::from_str(&content)?)))
            .transpose()
    }

    /// The saved environment of every live project, by project.
    pub(crate) async fn every(&self) -> Result<Vec<(ProjectId, EnvironmentContent)>, StorageError> {
        let mut read = self.storage.reader().begin().await?;
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT project_id, content_json FROM project_environment ORDER BY project_id",
        )
        .fetch_all(&mut *read)
        .await?;
        let mut every = Vec::new();
        for (project, content) in rows {
            let project = ProjectId::from_recorded(project);
            match Projects::require_live_in(&mut read, &project).await {
                Ok(()) => every.push((project, serde_json::from_str(&content)?)),
                Err(StorageError::NotFound(_)) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(every)
    }

    pub(crate) async fn save(
        &self,
        command: CommandContext,
        project: &ProjectId,
        writer: &Writer,
        expected: i64,
        content: EnvironmentContent,
    ) -> Result<i64, EnvironmentError> {
        let (project, actor) = (project.clone(), writer.actor());
        let by_person = matches!(writer, Writer::Person);
        let conversation = match writer {
            Writer::Planner { thread, .. } | Writer::Designer { thread, .. } => {
                Some(thread.to_string())
            }
            Writer::Person | Writer::External { .. } => None,
        };
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if let Some(recorded) =
                        CommandContext::classify(conn, &command, SCOPE, project.as_str()).await?
                    {
                        return recorded.parse().map_err(|_| {
                            StorageError::Unavailable("invalid environment outcome".into()).into()
                        });
                    }
                    Projects::require_live_in(conn, &project).await?;
                    let before: Option<(i64, String)> = sqlx::query_as(
                        "SELECT revision, content_json FROM project_environment
                         WHERE project_id = ?",
                    )
                    .bind(project.as_str())
                    .fetch_optional(&mut *conn)
                    .await?;
                    let (current, before) = match before {
                        Some((revision, content)) => {
                            let content: EnvironmentContent =
                                serde_json::from_str(&content).map_err(StorageError::from)?;
                            (revision, content)
                        }
                        None => Default::default(),
                    };
                    if current != expected {
                        return Err(EnvironmentError::Stale { current });
                    }
                    let (revision, now) = (current + 1, Storage::now());
                    sqlx::query(
                        "INSERT INTO project_environment
                           (project_id, revision, content_json, updated_at)
                         VALUES (?, ?, ?, ?)
                         ON CONFLICT (project_id) DO UPDATE SET revision = excluded.revision,
                           content_json = excluded.content_json, updated_at = excluded.updated_at",
                    )
                    .bind(project.as_str())
                    .bind(revision)
                    .bind(serde_json::to_string(&content).map_err(StorageError::from)?)
                    .bind(&now)
                    .execute(&mut *conn)
                    .await?;
                    // A save that leaves the script as it was says nothing about it: the
                    // person may have changed a variable beside it without a look.
                    let script = content.setup.here();
                    if script != before.setup.here() {
                        let waits = script.filter(|_| !by_person).map(Environment::digest);
                        sqlx::query(
                            "UPDATE project_environment
                             SET setup_waits = ?, setup_waits_by = ?, setup_waits_since = ?
                             WHERE project_id = ?",
                        )
                        .bind(waits)
                        .bind(conversation)
                        .bind(&now)
                        .bind(project.as_str())
                        .execute(&mut *conn)
                        .await?;
                    }
                    let event = JournalEntry::new("EnvironmentSaved", actor)
                        .with_project(project.as_str())
                        .with_payload(serde_json::json!({"revision": revision}));
                    JournalEntry::append_event(conn, event, &now).await?;
                    CommandContext::record_command(
                        conn,
                        &command,
                        SCOPE,
                        project.as_str(),
                        "ProjectEnvironment",
                        &revision.to_string(),
                        &now,
                    )
                    .await?;
                    Ok(revision)
                })
            })
            .await
    }

    /// The digest of the script that last ended well, and the script that waits for the person.
    pub(crate) async fn setup(
        &self,
        project: &ProjectId,
    ) -> Result<(Option<String>, Option<SetupWaits>), StorageError> {
        type Row = [Option<String>; 4];
        type SetupRow = (
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        );
        let row: Option<SetupRow> = sqlx::query_as(
            "SELECT setup_done, setup_waits, setup_waits_by, setup_waits_since
             FROM project_environment WHERE project_id = ?",
        )
        .bind(project.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        let [done, digest, conversation, since]: Row = row.unwrap_or_default().into();
        let waits = digest.map(|digest| SetupWaits {
            digest,
            conversation,
            since,
        });
        Ok((done, waits))
    }

    /// The digest of the script that last ended well in a work's own `folder`.
    pub(crate) async fn setup_in(&self, folder: &Path) -> Result<Option<String>, StorageError> {
        let digest = sqlx::query_scalar("SELECT digest FROM environment_setup WHERE folder = ?")
            .bind(folder.to_string_lossy().into_owned())
            .fetch_optional(self.storage.reader())
            .await?;
        Ok(digest)
    }

    pub(crate) async fn record_setup_in(
        &self,
        folder: &Path,
        digest: String,
    ) -> Result<(), StorageError> {
        let folder = folder.to_string_lossy().into_owned();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO environment_setup (folder, digest) VALUES (?, ?)
                         ON CONFLICT (folder) DO UPDATE SET digest = excluded.digest",
                    )
                    .bind(folder)
                    .bind(digest)
                    .execute(conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// The person runs the script `digest` names: it waits for them no longer. Answers the
    /// revision it stood in, or `None` when another one waits by now.
    pub(crate) async fn release_setup(
        &self,
        project: &ProjectId,
        digest: String,
    ) -> Result<Option<i64>, StorageError> {
        let project = project.clone();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    Ok(sqlx::query_scalar(
                        "UPDATE project_environment SET setup_waits = NULL
                         WHERE project_id = ? AND setup_waits = ? RETURNING revision",
                    )
                    .bind(project.as_str())
                    .bind(digest)
                    .fetch_optional(conn)
                    .await?)
                })
            })
            .await
    }

    pub(crate) async fn record_setup(
        &self,
        project: &ProjectId,
        digest: String,
    ) -> Result<(), StorageError> {
        let project = project.clone();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE project_environment SET setup_done = ? WHERE project_id = ?",
                    )
                    .bind(digest)
                    .bind(project.as_str())
                    .execute(conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    pub(crate) async fn put_secret(
        &self,
        project: &ProjectId,
        write: EnvWrite,
    ) -> Result<EnvEntry, StorageError> {
        let project = project.clone();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    if let Some(entry) = Secrets::replayed_write_in(conn, &write).await? {
                        return Ok(entry);
                    }
                    Projects::require_live_in(conn, &project).await?;
                    Secrets::put_in(conn, write).await
                })
            })
            .await
    }

    pub(crate) async fn remove_secret(
        &self,
        project: &ProjectId,
        removal: EnvRemoval,
    ) -> Result<(), StorageError> {
        let project = project.clone();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    if Secrets::replayed_removal_in(conn, &removal).await? {
                        return Ok(());
                    }
                    Projects::require_live_in(conn, &project).await?;
                    Secrets::remove_in(conn, removal).await
                })
            })
            .await
    }

    pub(crate) async fn remember_process(
        &self,
        project: &ProjectId,
        command: &str,
        identity: &ProcessIdentity,
    ) -> Result<(), StorageError> {
        let (project, command) = (project.clone(), command.to_owned());
        let identity = identity.clone();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO environment_process
                           (project_id, command_id, pid, process_started, executable)
                         VALUES (?, ?, ?, ?, ?)
                         ON CONFLICT (project_id, command_id) DO UPDATE SET pid = excluded.pid,
                           process_started = excluded.process_started,
                           executable = excluded.executable",
                    )
                    .bind(project.as_str())
                    .bind(command)
                    .bind(i64::from(identity.pid))
                    .bind(identity.started_at.cast_signed())
                    .bind(identity.executable.to_string_lossy().into_owned())
                    .execute(conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    pub(crate) async fn forget_process(
        &self,
        project: &ProjectId,
        command: &str,
    ) -> Result<(), StorageError> {
        let (project, command) = (project.clone(), command.to_owned());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "DELETE FROM environment_process WHERE project_id = ? AND command_id = ?",
                    )
                    .bind(project.as_str())
                    .bind(command)
                    .execute(conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    pub(crate) async fn remembered_processes(
        &self,
    ) -> Result<Vec<(ProjectId, String, ProcessIdentity)>, StorageError> {
        let rows: Vec<(String, String, i64, i64, String)> = sqlx::query_as(
            "SELECT project_id, command_id, pid, process_started, executable
             FROM environment_process ORDER BY project_id, command_id",
        )
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(project, command, pid, started, executable)| {
                let identity = ProcessIdentity {
                    pid: u32::try_from(pid).ok()?,
                    started_at: started.cast_unsigned(),
                    executable: executable.into(),
                };
                Some((ProjectId::from_recorded(project), command, identity))
            })
            .collect())
    }

    pub(crate) async fn forget_processes(&self) -> Result<(), StorageError> {
        self.storage
            .write_txn(|conn| {
                Box::pin(async move {
                    sqlx::query("DELETE FROM environment_process")
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .await
    }
}
