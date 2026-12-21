//! One job: what a project's files hold, as digests a turn compares at its end.
//!
//! A turn's hold takes the digests when it begins; at its end a path the watcher
//! saw change whose content is the same again is not a change (a regenerator
//! that rewrote identical bytes). The digests of files whose size and modified
//! time did not move since the last snapshot are reused, so a project is read in
//! full once and then only where it changed. Nothing is stored.

use std::collections::HashMap;
use std::path::Path;

use sha2::{Digest as _, Sha256};

use super::Codebase;

/// A file's content digest.
pub(super) type Digest = [u8; 32];

/// The largest file a snapshot reads: the index's cap.
const MAX_BYTES: u64 = 1_048_576;

/// A project's last snapshot: each file's size, modified time and digest.
pub(super) type Snapshot = HashMap<String, (i64, i64, Digest)>;

impl Codebase {
    /// The digest of every file a walk of `dir` keeps (blocking), at most
    /// `MAX_BYTES` each, reusing `last`'s digest where size and modified time
    /// match. A file that cannot be read is left out.
    pub(super) fn snapshot(dir: &Path, last: &Snapshot) -> Snapshot {
        let walker = Codebase::walker(dir, true)
            .filter_entry(|e| {
                let is_dir = e.file_type().is_some_and(|t| t.is_dir());
                !(is_dir && e.file_name().to_str().is_some_and(Codebase::never_walked))
            })
            .build();
        let mut out = Snapshot::new();
        for entry in walker.flatten() {
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            let Some(path) = Codebase::relative(dir, entry.path()) else {
                continue;
            };
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.len() > MAX_BYTES {
                continue;
            }
            let (size, modified) = Codebase::stamp(&meta);
            let digest = match last.get(&path) {
                Some(&(s, m, d)) if (s, m) == (size, modified) => d,
                _ => match Codebase::digest(&dir.join(&path)) {
                    Some(d) => d,
                    None => continue,
                },
            };
            out.insert(path, (size, modified, digest));
        }
        out
    }

    /// The content digest of one file (blocking), `None` past `MAX_BYTES` or unreadable.
    pub(super) fn digest(path: &Path) -> Option<Digest> {
        let meta = std::fs::metadata(path).ok()?;
        if meta.len() > MAX_BYTES {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        Some(Sha256::digest(&bytes).into())
    }
}
