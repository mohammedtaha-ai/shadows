//! One job: the disk beside Git: which files another program holds, copies of the ignored files
//! the person named, and removing a folder Shadows made.
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What a folder is called between leaving its place and being removed.
const ASIDE: &str = "gone";

/// Runs work that blocks on the disk away from the async threads.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| format!("reading the disk failed: {error}"))
}

/// Those of `files` that another program holds in a way that would stop Git half way. One held
/// only for a moment, as a virus scanner does, is asked for again.
pub(crate) fn in_use(top: &Path, mut files: Vec<String>) -> Vec<String> {
    for wait in [0, 100, 300, 600] {
        if files.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(wait));
        files.retain(|file| is_held(&top.join(file)));
    }
    files
}

/// Git replaces a file by removing it and writing a new one, so both must be allowed. Opening
/// it changes nothing. A read-only file cannot be opened for writing, and Git replaces it.
#[cfg(windows)]
fn is_held(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const WRITE: u32 = 0x4000_0000;
    const SHARE_ALL: u32 = 7;
    const NOT_THROUGH_LINKS: u32 = 0x0020_0000;
    let Ok(found) = std::fs::symlink_metadata(path) else {
        return false;
    };
    let access = match found.is_file() && !found.permissions().readonly() {
        true => DELETE | WRITE,
        false => DELETE,
    };
    let opened = std::fs::OpenOptions::new()
        .access_mode(access)
        .share_mode(SHARE_ALL)
        .custom_flags(NOT_THROUGH_LINKS)
        .open(path);
    // A file that went meanwhile is held by nobody; any other refusal would meet Git too.
    opened.is_err_and(|error| error.kind() != io::ErrorKind::NotFound)
}

/// Elsewhere an open file can be replaced.
#[cfg(not(windows))]
fn is_held(_: &Path) -> bool {
    false
}

/// The folders above `files` that are not there yet, the outermost first. A file with the name
/// of a folder is no folder.
pub(crate) fn missing_folders<'a>(
    top: &Path,
    files: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    let there = |folder: &str| {
        let found = std::fs::symlink_metadata(top.join(folder));
        found.is_ok_and(|found| found.is_dir())
    };
    let mut missing = BTreeSet::new();
    for file in files {
        for (at, _) in file.match_indices('/') {
            let folder = &file[..at];
            if !missing.contains(folder) && !there(folder) {
                missing.insert(folder.to_string());
            }
        }
    }
    missing.into_iter().collect()
}

/// Copies `paths` from one project folder to another, where nothing is there yet. Answers those
/// it could not copy, by path only.
pub(crate) fn copy_all(from: &Path, to: &Path, paths: &[String]) -> Vec<String> {
    let mut failed = Vec::new();
    for path in paths {
        if copy(&from.join(path), &to.join(path)).is_err() {
            failed.push(path.clone());
        }
    }
    failed
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let found = std::fs::symlink_metadata(from)?;
    if found.is_symlink() {
        // It may lead anywhere, the person's own folder included.
        return Err(io::Error::other("a link is not copied"));
    }
    if found.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    if let Some(above) = to.parent() {
        std::fs::create_dir_all(above)?;
    }
    if std::fs::symlink_metadata(to).is_ok() {
        return Ok(());
    }
    std::fs::copy(from, to).map(|_| ())
}

/// Whether the two hold the same bytes, a folder with everything in it.
pub(crate) fn same(one: &Path, other: &Path) -> bool {
    let read = || -> io::Result<bool> {
        let (a, b) = (
            std::fs::symlink_metadata(one)?,
            std::fs::symlink_metadata(other)?,
        );
        if a.is_symlink() || b.is_symlink() || a.is_dir() != b.is_dir() {
            return Ok(false);
        }
        if !a.is_dir() {
            return Ok(a.len() == b.len() && std::fs::read(one)? == std::fs::read(other)?);
        }
        for entry in std::fs::read_dir(one)? {
            let name = entry?.file_name();
            if !same(&one.join(&name), &other.join(&name)) {
                return Ok(false);
            }
        }
        Ok(true)
    };
    read().unwrap_or(false)
}

/// Where `top` waits to be removed.
pub(crate) fn aside(top: &Path) -> PathBuf {
    top.with_extension(ASIDE)
}

/// Takes `top` out of its place in one step. While a program works in it Windows refuses, and
/// nothing in it has changed: a folder is never left half removed where a work is looked for.
pub(crate) fn move_aside(top: &Path) -> io::Result<()> {
    let mut last = Ok(());
    for wait in [0, 200, 500, 1000] {
        std::thread::sleep(Duration::from_millis(wait));
        last = std::fs::rename(top, aside(top));
        match &last {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {}
            _ => break,
        }
    }
    last
}

/// Removes what `move_aside` took out. A link inside is removed, never what it leads to.
pub(crate) fn remove_aside(top: &Path) -> io::Result<()> {
    let mut last = Ok(());
    for wait in [0, 200, 500, 1000] {
        std::thread::sleep(Duration::from_millis(wait));
        last = std::fs::remove_dir_all(aside(top));
        match &last {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(_) => {}
            Ok(()) => break,
        }
    }
    last
}
