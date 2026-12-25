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

/// The names on the way to an absolute path, `.` and `..` walked.
fn parts(path: &Path) -> Option<Vec<String>> {
    let mut path = path.to_str()?.to_string();
    if cfg!(windows) {
        path = path.replace('\\', "/");
        path = path.strip_prefix("//?/").unwrap_or(&path).to_string();
    }
    let mut parts: Vec<String> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()?),
            part => parts.push(part.to_string()),
        }
    }
    Some(parts)
}

/// `full` below `dir`, both absolute, as the file system compares names; `None`
/// when it is not below it.
fn below(dir: &Path, full: &Path) -> Option<String> {
    let (dir, full) = (parts(dir)?, parts(full)?);
    let same = |(a, b): (&String, &String)| Codebase::path_key(a) == Codebase::path_key(b);
    let below = full.len() > dir.len() && dir.iter().zip(&full).all(same);
    below.then(|| full[dir.len()..].join("/"))
}

/// What a tool working in `dir` means by `path`, as a whole path.
fn whole(dir: &Path, path: &str) -> PathBuf {
    let drive = |path: &str| {
        // A shell on Windows writes `C:\a` as `/c/a`.
        let (drive, rest) = path.strip_prefix('/')?.split_once('/')?;
        (cfg!(windows) && drive.len() == 1).then(|| format!("{drive}:/{rest}"))
    };
    dir.join(drive(path).unwrap_or_else(|| path.to_string()))
}

impl Codebase {
    /// The file of the project in `dir` that a tool working there named `path`:
    /// absolute or relative to `dir`, whatever its slashes and, on Windows, its
    /// case. Answers it relative to `dir` with '/', or `None` outside it. The
    /// disk is asked only for one that is not below `dir` by its name.
    pub fn named_inside(dir: &Path, path: &str) -> Option<String> {
        let full = whole(dir, path);
        below(dir, &full).or_else(|| {
            // One of the two may be reached through a link or a short name.
            let real = std::fs::canonicalize(full.parent()?).ok()?;
            below(
                &std::fs::canonicalize(dir).ok()?,
                &real.join(full.file_name()?),
            )
        })
    }

    /// The whole path, with '/', of what a tool working in `dir` named, when it lies outside
    /// `dir`; `None` for what `named_inside` answers, and for `dir` itself.
    pub fn named_outside(dir: &Path, path: &str) -> Option<String> {
        if Self::named_inside(dir, path).is_some() {
            return None;
        }
        let named = parts(&whole(dir, path))?.join("/");
        if Self::path_key(&named) == Self::path_key(&parts(dir)?.join("/")) {
            return None;
        }
        Some(match (cfg!(windows), named.contains(':')) {
            // A share: `//server/folder`.
            (true, false) => format!("//{named}"),
            (true, true) => named,
            (false, _) => format!("/{named}"),
        })
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_a_tool_names_is_found_however_it_is_spelled() {
        let dir = tempfile::tempdir().unwrap();
        let named = |path: &str| Codebase::named_inside(dir.path(), path);
        let full = dir.path().join("web").join("a.txt");
        let full = full.to_str().unwrap();
        let mut spellings = vec![
            full.to_string(),
            "web/a.txt".into(),
            "./x/../web/a.txt".into(),
        ];
        if cfg!(windows) {
            spellings.push(full.replace('\\', "/"));
            spellings.push("web\\a.txt".into());
            spellings.push(format!("/{}", full.replace('\\', "/").replacen(':', "", 1)));
        }
        for path in spellings {
            assert_eq!(named(&path).as_deref(), Some("web/a.txt"), "{path}");
        }
        if cfg!(windows) {
            let shouted = named(&full.to_uppercase()).unwrap();
            assert_eq!(Codebase::path_key(&shouted), "web/a.txt");
        }
        assert_eq!(named("../elsewhere/a.txt"), None);
        assert_eq!(named(dir.path().to_str().unwrap()), None);

        let outside = |path: &str| Codebase::named_outside(dir.path(), path);
        let beside = dir.path().parent().unwrap().join("elsewhere").join("a.txt");
        let beside = beside.to_str().unwrap().replace('\\', "/");
        assert_eq!(outside("../elsewhere/a.txt"), Some(beside.clone()));
        assert_eq!(outside(&beside), Some(beside));
        assert_eq!(outside(full), None);
        assert_eq!(outside(dir.path().to_str().unwrap()), None);
    }
}
