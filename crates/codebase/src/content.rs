//! One job: what a project's files hold, as digests a turn compares at its end.
//!
//! A turn's hold takes the digests when it begins; at its end a path whose
//! content is the same again is not a change (a regenerator that rewrote
//! identical bytes, an edit taken back). The digests of files whose size and
//! modified time did not move since the last snapshot are reused.
//!
//! A turn in a huge folder never waits for all of it to be read: a snapshot
//! stops at `Limits`, and the next one, which reuses it, reads on from there.
//! What a file held past them is not known, and `Compared::Unsure` says so:
//! nobody is told that such a file changed by their hand. Nothing is stored.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use sha2::{Digest as _, Sha256};

use super::Codebase;

/// A file's content digest.
type Digest = [u8; 32];

/// The largest file whose content is read: the index's cap.
const MAX_BYTES: u64 = 1_048_576;

/// How much one snapshot looks at before the turn goes on without the rest.
#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub(super) entries: usize,
    /// Read for digests; one the last snapshot took costs nothing.
    pub(super) bytes: u64,
    pub(super) time: Duration,
}

pub(super) const LIMITS: Limits = Limits {
    entries: 20_000,
    bytes: 64 * MAX_BYTES,
    time: Duration::from_secs(2),
};

struct Held {
    size: i64,
    modified: i64,
    /// `None`: too large, not readable, or past what the snapshot read.
    digest: Option<Digest>,
}

/// What a project's files held at one moment, by path key.
#[derive(Default)]
pub(super) struct Snapshot {
    files: HashMap<String, Held>,
    /// It looked at every file, so one it does not name was not there.
    whole: bool,
}

/// What became of one file since a snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Compared {
    Same,
    Changed,
    /// What it held then, or holds now, was not read.
    Unsure,
}

impl Snapshot {
    /// Every file a listing of `dir` shows (blocking), within `limits`.
    pub(super) fn take(dir: &Path, last: &Snapshot, limits: Limits) -> Snapshot {
        let begun = Instant::now();
        let mut left = limits.bytes;
        let mut out = Snapshot {
            files: HashMap::new(),
            whole: true,
        };
        let walker = Codebase::walker(dir, false)
            .filter_entry(|e| {
                let is_dir = e.file_type().is_some_and(|t| t.is_dir());
                let name = e.file_name().to_str();
                !(is_dir && name.is_some_and(|n| n == ".git" || Codebase::never_walked(n)))
            })
            .build();
        for (looked_at, entry) in walker.enumerate() {
            if looked_at >= limits.entries || begun.elapsed() >= limits.time {
                out.whole = false;
                break;
            }
            let Ok(entry) = entry else {
                out.whole = false;
                continue;
            };
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            let path = Codebase::relative(dir, entry.path());
            let Some(path) = path.filter(|path| !Codebase::secret_path(path)) else {
                continue;
            };
            let Ok(meta) = entry.metadata() else {
                out.whole = false;
                continue;
            };
            let key = Codebase::path_key(&path);
            let (size, modified) = Codebase::stamp(&meta);
            let known = match last.files.get(&key) {
                Some(held) if (held.size, held.modified) == (size, modified) => held.digest,
                _ => None,
            };
            let digest = known.or_else(|| digest(entry.path(), &mut left));
            let held = Held {
                size,
                modified,
                digest,
            };
            out.files.insert(key, held);
        }
        out
    }

    /// What became of the file `key` names, which stands at `path` (blocking).
    /// One that is gone changed; `left` is how many bytes may still be read.
    pub(super) fn compare(&self, key: &str, path: &Path, left: &mut u64) -> Compared {
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            return Compared::Changed;
        };
        let Some(held) = self.files.get(key) else {
            return if self.whole {
                Compared::Changed
            } else {
                Compared::Unsure
            };
        };
        let (size, modified) = Codebase::stamp(&meta);
        if size != held.size {
            return Compared::Changed;
        }
        match held.digest.map(|was| (was, digest(path, left))) {
            Some((was, Some(now))) if was == now => Compared::Same,
            Some((_, Some(_))) => Compared::Changed,
            _ if modified == held.modified => Compared::Same,
            _ => Compared::Unsure,
        }
    }

    /// Whether it saw the file `key` names.
    pub(super) fn holds(&self, key: &str) -> bool {
        self.files.contains_key(key)
    }
}

/// The digest of one file's content (blocking), its size taken from `left`;
/// `None` past `MAX_BYTES`, past `left`, or when it cannot be read.
fn digest(path: &Path, left: &mut u64) -> Option<Digest> {
    let size = std::fs::metadata(path).ok()?.len();
    if size > MAX_BYTES {
        return None;
    }
    *left = left.checked_sub(size)?;
    let bytes = std::fs::read(path).ok()?;
    Some(Sha256::digest(&bytes).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compare(snapshot: &Snapshot, dir: &Path, name: &str) -> Compared {
        let mut left = u64::MAX;
        snapshot.compare(name, &dir.join(name), &mut left)
    }

    #[test]
    fn what_a_snapshot_did_not_read_is_never_said_to_have_changed() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
        for name in ["a", "b", "c"] {
            write(name, "1234");
        }
        let few = Limits { bytes: 8, ..LIMITS };
        let first = Snapshot::take(dir.path(), &Snapshot::default(), few);
        let read = |of: &Snapshot| of.files.values().filter(|f| f.digest.is_some()).count();
        assert_eq!(read(&first), 2);
        // The next turn's snapshot reads on where the first one stopped.
        let second = Snapshot::take(dir.path(), &first, few);
        assert_eq!(read(&second), 3);

        let unread = first.files.iter().find(|(_, file)| file.digest.is_none());
        let unread = unread.unwrap().0.clone();
        std::thread::sleep(Duration::from_millis(20));
        write(&unread, "4321");
        assert_eq!(compare(&first, dir.path(), &unread), Compared::Unsure);
        assert_eq!(compare(&second, dir.path(), &unread), Compared::Changed);
        write(&unread, "1234");
        assert_eq!(compare(&second, dir.path(), &unread), Compared::Same);

        let cut = Snapshot::take(dir.path(), &second, Limits { entries: 2, ..few });
        write("new", "new");
        assert_eq!(compare(&cut, dir.path(), "new"), Compared::Unsure);
        assert_eq!(compare(&second, dir.path(), "new"), Compared::Changed);
    }
}
