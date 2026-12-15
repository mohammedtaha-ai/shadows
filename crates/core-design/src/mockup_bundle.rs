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

const MAX_BYTES: usize = 512 * 1024;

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
    pub(super) fn from_input(input: &SaveMockup) -> Result<Self, DesignError> {
        let mut names = BTreeSet::new();
        let mut files = BTreeMap::new();
        let mut total = 0;
        if input.files.is_empty() || input.files.len() > 16 {
            return Err(DesignError::InvalidCommand(
                "a mockup needs 1 to 16 files".into(),
            ));
        }
        for file in &input.files {
            if !safe_path(&file.path) || !names.insert(file.path.to_ascii_lowercase()) {
                return Err(DesignError::InvalidCommand(format!(
                    "invalid or duplicate path {}",
                    file.path
                )));
            }
            if file.content.len() > MAX_BYTES.div_ceil(3) * 4 {
                return Err(DesignError::InvalidCommand("mockup exceeds 512 KiB".into()));
            }
            let media = Self::media(&file.path)?;
            let bytes = match (media, file.encoding.as_str()) {
                (
                    "text/html" | "text/css" | "text/javascript" | "text/plain" | "image/svg+xml",
                    "utf8",
                ) => file.content.as_bytes().to_vec(),
                ("image/png" | "image/jpeg" | "image/webp", "base64") => {
                    STANDARD.decode(&file.content).map_err(|_| {
                        DesignError::InvalidCommand(format!("invalid base64 for {}", file.path))
                    })?
                }
                _ => {
                    return Err(DesignError::InvalidCommand(format!(
                        "invalid encoding for {}",
                        file.path
                    )));
                }
            };
            total += bytes.len();
            if total > MAX_BYTES {
                return Err(DesignError::InvalidCommand("mockup exceeds 512 KiB".into()));
            }
            files.insert(file.path.clone(), bytes);
        }
        if !files.contains_key("index.html") {
            // An exported visual can stand alone alongside the original source.
            let visuals: Vec<_> = files
                .keys()
                .filter(|p| Self::media(p).is_ok_and(|media| media.starts_with("image/")))
                .collect();
            let [image] = visuals.as_slice() else {
                return Err(DesignError::InvalidCommand(
                    "include index.html with browser-ready content or a single SVG, PNG, JPEG or \
                     WebP export alongside the source"
                        .into(),
                ));
            };
            let page = format!(
                "<style>body{{margin:0}}img{{display:block;max-width:100%;margin:auto}}\
                 </style><img src=\"{image}\" alt=\"Design\">"
            );
            if files.len() == 16
                || total + page.len() > MAX_BYTES
                || !names.insert("index.html".into())
            {
                return Err(DesignError::InvalidCommand(
                    "leave room for the generated index.html within 16 files and 512 KiB".into(),
                ));
            }
            files.insert("index.html".into(), page.into_bytes());
        }
        let bundle = Self { files };
        let mut regions = BTreeSet::new();
        for region in &input.regions {
            if !slug(&region.id)
                || region.label.trim().is_empty()
                || region.label.len() > 160
                || !regions.insert(&region.id)
                || !bundle.files.contains_key(&region.page)
                || !region.page.ends_with(".html")
            {
                return Err(DesignError::InvalidCommand(format!(
                    "invalid region {}",
                    region.id
                )));
            }
        }
        bundle.validate_previews(&input.regions)?;
        Ok(bundle)
    }

    pub(super) fn validate_previews(
        &self,
        regions: &[crate::MockupRegion],
    ) -> Result<(), DesignError> {
        for (path, bytes) in &self.files {
            let format = match Self::media(path)? {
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
            reader.decode().map_err(|_| {
                DesignError::InvalidCommand(format!("invalid or oversized raster image {path}"))
            })?;
        }
        for path in self.files.keys().filter(|path| path.ends_with(".html")) {
            let expected = regions
                .iter()
                .filter(|r| r.page == *path)
                .map(|r| r.id.clone())
                .collect();
            self.preview(path, Some(&expected))?;
        }
        Ok(())
    }

    pub(super) fn media(path: &str) -> Result<&'static str, DesignError> {
        match path.rsplit_once('.').map(|(_, extension)| extension) {
            Some("html") => Ok("text/html"),
            Some("css") => Ok("text/css"),
            Some("js" | "mjs") => Ok("text/javascript"),
            Some("svg") => Ok("image/svg+xml"),
            Some("png") => Ok("image/png"),
            Some("jpg" | "jpeg") => Ok("image/jpeg"),
            Some("webp") => Ok("image/webp"),
            // Source attachments are opaque text, never executable entry points.
            _ => Ok("text/plain"),
        }
    }

    pub(super) fn manifest(&self) -> Result<Vec<MockupFile>, DesignError> {
        self.files
            .iter()
            .map(|(path, bytes)| {
                Ok(MockupFile {
                    path: path.clone(),
                    media_type: Self::media(path)?.into(),
                    bytes: bytes.len() as u32,
                    sha256: digest(bytes),
                })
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
            Event::DocType(_) => return Err(invalid()),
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
                && !part.ends_with('.')
                && !part.starts_with('.')
                && !matches!(stem.as_str(), "CON" | "NUL" | "AUX" | "PRN")
                && !(stem.len() == 4
                    && (stem.starts_with("COM") || stem.starts_with("LPT"))
                    && stem.as_bytes()[3].is_ascii_digit())
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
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
            files: retry.manifest().unwrap(),
            regions: vec![],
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
