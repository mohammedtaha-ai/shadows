//! Validation and storage of portable mockup files.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use core_db::StorageError;
use sha2::{Digest, Sha256};

use crate::{DesignError, MockupFile, MockupRevision, SaveMockup};

pub(super) const MAX_FILES: usize = 200;
const MAX_BYTES: usize = 10 * 1024 * 1024;

fn invalid(message: impl Into<String>) -> DesignError {
    DesignError::InvalidCommand(message.into())
}

fn too_big() -> DesignError {
    invalid("a mockup holds at most 10 MiB: compress its images or drop unused fonts")
}

/// An exported visual can stand alone alongside the original source.
fn generated_page(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, DesignError> {
    let visuals: Vec<_> = files
        .keys()
        .filter(|path| !path.starts_with("source/"))
        .filter(|path| Bundle::media(path).starts_with("image/"))
        .collect();
    let [image] = visuals.as_slice() else {
        return Err(invalid(
            "the mockup has no index.html: name its first page index.html, save the folder your \
             build wrote (such as dist), or give one exported SVG, PNG, JPEG or WebP",
        ));
    };
    Ok(format!(
        "<style>body{{margin:0}}img{{display:block;max-width:100%;margin:auto}}\
         </style><img src=\"{image}\" alt=\"Design\">"
    )
    .into_bytes())
}

/// Adds the files of `folder`, a folder inside `workspace`, under `prefix`. Dependencies,
/// hidden files, source maps and links are left out.
fn read_folder(
    workspace: &Path,
    folder: &str,
    prefix: &str,
    files: &mut BTreeMap<String, Vec<u8>>,
    warnings: &mut Vec<String>,
) -> Result<(), DesignError> {
    let home = workspace.canonicalize().map_err(io_failure)?;
    let root = home.join(folder).canonicalize().map_err(|_| {
        invalid(format!(
            "no folder {folder} in your workspace {}",
            workspace.display()
        ))
    })?;
    if !root.starts_with(&home) || !root.is_dir() {
        return Err(invalid(format!(
            "{folder} is not a folder of your workspace {}: build there, then save",
            workspace.display()
        )));
    }
    let mut waiting = vec![root.clone()];
    let mut bytes_read = 0;
    let mut found = 0;
    while let Some(dir) = waiting.pop() {
        for entry in fs::read_dir(&dir).map_err(io_failure)? {
            let entry = entry.map_err(io_failure)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let kind = entry.file_type().map_err(io_failure)?;
            if name.starts_with('.') || name.ends_with(".map") || name == "node_modules" {
                continue;
            }
            let path = entry.path();
            if kind.is_dir() {
                waiting.push(path);
                continue;
            }
            let relative = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy();
            let relative = relative.replace('\\', "/");
            if !kind.is_file() || !safe_path(&relative) {
                warnings.push(format!("left out {relative}: a link or an unusual name"));
                continue;
            }
            found += 1;
            bytes_read += entry.metadata().map_err(io_failure)?.len() as usize;
            if found > MAX_FILES {
                return Err(invalid(format!(
                    "{folder} holds more than {MAX_FILES} files: save the built output, not \
                     the whole project"
                )));
            }
            if bytes_read > MAX_BYTES {
                return Err(too_big());
            }
            files.insert(
                format!("{prefix}{relative}"),
                fs::read(&path).map_err(io_failure)?,
            );
        }
    }
    if found == 0 {
        return Err(invalid(format!("{folder} is empty")));
    }
    Ok(())
}

pub(super) struct Bundle {
    pub files: BTreeMap<String, Vec<u8>>,
}

pub(super) struct StagedBundle {
    bundle: Bundle,
    folder: PathBuf,
    staging: tempfile::TempDir,
}

impl StagedBundle {
    /// The writer still owns the revision allocation when this changes the public folder.
    pub(super) fn publish(self) -> Result<(), DesignError> {
        if self.folder.exists() {
            check_local(&self.folder)?;
            if self.bundle.files.iter().all(|(name, bytes)| {
                exact_bytes(&self.folder, name, bytes.len()).is_ok_and(|found| found == *bytes)
            }) {
                return Ok(());
            }
            let orphan = self
                .folder
                .with_file_name(format!(".orphan-{}", uuid::Uuid::new_v4()));
            fs::rename(&self.folder, orphan).map_err(io_failure)?;
        }
        fs::rename(self.staging.path(), &self.folder).map_err(io_failure)?;
        Ok(())
    }
}

impl Bundle {
    /// The files one save asks for: a folder of the conversation's workspace, files sent
    /// inline, or either of them over the files of `head`. The second value names what the
    /// designer should know and may still ignore.
    pub(super) fn from_input(
        input: &SaveMockup,
        workspace: &Path,
        head: Option<(&Path, &MockupRevision)>,
    ) -> Result<(Self, Vec<String>), DesignError> {
        let mut warnings = Vec::new();
        let mut files = match head {
            Some((root, revision)) if input.update => Self::read(root, revision)?.files,
            _ => BTreeMap::new(),
        };
        for path in &input.remove {
            let inside = format!("{}/", path.trim_end_matches('/'));
            files.retain(|name, _| name != path && !name.starts_with(&inside));
        }
        if let Some(folder) = &input.folder {
            // A new build names its files anew, so the folder replaces every page file.
            files.retain(|name, _| name.starts_with("source/"));
            read_folder(workspace, folder, "", &mut files, &mut warnings)?;
        }
        if let Some(source) = &input.source {
            files.retain(|name, _| !name.starts_with("source/"));
            read_folder(workspace, source, "source/", &mut files, &mut warnings)?;
        }
        for file in &input.files {
            if !safe_path(&file.path) {
                return Err(invalid(format!("invalid path {}", file.path)));
            }
            if file.content.len() > MAX_BYTES.div_ceil(3) * 4 {
                return Err(too_big());
            }
            let bytes = match file.encoding.as_deref().unwrap_or("utf8") {
                "utf8" => file.content.as_bytes().to_vec(),
                "base64" => STANDARD
                    .decode(&file.content)
                    .map_err(|_| invalid(format!("invalid base64 for {}", file.path)))?,
                other => {
                    return Err(invalid(format!(
                        "unknown encoding {other} for {}: use utf8 or base64",
                        file.path
                    )));
                }
            };
            files.insert(file.path.clone(), bytes);
        }
        if files.is_empty() {
            return Err(invalid(
                "a mockup needs files: give `folder` (a folder of your workspace) or `files`",
            ));
        }
        if !files.contains_key("index.html") {
            files.insert("index.html".into(), generated_page(&files)?);
        }
        if files.len() > MAX_FILES {
            return Err(invalid(format!(
                "a mockup holds at most {MAX_FILES} files, this one has {}: save the built \
                 output, not the whole project",
                files.len()
            )));
        }
        if files.values().map(Vec::len).sum::<usize>() > MAX_BYTES {
            return Err(too_big());
        }
        // Two names that differ by case are one file on Windows and macOS.
        let mut names = BTreeSet::new();
        for name in files.keys() {
            if !names.insert(name.to_lowercase()) {
                return Err(invalid(format!("two files are named {name}")));
            }
        }
        let bundle = Self { files };
        warnings.extend(bundle.check()?);
        Ok((bundle, warnings))
    }

    /// Every region has its own id and names a page of the mockup.
    pub(super) fn check_regions(&self, regions: &[crate::MockupRegion]) -> Result<(), DesignError> {
        let mut ids = BTreeSet::new();
        for region in regions {
            if !slug(&region.id)
                || region.label.trim().is_empty()
                || region.label.len() > 160
                || !ids.insert(&region.id)
                || !region.page.ends_with(".html")
                || !self.files.contains_key(&region.page)
            {
                return Err(invalid(format!(
                    "invalid region {}: give it an id of its own, a label and a page of this \
                     mockup",
                    region.id
                )));
            }
        }
        Ok(())
    }

    /// Images a browser cannot draw, and pages that cannot run, are refused with the fix.
    fn check(&self) -> Result<Vec<String>, DesignError> {
        for (path, bytes) in &self.files {
            let format = match Self::media(path) {
                "image/svg+xml" => {
                    validate_svg(path, bytes)?;
                    continue;
                }
                "image/png" => image::ImageFormat::Png,
                "image/jpeg" => image::ImageFormat::Jpeg,
                "image/webp" => image::ImageFormat::WebP,
                _ => continue,
            };
            // Compressed size alone cannot bound the memory required for pixels.
            let mut limits = image::Limits::default();
            limits.max_alloc = Some(128 * 1024 * 1024);
            let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
            reader.limits(limits);
            reader
                .decode()
                .map_err(|_| invalid(format!("invalid or oversized raster image {path}")))?;
        }
        let mut warnings = Vec::new();
        // The preview never loads `source/`: those files are for the builders to read.
        for path in self.files.keys().filter(|p| !p.starts_with("source/")) {
            match Self::media(path) {
                "text/html" => self.check_page(path, &mut warnings)?,
                "text/css" => self.check_css(path, self.text(path)?, &mut warnings),
                _ => {}
            }
        }
        warnings.truncate(20);
        Ok(warnings)
    }

    pub(super) fn text(&self, path: &str) -> Result<&str, DesignError> {
        let bytes = self
            .files
            .get(path)
            .ok_or_else(|| invalid(format!("{path}: file absent from the mockup")))?;
        std::str::from_utf8(bytes).map_err(|_| invalid(format!("{path}: invalid UTF-8")))
    }

    pub(super) fn media(path: &str) -> &'static str {
        let extension = path.rsplit_once('.').map(|(_, extension)| extension);
        match extension.map(str::to_ascii_lowercase).as_deref() {
            Some("html" | "htm") => "text/html",
            Some("css") => "text/css",
            Some("js" | "mjs") => "text/javascript",
            Some("json" | "webmanifest") => "application/json",
            Some("svg") => "image/svg+xml",
            Some("png") => "image/png",
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("webp") => "image/webp",
            Some("gif") => "image/gif",
            Some("avif") => "image/avif",
            Some("ico") => "image/x-icon",
            Some("woff2") => "font/woff2",
            Some("woff") => "font/woff",
            Some("ttf") => "font/ttf",
            Some("otf") => "font/otf",
            Some("mp4") => "video/mp4",
            Some("webm") => "video/webm",
            Some("mp3") => "audio/mpeg",
            // Source attachments are opaque text, never executable entry points.
            _ => "text/plain",
        }
    }

    pub(super) fn manifest(&self) -> Vec<MockupFile> {
        self.files
            .iter()
            .map(|(path, bytes)| {
                let media = match Self::media(path) {
                    "text/plain" if std::str::from_utf8(bytes).is_err() => {
                        "application/octet-stream"
                    }
                    media => media,
                };
                MockupFile {
                    path: path.clone(),
                    media_type: media.into(),
                    bytes: bytes.len() as u32,
                    sha256: digest(bytes),
                }
            })
            .collect()
    }

    pub(super) fn stage(
        self,
        root: &Path,
        revision: &MockupRevision,
    ) -> Result<StagedBundle, DesignError> {
        let folder = bundle_folder(root, revision, true)?;
        let parent = folder.parent().expect("revision folder has parent");
        let staging = tempfile::tempdir_in(parent).map_err(io_failure)?;
        for (name, bytes) in &self.files {
            let path = staging.path().join(name);
            fs::create_dir_all(path.parent().expect("file has parent")).map_err(io_failure)?;
            let mut file = fs::File::create(&path).map_err(io_failure)?;
            std::io::Write::write_all(&mut file, bytes).map_err(io_failure)?;
            file.sync_all().map_err(io_failure)?;
        }
        Ok(StagedBundle {
            bundle: self,
            folder,
            staging,
        })
    }

    pub(super) fn read_one(
        root: &Path,
        revision: &MockupRevision,
        path: &str,
    ) -> Result<Vec<u8>, DesignError> {
        let file = revision
            .files
            .iter()
            .find(|file| file.path == path)
            .ok_or(StorageError::NotFound("mockup file"))?;
        let folder = bundle_folder(root, revision, false)?;
        let bytes = exact_bytes(&folder, path, file.bytes as usize)?;
        if digest(&bytes) != file.sha256 {
            return Err(StorageError::Unavailable(format!("mockup file changed: {path}")).into());
        }
        Ok(bytes)
    }

    pub(super) fn read(root: &Path, revision: &MockupRevision) -> Result<Self, DesignError> {
        let mut files = BTreeMap::new();
        for file in &revision.files {
            files.insert(
                file.path.clone(),
                Self::read_one(root, revision, &file.path)?,
            );
        }
        Ok(Self { files })
    }
}

// Standalone SVG is decoded as an image by the browser, so it must be XML
// with one SVG root. Inline SVG instead follows the HTML parser's rules.
fn validate_svg(path: &str, bytes: &[u8]) -> Result<(), DesignError> {
    use quick_xml::{
        NsReader,
        events::Event,
        name::{Namespace, ResolveResult},
    };

    let invalid = || {
        DesignError::InvalidCommand(format!(
            "{path}: expected a complete SVG document with xmlns=\"http://www.w3.org/2000/svg\""
        ))
    };
    let mut reader = NsReader::from_reader(bytes);
    let mut depth = 0usize;
    let mut seen = false;
    loop {
        let (ns, event) = reader.read_resolved_event().map_err(|_| invalid())?;
        match &event {
            Event::Start(node) | Event::Empty(node) => {
                if depth == 0 {
                    if seen
                        || node.local_name().as_ref() != b"svg"
                        || ns != ResolveResult::Bound(Namespace(b"http://www.w3.org/2000/svg"))
                    {
                        return Err(invalid());
                    }
                    seen = true;
                }
                if node.attributes().any(|attr| attr.is_err()) {
                    return Err(invalid());
                }
                if matches!(event, Event::Start(_)) {
                    depth += 1;
                }
            }
            Event::End(_) => depth = depth.checked_sub(1).ok_or_else(invalid)?,
            Event::Text(text)
                if depth == 0 && !text.as_ref().iter().all(u8::is_ascii_whitespace) =>
            {
                return Err(invalid());
            }
            Event::Eof if seen && depth == 0 => return Ok(()),
            Event::Eof => return Err(invalid()),
            _ => {}
        }
    }
}

fn slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 100
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

fn safe_path(path: &str) -> bool {
    path.len() <= 240
        && path.split('/').all(|part| {
            let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
            !stem.is_empty()
                && !part.ends_with(['.', ' '])
                && !matches!(stem.as_str(), "CON" | "NUL" | "AUX" | "PRN")
                && !(stem.len() == 4
                    && (stem.starts_with("COM") || stem.starts_with("LPT"))
                    && stem.as_bytes()[3].is_ascii_digit())
                && part
                    .chars()
                    .all(|c| !c.is_control() && !"<>:\"|?*\\".contains(c))
        })
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn io_failure(error: std::io::Error) -> StorageError {
    StorageError::Unavailable(format!("mockup storage: {}", error.kind()))
}

fn check_local(path: &Path) -> Result<fs::Metadata, StorageError> {
    let metadata = fs::symlink_metadata(path).map_err(io_failure)?;
    #[cfg(windows)]
    let redirected = {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let redirected = metadata.is_symlink();
    if redirected {
        return Err(StorageError::Unavailable(
            "mockup path is redirected".into(),
        ));
    }
    Ok(metadata)
}

fn bundle_folder(
    root: &Path,
    revision: &MockupRevision,
    create: bool,
) -> Result<PathBuf, DesignError> {
    let mut path = root.to_path_buf();
    for part in [
        "projects",
        revision.project_id.as_str(),
        "visualizations",
        &revision.mockup_id,
    ] {
        if !slug(part) {
            return Err(StorageError::Unavailable("invalid stored mockup id".into()).into());
        }
        path.push(part);
        if create {
            match fs::create_dir(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(io_failure(error).into()),
            }
        }
        if !check_local(&path)?.is_dir() {
            return Err(StorageError::Unavailable("mockup folder is invalid".into()).into());
        }
    }
    Ok(path.join(format!("v{}", revision.revision)))
}

fn exact_bytes(folder: &Path, name: &str, length: usize) -> Result<Vec<u8>, StorageError> {
    if !safe_path(name) || length > MAX_BYTES || !check_local(folder)?.is_dir() {
        return Err(StorageError::Unavailable(
            "invalid stored mockup file".into(),
        ));
    }
    let mut path = folder.to_path_buf();
    for part in name.split('/') {
        path.push(part);
        check_local(&path)?;
    }
    let metadata = check_local(&path)?;
    if !metadata.is_file() || metadata.len() != length as u64 {
        return Err(StorageError::Unavailable(format!(
            "mockup file changed: {name}"
        )));
    }
    let mut data = Vec::with_capacity(length);
    fs::File::open(&path)
        .map_err(io_failure)?
        .take(length as u64 + 1)
        .read_to_end(&mut data)
        .map_err(io_failure)?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::{Bundle, MockupRevision};
    use std::collections::BTreeMap;

    #[test]
    fn late_staging_does_not_touch_a_published_revision() {
        let root = tempfile::tempdir().unwrap();
        let bundle = |body: &str| Bundle {
            files: BTreeMap::from([("index.html".into(), body.as_bytes().to_vec())]),
        };
        let retry = bundle("saved by the retry");
        let revision = MockupRevision {
            project_id: core_projects::ProjectId::from_recorded("project".into()),
            mockup_id: "login".into(),
            revision: 1,
            screen_id: "E1".into(),
            screen_revision: 1,
            design_thread_id: core_threads::ThreadId::from_recorded("designer".into()),
            created_at: String::new(),
            approved_at: None,
            entry_file: "index.html".into(),
            files: retry.manifest(),
            regions: vec![],
            summary: Default::default(),
            screen_name: None,
        };
        retry
            .stage(root.path(), &revision)
            .unwrap()
            .publish()
            .unwrap();

        // A canceled request can finish staging even after the retry has published.
        drop(bundle("old draft").stage(root.path(), &revision).unwrap());

        assert_eq!(
            Bundle::read_one(root.path(), &revision, "index.html").unwrap(),
            b"saved by the retry",
        );
    }
}
