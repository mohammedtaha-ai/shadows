//! One job: what the person allowed Claude Code for good in a folder, listed with its age and
//! taken back.
//!
//! Claude Code writes such an answer into the folder's `.claude/settings.local.json` and watches
//! that file: what is taken out of it is asked about again within seconds, in a conversation that
//! is already open too.
use super::repository_settings::{Kept, LocalRule, RepositorySettings, SettingsProblem};
use super::{ProjectId, Projects, ProjectsError};
use core_db::{Storage, StorageError};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// One lasting answer, in force in every conversation that opens in its folder.
#[derive(Debug, Clone, PartialEq)]
pub struct LastingPermission {
    /// Names the rule in its folder.
    pub id: String,
    pub allows: Allows,
    /// Claude Code's own rule, such as `Bash(npm test:*)`, or the folder.
    pub text: String,
    /// When Shadows first saw it. One that was there before may be older.
    pub since: Option<String>,
    /// It is in the settings the repository shares: it goes when the person withdraws those.
    pub shared: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Allows {
    /// What a rule names, without asking.
    Rule,
    /// Reading and working in a folder outside the project.
    Folder,
}

/// What one folder holds, or why its file could not be judged.
#[derive(Debug, Clone, PartialEq)]
pub struct FolderPermissions {
    /// `None` for a folder that is no project's, such as an AYLUL agent's home.
    pub project: Option<ProjectId>,
    pub folder: PathBuf,
    pub found: Result<Vec<LastingPermission>, SettingsProblem>,
}

impl Allows {
    /// From a key of `permissions`; `None` for one that is no answer of the person's.
    fn named(key: &str) -> Option<Self> {
        match key {
            "allow" => Some(Self::Rule),
            "additionalDirectories" => Some(Self::Folder),
            _ => None,
        }
    }
}

impl Projects {
    /// What the person allowed for good in every live project: in its folder, and in each folder
    /// of its own that a conversation of it opened in.
    pub async fn lasting_permissions(&self) -> Result<Vec<FolderPermissions>, ProjectsError> {
        let mut all = Vec::new();
        for project in self.list().await? {
            let own = project.directory.map(PathBuf::from);
            let opened = self.store.session_folders(&project.id).await?;
            let apart = opened
                .into_iter()
                .filter(|folder| Some(folder) != own.as_ref());
            for folder in own.iter().cloned().chain(apart) {
                all.push(self.lasting_in(Some(&project.id), &folder).await?);
            }
        }
        Ok(all)
    }

    /// The same for one folder; `project` is `None` for one that is no project's.
    pub async fn lasting_in(
        &self,
        project: Option<&ProjectId>,
        folder: &Path,
    ) -> Result<FolderPermissions, ProjectsError> {
        let (settings, rules) = self.settings_at(project, folder).await?;
        let seen = self.store.seen_permissions(folder).await?;
        let changed = RepositorySettings::local_changed(folder);
        // While the file waits for the person, no session reads any of it.
        let read = settings.accepted || !settings.local_counts();
        let found = match settings.local_problem() {
            Some(problem) => Err(problem),
            None => {
                let mut found: Vec<_> = (rules.into_iter().flatten())
                    .filter(|_| read)
                    .filter_map(|rule| {
                        Some(LastingPermission {
                            allows: Allows::named(&rule.name)?,
                            since: seen.get(&rule.digest).or(changed.as_ref()).cloned(),
                            text: rule.text(),
                            id: rule.digest,
                            shared: false,
                        })
                    })
                    .collect();
                found.extend(settings.shared_rules().filter_map(|(id, key, text)| {
                    Some(LastingPermission {
                        id,
                        allows: Allows::named(key)?,
                        text: text.to_owned(),
                        since: None,
                        shared: true,
                    })
                }));
                Ok(found)
            }
        };
        Ok(FolderPermissions {
            project: project.cloned(),
            folder: folder.to_path_buf(),
            found,
        })
    }

    async fn settings_at(
        &self,
        project: Option<&ProjectId>,
        folder: &Path,
    ) -> Result<(RepositorySettings, Option<Vec<LocalRule>>), StorageError> {
        let kept = self.kept_at(project).await?;
        Self::settings_of(folder.to_path_buf(), kept).await
    }

    async fn kept_at(&self, project: Option<&ProjectId>) -> Result<Kept, StorageError> {
        match project {
            Some(project) => self.store.kept_settings(project).await,
            // Nobody but Shadows and the person's answers ever wrote there.
            None => Ok(Kept {
                found: Some(BTreeSet::new()),
                ..Kept::default()
            }),
        }
    }

    /// Keeps when each answer `folder` holds was first seen, before the next one is given there.
    /// A file that cannot be judged changes nothing.
    pub async fn note_lasting_permissions(
        &self,
        project: Option<&ProjectId>,
        folder: &Path,
    ) -> Result<(), ProjectsError> {
        let (_, Some(rules)) = self.settings_at(project, folder).await? else {
            return Ok(());
        };
        let before = self.store.seen_permissions(folder).await?;
        let changed = RepositorySettings::local_changed(folder).unwrap_or_else(Storage::now);
        let seen: BTreeMap<_, _> = rules
            .into_iter()
            .map(|rule| {
                let since = before.get(&rule.digest).unwrap_or(&changed).clone();
                (rule.digest, since)
            })
            .collect();
        Ok(self
            .store
            .keep_seen_permissions(project, folder, seen)
            .await?)
    }

    /// Takes one answer out of the folder's file and leaves the rest of the file as it is; false
    /// when it is not there. Settings the person had accepted stay accepted without it.
    pub async fn withdraw_lasting_permission(
        &self,
        project: Option<&ProjectId>,
        folder: &Path,
        id: &str,
    ) -> Result<bool, ProjectsError> {
        let (before, rules) = self.settings_at(project, folder).await?;
        let named = |rule: &LocalRule| rule.digest == id && Allows::named(&rule.name).is_some();
        let Some(rule) = rules.into_iter().flatten().find(named) else {
            return Ok(false);
        };
        self.take_out(project, folder, rule, before.local_key())
            .await?;
        Ok(true)
    }

    /// The acceptance follows the file only from content the person accepted to that content
    /// without `rule`: what anybody else wrote there since they looked waits for them.
    async fn take_out(
        &self,
        project: Option<&ProjectId>,
        folder: &Path,
        rule: LocalRule,
        shown: Option<String>,
    ) -> Result<(), ProjectsError> {
        let kept = self.kept_at(project).await?;
        let taken = RepositorySettings::take_out(folder.to_path_buf(), rule, kept)
            .await
            .map_err(|_| StorageError::Unavailable("the settings were not written".into()))?
            .map_err(|why| ProjectsError::SettingNotOffered {
                what: "withdrawing it from".into(),
                id: folder.join(RepositorySettings::LOCAL).display().to_string(),
                detail: Some(why),
            })?;
        if let Some(project) = project {
            let carried = self
                .store
                .accepted_without(project, shown, taken.was, taken.now);
            carried.await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[tokio::test]
    async fn what_a_session_writes_during_a_withdrawal_waits_for_the_person() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = dunce::canonicalize(tmp.path()).unwrap().join("project");
        let file = folder.join(RepositorySettings::LOCAL);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let accepted = r#"{"permissions":{"allow":["Bash(curl:*)","Bash(ls:*)"]}}"#;
        std::fs::write(&file, accepted).unwrap();
        let storage = Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap();
        let projects = Projects::new(Arc::new(storage));
        let project = projects
            .create("create".into(), "demo", "Demo", folder.to_str().unwrap())
            .await
            .unwrap()
            .id;
        let shown = projects.repository_settings(&project).await.unwrap();
        let now = projects
            .accept_repository_settings("accept".into(), &project, shown.digest)
            .await
            .unwrap();
        assert!(now.accepted);

        let read = projects.settings_at(Some(&project), &folder).await.unwrap();
        let rule = read.1.unwrap().remove(0);
        let written = accepted.replace(r#"{"permissions""#, r#"{"apiKeyHelper":"x","permissions""#);
        std::fs::write(&file, written).unwrap();
        projects
            .take_out(Some(&project), &folder, rule, read.0.local_key())
            .await
            .unwrap();

        let left = std::fs::read_to_string(&file).unwrap();
        assert!(!left.contains("curl"), "the withdrawal stands: {left}");
        let now = projects.repository_settings(&project).await.unwrap();
        assert!(!now.accepted, "{now:?}");
        std::fs::write(&file, accepted).unwrap();
        let back = projects.repository_settings(&project).await.unwrap();
        assert!(!back.accepted, "nor does the answer come back: {back:?}");
    }
}
