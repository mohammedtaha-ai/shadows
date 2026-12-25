//! One job: what stands on disk at a path of the project, by its real path.
//!
//! Every check that a file is the project's own ends here: each folder on the
//! way must be itself, not a link or another name of one, inside the folder's
//! real path. An absent path is judged by its nearest existing folder, so one
//! under a link out of the project is refused, never answered as absent.

use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use crate::{Codebase, CodebaseError};

/// What stands at a path.
pub(crate) enum Place {
    /// A regular file: its path as the disk writes it, and its real path.
    File {
        path: String,
        real: PathBuf,
    },
    Folder,
    /// Neither a file nor a folder: a device or a pipe.
    Other,
    /// Nothing: the real path of its nearest existing folder, and the rest.
    Missing {
        under: PathBuf,
        rest: String,
    },
    /// A file stands where one of its folders should be.
    UnderFile,
    /// It goes through a link or a junction, or the system reads the name as
    /// another file's.
    Elsewhere,
    /// The project's own folder is not there.
    NoProject,
    Unreadable {
        path: String,
        error: Error,
    },
}

impl Codebase {
    /// What stands at `rel`, a path `inside` answered, under `dir` (blocking).
    pub(crate) fn standing_at(dir: &Path, rel: &str) -> Place {
        let Ok(canonical_dir) = std::fs::canonicalize(dir) else {
            return Place::NoProject;
        };
        let unreadable = |path: &str, error| Place::Unreadable {
            path: path.to_string(),
            error,
        };
        let parts: Vec<&str> = rel.split('/').collect();
        for depth in (0..=parts.len()).rev() {
            let prefix = parts[..depth].join("/");
            let here = dir.join(&prefix);
            match std::fs::symlink_metadata(&here) {
                Ok(_) => {}
                Err(error)
                    if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
                {
                    continue;
                }
                Err(error) => return unreadable(&prefix, error),
            }
            let real = match std::fs::canonicalize(&here) {
                Ok(real) => real,
                // The entry is there and what it leads to is not: a broken link.
                Err(error) if error.kind() == ErrorKind::NotFound => return Place::Elsewhere,
                Err(error) => return unreadable(&prefix, error),
            };
            let itself = if prefix.is_empty() {
                real == canonical_dir
            } else {
                Codebase::real_path_is(&real, &canonical_dir, &prefix)
            };
            if !itself {
                return Place::Elsewhere;
            }
            let meta = match std::fs::metadata(&real) {
                Ok(meta) => meta,
                Err(error) => return unreadable(&prefix, error),
            };
            if depth < parts.len() {
                return if meta.is_dir() {
                    Place::Missing {
                        under: real,
                        rest: parts[depth..].join("/"),
                    }
                } else {
                    Place::UnderFile
                };
            }
            return if meta.is_dir() {
                Place::Folder
            } else if meta.is_file() {
                Place::File {
                    path: Codebase::relative(&canonical_dir, &real).unwrap_or(prefix),
                    real,
                }
            } else {
                Place::Other
            };
        }
        Place::NoProject
    }

    /// The path a person named, cleaned, or the refusal: `inside`, and nothing
    /// under `.git`, whatever its case or its short Windows name, and no name
    /// the system would read as another file's or as a device.
    pub(crate) fn person_path(path: &str) -> Result<String, CodebaseError> {
        let refuse = |why: &str| Err(CodebaseError::InvalidCommand(why.into()));
        let rel = Codebase::inside(path)?;
        let parts: Vec<&str> = rel
            .split('/')
            .filter(|part| !part.is_empty() && *part != ".")
            .collect();
        if parts.is_empty() {
            return refuse("name a file of the project");
        }
        for part in &parts {
            if is_gits(part) {
                return refuse("nothing under .git is read or written here");
            }
            if part.chars().any(char::is_control) || (cfg!(windows) && !is_windows_name(part)) {
                return refuse("the path holds a name this system does not keep as written");
            }
        }
        Ok(parts.join("/"))
    }
}

/// Whether `name` reaches git's own folder: `.git` in any case, with the dots
/// and spaces Windows drops, and `git~1`, its short name there.
fn is_gits(name: &str) -> bool {
    let name = name.trim_end_matches(['.', ' ']).to_lowercase();
    name == ".git"
        || name
            .strip_prefix("git~")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether Windows keeps `name` as it is written: no character it forbids, no
/// trailing dot or space, which it drops, and no device (`NUL`, `con.txt`).
fn is_windows_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end()
        .to_uppercase();
    let port = ["COM", "LPT"].iter().any(|kind| {
        stem.strip_prefix(kind).is_some_and(|n| {
            let mut n = n.chars();
            matches!(n.next(), Some('0'..='9' | '¹' | '²' | '³')) && n.next().is_none()
        })
    });
    let device = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    );
    !(port
        || device
        || name.ends_with(['.', ' '])
        || name.contains(['<', '>', ':', '"', '|', '?', '*']))
}
