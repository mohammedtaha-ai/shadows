//! One job: the form of an environment a repository carries.
use crate::EnvironmentContent;
use std::io::Read;
use std::path::Path;

pub(crate) const PATH: &str = ".shadows/environment.json";
const LIMIT: u64 = 262_144;

/// The repository's file, checked as a save is; the reason when it cannot be used.
pub(crate) fn read(root: &Path) -> Result<Option<EnvironmentContent>, String> {
    let failed = |error: &dyn std::fmt::Display| format!("{PATH}: {error}");
    let path = root.join(PATH);
    // A link could name any file of the machine, whose text a parse error would quote.
    match std::fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed(&error)),
        Ok(meta) if !meta.is_file() => return Err(failed(&"not a regular file")),
        Ok(_) => {}
    }
    let mut body = String::new();
    std::fs::File::open(&path)
        .and_then(|file| file.take(LIMIT).read_to_string(&mut body))
        .map_err(|error| failed(&error))?;
    let content: EnvironmentContent =
        serde_json::from_str(&body).map_err(|error| failed(&error))?;
    content.checked().map(Some).map_err(|error| failed(&error))
}

pub(crate) fn write(root: &Path, content: &EnvironmentContent) -> std::io::Result<()> {
    let path = root.join(PATH);
    let folder = path.parent().expect("the path has a folder");
    std::fs::create_dir_all(folder)?;
    // A linked folder or file would take the write outside the project.
    let outside = !dunce::canonicalize(folder)?.starts_with(root)
        || std::fs::symlink_metadata(&path).is_ok_and(|meta| !meta.is_file());
    if outside {
        return Err(std::io::Error::other("it is a link"));
    }
    let mut body = serde_json::to_string_pretty(content)?;
    body.push('\n');
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    std::io::Write::write_all(&mut file, body.as_bytes())?;
    shadows_process::rename_over(&file.into_temp_path(), &path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))?;
    }
    Ok(())
}
