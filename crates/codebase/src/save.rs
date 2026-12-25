//! One job: saving the text file the person edited, never over a newer one.
//!
//! A save names the file it was edited from by the digest it was opened with.
//! When the disk holds another, nothing is written and the answer carries what
//! is there, so the person sees both. Only a person saves: an agent writes with
//! its own tools, in its own folder.

use std::io::ErrorKind;
use std::path::Path;

use core_db::CommandContext;

use crate::endings::LineEndings;
use crate::replace::{Draft, NotReplaced};
use crate::scope::Asker;
use crate::text_file::{self, AccessTrouble, FileContent, MAX_FILE_BYTES, OnDisk, ProjectFile};
use crate::{Codebase, CodebaseError};

/// One file as the person wants it.
#[derive(Debug, Clone)]
pub struct FileSave {
    /// Relative to the project's folder.
    pub path: String,
    /// The `hash` the file was opened with; `None` makes a new file.
    pub base: Option<String>,
    /// Its whole text. In a file that is there, each line keeps its own line
    /// ending whatever this one uses; a new file is written as it is given.
    pub text: String,
}

/// What became of a save.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum SaveOutcome {
    /// The file holds the text; `hash` is the base of the next save.
    Saved { hash: String },
    /// The file is not the one that was opened; nothing was written. This is
    /// what is there now.
    Changed { current: ProjectFile },
    /// The file could not be written; it is as it was.
    NotSaved {
        reason: NotSaved,
        /// The reason in words, the system's own when it gave any.
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotSaved {
    /// Another program holds it open.
    InUse,
    /// It is marked read-only.
    ReadOnly,
    NoAccess,
    DiskFull,
    /// Its name says it holds secrets, which are not edited here.
    HoldsSecrets,
    /// The text holds a NUL, which no text file does.
    NotText,
    TooLarge,
    /// A file stands where one of its folders should be.
    NotAFolder,
    Failed,
}

impl SaveOutcome {
    fn refused(reason: NotSaved, message: impl Into<String>) -> Self {
        Self::NotSaved {
            reason,
            message: message.into(),
        }
    }

    fn failed(error: &std::io::Error) -> Self {
        let reason = match error.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => NotSaved::DiskFull,
            ErrorKind::ReadOnlyFilesystem => NotSaved::ReadOnly,
            _ => AccessTrouble::of(error).into(),
        };
        Self::refused(reason, error.to_string())
    }
}

impl From<AccessTrouble> for NotSaved {
    fn from(trouble: AccessTrouble) -> Self {
        match trouble {
            AccessTrouble::InUse => Self::InUse,
            AccessTrouble::NoAccess => Self::NoAccess,
            AccessTrouble::Failed => Self::Failed,
        }
    }
}

impl Codebase {
    /// Saves one text file of the asker's project. The same command again
    /// answers what it saved and writes nothing. One save runs at a time, and
    /// one begun ends even when its caller is gone, so its record is written.
    pub async fn save_file(
        &self,
        command_id: String,
        asker: Asker<'_>,
        save: FileSave,
    ) -> Result<SaveOutcome, CodebaseError> {
        let Asker::Person(project) = asker else {
            return Err(CodebaseError::GrantScope(
                "only the person saves a file here; write it with your own tools".into(),
            ));
        };
        let path = Codebase::person_path(&save.path)?;
        let dir = self.edited_folder(project).await?;
        self.touch(project).await;
        let params = serde_json::json!({
            "path": path, "base": save.base, "text": Codebase::hash(save.text.as_bytes()),
        });
        let ctx = CommandContext::user(command_id, "ProjectFileSave", params);
        let turn = self.inner.saves.clone().lock_owned().await;
        let (code, project) = (self.clone(), project.clone());
        let saving = tokio::spawn(async move {
            let _one_at_a_time = turn;
            if let Some(hash) = code.inner.store.saved_file(&ctx, &project).await? {
                return Ok(SaveOutcome::Saved { hash });
            }
            let written = {
                let path = path.clone();
                tokio::task::spawn_blocking(move || write(&dir, &path, &save))
            };
            let outcome = written.await.map_err(Codebase::stopped)??;
            if let SaveOutcome::Saved { hash } = &outcome {
                // Said here, or a turn that runs meanwhile could take it for its agent's.
                code.written(&project, std::slice::from_ref(&path), None);
                let store = &code.inner.store;
                store.record_save(&ctx, &project, &path, hash).await?;
            }
            Ok(outcome)
        });
        saving.await.map_err(Codebase::stopped)?
    }
}

/// Writes `save` at `path` under `dir` (blocking), when what is there is what
/// it was edited from.
fn write(dir: &Path, path: &str, save: &FileSave) -> Result<SaveOutcome, CodebaseError> {
    if save.text.contains('\0') {
        return Ok(SaveOutcome::refused(
            NotSaved::NotText,
            "the text holds a NUL character",
        ));
    }
    let found = Codebase::open(dir, path)?;
    let edited = LineEndings::plain(&save.text);
    let outcome = match (found.file.content, found.disk) {
        (FileContent::HoldsSecrets, _) => {
            SaveOutcome::refused(NotSaved::HoldsSecrets, "the file holds secrets")
        }
        (FileContent::Unreadable { reason, message }, _) => {
            SaveOutcome::refused(reason.into(), message)
        }
        // Already as the person wants it, as after a save whose record was not
        // written: there is nothing to put over it.
        (FileContent::Text { text, hash, .. }, _) if text == edited => SaveOutcome::Saved { hash },
        (
            FileContent::Text {
                hash,
                bom,
                read_only,
                ..
            },
            OnDisk::Text { real, raw },
        ) if save.base.as_ref() == Some(&hash) => {
            if read_only {
                return Ok(SaveOutcome::refused(
                    NotSaved::ReadOnly,
                    "the file is marked read-only",
                ));
            }
            let bytes = text_file::bytes(&LineEndings::restore(&raw, &edited), bom);
            put(dir, path, &bytes, || {
                Draft::over(&real, &bytes)?.replace(&real, &hash)
            })?
        }
        (FileContent::Missing, OnDisk::Absent { under, rest }) if save.base.is_none() => {
            let target = rest.split('/').fold(under, |at, part| at.join(part));
            put(dir, path, save.text.as_bytes(), || {
                if let Some(folder) = target.parent() {
                    std::fs::create_dir_all(folder)?;
                }
                Draft::create(&target, save.text.as_bytes())
            })?
        }
        (FileContent::Missing, OnDisk::Other) if save.base.is_none() => SaveOutcome::refused(
            NotSaved::NotAFolder,
            "a file stands where one of its folders should be",
        ),
        (content, _) => SaveOutcome::Changed {
            current: ProjectFile {
                path: found.file.path,
                content,
            },
        },
    };
    Ok(outcome)
}

/// Runs `write`, which puts `bytes` at `path`, and says what became of it.
fn put(
    dir: &Path,
    path: &str,
    bytes: &[u8],
    write: impl FnOnce() -> Result<(), NotReplaced>,
) -> Result<SaveOutcome, CodebaseError> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Ok(SaveOutcome::refused(
            NotSaved::TooLarge,
            format!("the text is over {MAX_FILE_BYTES} bytes"),
        ));
    }
    Ok(match write() {
        Ok(()) => SaveOutcome::Saved {
            hash: Codebase::hash(bytes),
        },
        Err(NotReplaced::Changed) => SaveOutcome::Changed {
            current: Codebase::open(dir, path)?.file,
        },
        Err(NotReplaced::Failed(error)) => SaveOutcome::failed(&error),
    })
}
