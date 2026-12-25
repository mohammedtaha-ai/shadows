//! One job: the person's answer to the programs a folder's own Git settings name.
//!
//! Git starts such a program on a plain status, add or checkout. It is answered apart from the
//! Claude Code settings: a conversation can open without those, but no work can start in a folder
//! whose Git would run what nobody accepted, so a no to the first must not cost the second.
use super::git_programs;
use super::repository_settings::{Kept, SettingsFile, SettingsItem};
use std::path::Path;

/// How the settings file of a repository, or of a submodule, is named in an answer.
const CONFIG: &str = ".git/config";

/// The programs a folder's own Git settings name, and whether the person accepted exactly those.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct GitPrograms {
    /// Names every program listed with its command; accepting sends it back. Absent when there
    /// is none, and when a file could not be read: that one has to be mended first.
    pub digest: Option<String>,
    /// While false and a file is listed, no work starts in the folder.
    pub accepted: bool,
    /// The person said no to exactly these, and nothing has to ask again.
    pub refused: bool,
    /// Only files that name a program, or could not be read.
    pub files: Vec<SettingsFile>,
}

impl GitPrograms {
    pub(crate) async fn read(folder: &Path, kept: &Kept) -> Self {
        Self::judged(git_programs::read(folder).await, kept)
    }

    fn judged(files: Vec<SettingsFile>, kept: &Kept) -> Self {
        let mut found = Self {
            files,
            ..Self::default()
        };
        if let Some(keys) = found.keys() {
            found.accepted = keys.iter().all(|key| kept.accepted.contains(key));
            found.digest = Some(SettingsFile::sha256(keys.join("\n").as_bytes()));
            found.refused = !found.accepted && kept.refused_git == found.digest;
        }
        found
    }

    /// Whether Git may not run in the folder as its settings stand.
    pub fn waits(&self) -> bool {
        !self.files.is_empty() && !self.accepted
    }

    /// Each program by its key and the file that names it; a file Git cannot read by itself.
    pub fn named(&self) -> Vec<String> {
        let of = |file: &SettingsFile| match file.items.is_empty() {
            true => vec![file.path.clone()],
            false => (file.items.iter())
                .filter_map(|item| match item {
                    SettingsItem::GitProgram { name, .. } => {
                        Some(format!("{name} ({})", file.path))
                    }
                    _ => None,
                })
                .collect(),
        };
        self.files.iter().flat_map(of).collect()
    }

    /// What an acceptance records of each file. `None` when there is nothing to accept, or a
    /// file that could not be read.
    pub(crate) fn keys(&self) -> Option<Vec<String>> {
        if self.files.is_empty() {
            return None;
        }
        self.files.iter().map(SettingsFile::key).collect()
    }

    /// Whether a recorded acceptance is of one of these files.
    pub(crate) fn recorded(key: &str) -> bool {
        key.rsplit_once(' ')
            .is_some_and(|(path, _)| path == CONFIG || path.ends_with("/.git/config"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository_settings::Answer;

    fn file(path: &str, command: &str) -> SettingsFile {
        SettingsFile {
            path: path.into(),
            digest: Some(SettingsFile::sha256(command.as_bytes())),
            problem: None,
            items: vec![SettingsItem::GitProgram {
                name: "filter.pack.clean".into(),
                command: command.into(),
            }],
        }
    }

    #[test]
    fn a_yes_covers_these_commands_and_one_changed_letter_waits_again() {
        let shown = || vec![file(CONFIG, "pack %f"), file("lib/.git/config", "pack %f")];
        let found = GitPrograms::judged(shown(), &Kept::default());
        assert!(found.waits() && found.digest.is_some());
        let yes = Answer::GitAccepted(found.keys().unwrap());
        let kept = Kept::default().answered(yes);
        assert!(!GitPrograms::judged(shown(), &kept).waits());
        // A copy of the project without the submodule is covered by the same yes.
        assert!(!GitPrograms::judged(vec![file(CONFIG, "pack %f")], &kept).waits());
        assert!(GitPrograms::judged(vec![file(CONFIG, "pakc %f")], &kept).waits());
    }

    #[test]
    fn a_no_to_the_projects_hooks_leaves_a_yes_to_its_git_programs() {
        let found = GitPrograms::judged(vec![file(CONFIG, "pack %f")], &Kept::default());
        let kept = Kept::default()
            .answered(Answer::Accepted(vec![".mcp.json abc".into()]))
            .answered(Answer::GitAccepted(found.keys().unwrap()));
        assert!(kept.accepted.contains(".mcp.json abc"));
        let kept = kept.answered(Answer::Refused("shown".into()));
        assert!(!kept.accepted.contains(".mcp.json abc"));
        assert!(!GitPrograms::judged(found.files.clone(), &kept).waits());
        // The no to one stays when the other is answered.
        let kept = kept.answered(Answer::GitRefused(found.digest.clone().unwrap()));
        let now = GitPrograms::judged(found.files, &kept);
        assert!(now.waits() && now.refused);
        assert_eq!(kept.refused.as_deref(), Some("shown"));
    }

    #[test]
    fn a_file_that_could_not_be_read_waits_and_cannot_be_accepted() {
        let unread = SettingsFile {
            digest: None,
            problem: Some(crate::SettingsProblem::Unreadable),
            items: Vec::new(),
            ..file(CONFIG, "")
        };
        let found = GitPrograms::judged(vec![unread], &Kept::default());
        assert!(found.waits() && found.digest.is_none());
    }
}
