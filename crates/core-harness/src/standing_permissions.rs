//! One job: every permission that outlives its question, in one list, and taking one back.
//!
//! Claude Code keeps such an answer in one of two places. "Don't ask again" is a rule in a file of
//! the folder the conversation runs in; it holds in every conversation there. Anything else that
//! lasts is in the memory of the open session, and ends with it. Codex offers neither.
use crate::live::Live;
use crate::sessions::Sessions;
use crate::{Harness, HarnessError};
use core_db::{CommandContext, Storage};
use core_projects::{Allows, FolderPermissions, ProjectId, Projects, SettingsProblem};
use core_threads::ThreadId;
use shadows_agent::events::PermissionOption;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A session held longer than this is being opened or stopped: it has no answer to list.
const HELD: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct StandingPermissions {
    /// The newest first; those of an unknown age last.
    pub permissions: Vec<StandingPermission>,
    /// Folders whose file could not be judged: what it allows is not in the list.
    pub unread: Vec<UnreadPermissions>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct StandingPermission {
    /// What takes it back.
    pub id: String,
    pub scope: PermissionScope,
    /// For a session, the project its conversation is in; absent for what an AYLUL agent holds
    /// in every conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<ProjectId>,
    /// The AYLUL agent it was given to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The conversation whose open session has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<ThreadId>,
    /// The folder of its own a conversation works in, when it holds there and not in the project's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub allows: PermissionAllows,
    /// Claude Code's rule, the folder, or the words of the answer.
    pub text: String,
    /// What was asked, for an answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked: Option<String>,
    /// When it was given, or first seen; one that was there before Shadows may be older.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    pub withdraw: Withdraw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PermissionScope {
    /// Every Claude Code conversation in the folder.
    Project,
    /// Every conversation of one AYLUL agent.
    Agent,
    /// One conversation, until its session closes.
    Session,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PermissionAllows {
    /// What a rule names.
    Rule,
    /// A folder outside the project.
    Folder,
    /// What the answer says.
    Answer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Withdraw {
    /// Here. A rule or a folder is asked about again within seconds, in open conversations too; an
    /// answer of a session, from its next message.
    Here,
    /// Only with everything the person accepted of the repository's settings.
    WithRepositorySettings,
    /// It was withdrawn, and the session keeps it until what runs in it now has ended.
    Ending,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct UnreadPermissions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub folder: String,
    pub problem: SettingsProblem,
}

/// An answer the session itself keeps.
pub(super) struct SessionAnswer {
    id: String,
    /// The offered option's own words.
    words: String,
    asked: String,
    at: String,
    withdrawn: bool,
}

/// One folder with a file of lasting answers.
struct Place {
    agent: Option<String>,
    /// It is not the project's own folder.
    apart: bool,
    held: FolderPermissions,
}

impl Place {
    fn id(&self, rule: &str) -> String {
        CommandContext::fingerprint(
            "permission.standing",
            &serde_json::json!([self.held.folder, rule]),
        )
    }
}

impl SessionAnswer {
    /// `None` for an answer that ends with its question, that changes the conversation's mode, or
    /// that Claude Code writes into the folder's file.
    pub(super) fn of(option: &PermissionOption, asked: &str, request: &str) -> Option<Self> {
        let kept_by_session = option.kind == "allow_always"
            && !option.option_id.starts_with("exit-plan")
            && !option.name.contains("don't ask again");
        kept_by_session.then(|| Self {
            id: CommandContext::fingerprint("permission.session", &request.into()),
            words: option.name.clone(),
            asked: asked.to_owned(),
            at: Storage::now(),
            withdrawn: false,
        })
    }
}

impl Sessions {
    /// Keeps since when each answer in the folder holds, before another is given there. An age
    /// that was not kept stops nothing: the list then shows a later one.
    pub(super) async fn note_ages(&self, agent: bool, project: &ProjectId, folder: &Path) {
        let project = (!agent).then_some(project);
        let projects = Projects::new(self.storage.clone());
        if let Err(error) = projects.note_lasting_permissions(project, folder).await {
            tracing::warn!(%error, "permission.ages_not_kept");
        }
    }
}

impl Harness {
    /// Every permission in force that will not be asked about again: in each project's folder, in
    /// each AYLUL agent's home and in each open session.
    pub async fn standing_permissions(&self) -> Result<StandingPermissions, HarnessError> {
        let mut permissions = Vec::new();
        let mut unread = Vec::new();
        for place in self.places().await? {
            let project_id = place.held.project.clone();
            let folder = place.held.folder.to_string_lossy().into_owned();
            let held = match &place.held.found {
                Ok(held) => held,
                Err(problem) => {
                    unread.push(UnreadPermissions {
                        project_id,
                        agent: place.agent,
                        folder,
                        problem: *problem,
                    });
                    continue;
                }
            };
            permissions.extend(held.iter().map(|one| StandingPermission {
                id: place.id(&one.id),
                scope: match place.agent {
                    Some(_) => PermissionScope::Agent,
                    None => PermissionScope::Project,
                },
                project_id: project_id.clone(),
                agent: place.agent.clone(),
                thread_id: None,
                folder: place.apart.then(|| folder.clone()),
                allows: match one.allows {
                    Allows::Rule => PermissionAllows::Rule,
                    Allows::Folder => PermissionAllows::Folder,
                },
                text: one.text.clone(),
                asked: None,
                since: one.since.clone(),
                withdraw: match one.shared {
                    true => Withdraw::WithRepositorySettings,
                    false => Withdraw::Here,
                },
            }));
        }
        for (thread, slot) in self.sessions.slots().await {
            if let Ok(live) = tokio::time::timeout(HELD, slot.lock()).await
                && let Some(live) = live.as_ref()
                && !live.opened.connection.is_closed()
            {
                let busy = live.is_busy() || self.sessions.tasks.running(&thread);
                permissions.extend(Self::of_session(&thread, live, busy));
            }
        }
        permissions.sort_by(|a, b| (&b.since, &a.id).cmp(&(&a.since, &b.id)));
        Ok(StandingPermissions {
            permissions,
            unread,
        })
    }

    /// Takes one back. Asked again with the same command it answers the same; one that is not
    /// there is `PermissionNotFound`.
    pub async fn withdraw_permission(
        &self,
        command_id: String,
        id: &str,
    ) -> Result<(), HarnessError> {
        let command = CommandContext::user(
            command_id,
            "permission.withdraw",
            serde_json::json!({ "id": id }),
        );
        if self.store.permission_withdrawn(&command).await? {
            return Ok(());
        }
        if !self.end_answer(id).await && !self.take_out(id).await? {
            return Err(HarnessError::PermissionNotFound);
        }
        self.store.record_withdrawal(command, id).await
    }

    fn of_session(thread: &ThreadId, live: &Live, busy: bool) -> Vec<StandingPermission> {
        let agent = live.opened.aylul_usage.as_ref();
        let agent = agent.map(|usage| usage.agent_slug.clone());
        (live.answers.iter())
            // The next message opens the session again, without it.
            .filter(|answer| busy || !answer.withdrawn)
            .map(|answer| StandingPermission {
                id: answer.id.clone(),
                scope: PermissionScope::Session,
                project_id: Some(live.project.clone()),
                agent: agent.clone(),
                thread_id: Some(thread.clone()),
                folder: None,
                allows: PermissionAllows::Answer,
                text: answer.words.clone(),
                asked: Some(answer.asked.clone()),
                since: Some(answer.at.clone()),
                withdraw: match answer.withdrawn {
                    true => Withdraw::Ending,
                    false => Withdraw::Here,
                },
            })
            .collect()
    }

    /// Every folder an answer can be kept in.
    async fn places(&self) -> Result<Vec<Place>, HarnessError> {
        let own: HashMap<ProjectId, PathBuf> = (self.projects.list().await?.into_iter())
            .filter_map(|project| Some((project.id, project.directory?.into())))
            .collect();
        let held = self.projects.lasting_permissions().await?;
        let mut places: Vec<_> = held
            .into_iter()
            .map(|held| Place {
                agent: None,
                apart: (held.project.as_ref()).and_then(|id| own.get(id)) != Some(&held.folder),
                held,
            })
            .collect();
        if self.sessions.config.aylul.is_some() {
            let agents = &self.sessions.owners.agents;
            for agent in agents.agents().await? {
                let home = agents.home(&agent.slug)?;
                places.push(Place {
                    agent: Some(agent.slug),
                    apart: false,
                    held: self.projects.lasting_in(None, &home).await?,
                });
            }
        }
        Ok(places)
    }

    /// Ends the session that keeps the answer, at its next message.
    async fn end_answer(&self, id: &str) -> bool {
        for slot in self.sessions.slots().await.into_values() {
            let Ok(mut live) = tokio::time::timeout(HELD, slot.lock()).await else {
                continue;
            };
            let Some(live) = live.as_mut() else { continue };
            if let Some(answer) = live.answers.iter_mut().find(|answer| answer.id == id) {
                answer.withdrawn = true;
                live.open_again();
                return true;
            }
        }
        false
    }

    async fn take_out(&self, id: &str) -> Result<bool, HarnessError> {
        for place in self.places().await? {
            let Ok(held) = &place.held.found else {
                continue;
            };
            let Some(found) = held.iter().find(|one| place.id(&one.id) == id) else {
                continue;
            };
            if found.shared {
                return Err(HarnessError::SettingNotOffered {
                    what: "withdrawing".into(),
                    id: found.text.clone(),
                    detail: Some(
                        "it is in the settings the repository shares: withdraw those in the \
                         project's settings"
                            .into(),
                    ),
                });
            }
            let FolderPermissions {
                project, folder, ..
            } = &place.held;
            return Ok(self
                .projects
                .withdraw_lasting_permission(project.as_ref(), folder, &found.id)
                .await?);
        }
        Ok(false)
    }
}
