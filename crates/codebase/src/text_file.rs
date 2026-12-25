//! One job: opening one file of a project for the person to read and edit.
//!
//! What cannot be edited as text is an answer that says what it is, never a
//! failure: a binary file, one too large, a folder, one that is not there, one
//! that holds secrets, one this process cannot read.

use std::io::{Error, ErrorKind, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::endings::LineEndings;
use crate::place::Place;
use crate::{Codebase, CodebaseError};
use core_projects::ProjectId;

/// The largest file opened for editing, in bytes.
pub const MAX_FILE_BYTES: u64 = 1_048_576;

const BOM: &str = "\u{feff}";

/// One path of a project, as the person's editor opens it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct ProjectFile {
    /// Relative to the project's folder, with '/', written as the disk writes it.
    pub path: String,
    #[serde(flatten)]
    pub content: FileContent,
}

/// What a path holds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum FileContent {
    Text {
        /// The file's text, every line ending as `\n` and without its byte order
        /// mark; a save puts both back as they were.
        text: String,
        /// The digest of the file's bytes, which a save names as its base.
        hash: String,
        size: u64,
        line_endings: LineEndings,
        /// It begins with a byte order mark.
        bom: bool,
        /// Its last line ends with a line ending.
        final_newline: bool,
        /// It is marked read-only, so a save is refused.
        read_only: bool,
    },
    Binary {
        size: u64,
    },
    /// Text that is not UTF-8, such as UTF-16 or Windows-1256.
    OtherEncoding {
        size: u64,
    },
    TooLarge {
        size: u64,
        limit: u64,
    },
    /// Its name says it holds secrets; it was not opened.
    HoldsSecrets,
    Folder,
    Missing,
    Unreadable {
        reason: AccessTrouble,
        /// The system's own words.
        message: String,
    },
}

/// Why this process cannot reach a file that is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccessTrouble {
    /// Another program holds it open.
    InUse,
    NoAccess,
    Failed,
}

impl AccessTrouble {
    pub(crate) fn of(error: &Error) -> Self {
        // Sharing violation, lock violation, a file mapped into memory.
        if cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33 | 1224)) {
            Self::InUse
        } else if error.kind() == ErrorKind::PermissionDenied {
            Self::NoAccess
        } else {
            Self::Failed
        }
    }
}

/// What a save needs of the file it opened, which the person is not told.
pub(crate) enum OnDisk {
    /// Its real path, and its text as the file writes it, without the byte order mark.
    Text { real: PathBuf, raw: String },
    /// Nothing there: the real path of the nearest folder, and the rest of the path.
    Absent { under: PathBuf, rest: String },
    /// Nothing a save can replace or make.
    Other,
}

pub(crate) struct Opened {
    pub(crate) file: ProjectFile,
    pub(crate) disk: OnDisk,
}

impl Codebase {
    /// The file at `path` of the project, or what stands there instead. A path
    /// outside the project, under `.git` or through a link is refused.
    pub async fn file(
        &self,
        project: &ProjectId,
        path: &str,
    ) -> Result<ProjectFile, CodebaseError> {
        let path = Codebase::person_path(path)?;
        let dir = self.edited_folder(project).await?;
        self.touch(project).await;
        let opened = tokio::task::spawn_blocking(move || Codebase::open(&dir, &path));
        Ok(opened.await.map_err(Codebase::stopped)??.file)
    }

    /// The folder of a project whose files the person edits, or the refusal.
    pub(crate) async fn edited_folder(
        &self,
        project: &ProjectId,
    ) -> Result<PathBuf, CodebaseError> {
        let folder = self.inner.projects.get(project).await?.directory;
        folder
            .map(PathBuf::from)
            .ok_or_else(|| CodebaseError::InvalidCommand("the project has no folder".into()))
    }

    /// A blocking task that did not end by itself.
    pub(crate) fn stopped(error: tokio::task::JoinError) -> CodebaseError {
        core_db::StorageError::Unavailable(format!("the file work stopped: {error}")).into()
    }

    pub(crate) fn hash(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    /// Opens `path`, one `person_path` answered, under `dir` (blocking).
    pub(crate) fn open(dir: &Path, path: &str) -> Result<Opened, CodebaseError> {
        let is = |content| Opened {
            file: ProjectFile {
                path: path.to_string(),
                content,
            },
            disk: OnDisk::Other,
        };
        if Codebase::secret_path(path) {
            return Ok(is(FileContent::HoldsSecrets));
        }
        let failed = |error: &Error| FileContent::Unreadable {
            reason: AccessTrouble::of(error),
            message: error.to_string(),
        };
        match Codebase::standing_at(dir, path) {
            Place::NoProject => Err(CodebaseError::InvalidCommand(
                "the project's folder is not there".into(),
            )),
            Place::Elsewhere => Err(CodebaseError::InvalidCommand(
                "the path goes through a link; open the file it leads to".into(),
            )),
            Place::Folder => Ok(is(FileContent::Folder)),
            Place::Other => Ok(is(failed(&Error::other("it is not a regular file")))),
            Place::UnderFile => Ok(is(FileContent::Missing)),
            Place::Unreadable { error, .. } => Ok(is(failed(&error))),
            Place::Missing { under, rest } => Ok(Opened {
                disk: OnDisk::Absent { under, rest },
                ..is(FileContent::Missing)
            }),
            Place::File { path, real } => {
                let (content, raw) = match read(&real) {
                    Ok(read) => read,
                    Err(error) => (failed(&error), None),
                };
                Ok(Opened {
                    file: ProjectFile { path, content },
                    disk: raw.map_or(OnDisk::Other, |raw| OnDisk::Text { real, raw }),
                })
            }
        }
    }
}

/// What the regular file at `real` holds, and its text as it is written.
fn read(real: &Path) -> Result<(FileContent, Option<String>), Error> {
    let file = std::fs::File::open(real)?;
    let meta = file.metadata()?;
    let too_large = |size| {
        let limit = MAX_FILE_BYTES;
        Ok((FileContent::TooLarge { size, limit }, None))
    };
    if meta.len() > MAX_FILE_BYTES {
        return too_large(meta.len());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    // It may have grown since its size was taken.
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    let size = bytes.len() as u64;
    if size > MAX_FILE_BYTES {
        return too_large(size);
    }
    let utf_16 = bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]);
    if !utf_16 && bytes.contains(&0) {
        return Ok((FileContent::Binary { size }, None));
    }
    let hash = Codebase::hash(&bytes);
    let Ok(whole) = String::from_utf8(bytes) else {
        return Ok((FileContent::OtherEncoding { size }, None));
    };
    let (bom, raw) = match whole.strip_prefix(BOM) {
        Some(rest) => (true, rest.to_string()),
        None => (false, whole),
    };
    let content = FileContent::Text {
        text: LineEndings::plain(&raw),
        hash,
        size,
        line_endings: LineEndings::of(&raw),
        bom,
        final_newline: raw.ends_with(['\n', '\r']),
        read_only: meta.permissions().readonly(),
    };
    Ok((content, Some(raw)))
}

/// The bytes a file of `raw` text holds.
pub(crate) fn bytes(raw: &str, bom: bool) -> Vec<u8> {
    let mark = if bom { BOM } else { "" };
    [mark.as_bytes(), raw.as_bytes()].concat()
}
