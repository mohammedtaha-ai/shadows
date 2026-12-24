//! One job: where a program named on `PATH` runs from.
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Where `command` runs from: itself when it names a path, else the first match
/// on `path` (a `PATH` value), and on Windows with each `PATHEXT` ending, so an
/// npm `.cmd` shim is found.
pub fn find_command(command: &str, path: &OsStr) -> Option<PathBuf> {
    let named = Path::new(command);
    // On Windows a bare name runs only with one of `PATHEXT`'s endings: a file with
    // none (a Unix script beside its `.cmd`) is not a program there.
    let endings: Vec<String> = if cfg!(windows) && named.extension().is_none() {
        let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        pathext
            .split(';')
            .filter(|e| !e.is_empty())
            .map(str::to_lowercase)
            .collect()
    } else {
        vec![String::new()]
    };
    let try_in = |base: &Path| {
        endings.iter().find_map(|ending| {
            let mut candidate = base.as_os_str().to_owned();
            candidate.push(ending);
            let candidate = PathBuf::from(candidate);
            candidate.is_file().then_some(candidate)
        })
    };
    if named.components().count() > 1 || named.is_absolute() {
        return try_in(named);
    }
    std::env::split_paths(path).find_map(|dir| try_in(&dir.join(command)))
}
