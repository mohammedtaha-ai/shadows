//! One job: the files of a checkout on their way from one commit to the next, or back.
//!
//! Before Git writes them, what it would run over is looked for. When it stopped half way, what
//! it wrote is put back, and only that.
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use crate::error::WorkspacesError;
use crate::folder;
use crate::git::{Change, Entry, Git};
use crate::line_ends::KeptEnds;
use crate::model::Held;

/// Whether two names that differ only in case are one file here.
const ONE_CASE: bool = cfg!(any(windows, target_os = "macos"));

/// One file a move changes on the disk.
pub(crate) struct Touched<'a> {
    pub(crate) path: &'a str,
    pub(crate) old: Option<&'a Entry>,
    /// The name it has afterwards: another only when a rename changes nothing but the case.
    pub(crate) new: Option<&'a str>,
}

/// The files of `changes` on the disk. Where case does not tell names apart, a file renamed
/// only in case is one file.
fn touched(changes: &[Change]) -> Vec<Touched<'_>> {
    let folded = |change: &Change| match ONE_CASE {
        true => change.path.to_lowercase(),
        false => change.path.clone(),
    };
    let files = || changes.iter().filter(|change| change.on_disk());
    let added: HashMap<String, &str> = files()
        .filter(|change| change.old.is_none())
        .map(|change| (folded(change), change.path.as_str()))
        .collect();
    let gone: BTreeSet<String> = files()
        .filter(|change| change.new.is_none())
        .map(&folded)
        .collect();
    files()
        .filter(|change| change.old.is_some() || !gone.contains(&folded(change)))
        .map(|change| Touched {
            path: &change.path,
            old: change.old.as_ref(),
            new: match &change.new {
                Some(_) => Some(&change.path),
                None => added.get(&folded(change)).copied(),
            },
        })
        .collect()
}

/// The checkout at `top`, which stands at `from` and is to stand at `to`.
pub(crate) struct Passage<'a> {
    pub(crate) git: &'a Git,
    pub(crate) top: &'a Path,
    pub(crate) from: &'a str,
    pub(crate) to: &'a str,
}

impl Passage<'_> {
    pub(crate) fn touched(changes: &[Change]) -> Vec<Touched<'_>> {
        touched(changes)
    }

    pub(crate) async fn changes(&self) -> Result<Vec<Change>, WorkspacesError> {
        Ok(self.git.between(self.from, self.to).await?)
    }

    /// The folders that are not there yet, for the files of `changes`: only these go again.
    pub(crate) fn new_folders(&self, changes: &[Change]) -> Vec<String> {
        let new = changes.iter().filter(|change| change.new.is_some());
        folder::missing_folders(self.top, new.map(|change| change.path.as_str()))
    }

    /// What would stop the move, or be lost by it: the person's work first, then programs that
    /// hold a file.
    pub(crate) async fn in_the_way(
        &self,
        changes: &[Change],
    ) -> Result<Option<Held>, WorkspacesError> {
        let files = self.edits(changes).await?;
        if !files.is_empty() {
            return Ok(Some(Held::YourEdits { files }));
        }
        let old = touched(changes).into_iter().filter(|t| t.old.is_some());
        let old: Vec<String> = old.map(|touched| touched.path.to_string()).collect();
        let top = self.top.to_path_buf();
        let files = folder::blocking(move || folder::in_use(&top, old)).await;
        let files = files.map_err(WorkspacesError::Git)?;
        Ok((!files.is_empty()).then_some(Held::FilesInUse { files }))
    }

    /// The person's uncommitted work where the move writes: an edit, a removal, something
    /// staged, a file Git does not know or ignores. Git's own look misses two of them: it
    /// brings a file they removed back without a word, and a mark in the index can hide an edit.
    async fn edits(&self, changes: &[Change]) -> Result<Vec<String>, WorkspacesError> {
        let top = self.top;
        let touched = touched(changes);
        let old = touched.iter().filter(|t| t.old.is_some()).map(|t| t.path);
        let old: Vec<&str> = old.collect();
        let paths: Vec<&str> = changes.iter().map(|change| change.path.as_str()).collect();
        let (differing, staged, edited) = tokio::join!(
            self.git.differing(self.from, &old),
            self.git.staged(&paths),
            self.git.taken_for_edited(&paths)
        );
        let (mut found, staged) = (BTreeSet::from_iter(differing?), staged?);
        found.extend(edited?);
        for change in changes {
            if staged.get(&change.path) != change.old.as_ref() {
                found.insert(change.path.clone());
            }
        }
        let going = |path: &str| (touched.iter()).any(|t| t.path == path && t.new.is_none());
        for new in touched.iter().filter(|t| t.old.is_none()) {
            match std::fs::symlink_metadata(top.join(new.path)) {
                // A folder gives way when Git knows all that is in it and takes it away.
                Ok(there) if there.is_dir() => found.extend(self.git.others(new.path).await?),
                Ok(_) => {
                    found.insert(new.path.to_string());
                }
                Err(_) => {
                    // A file, or a link that leads elsewhere, where a folder is needed.
                    let above = new.path.match_indices('/').map(|(at, _)| &new.path[..at]);
                    let blocks = |at: &&str| {
                        let there = std::fs::symlink_metadata(top.join(at));
                        there.is_ok_and(|there| !there.is_dir()) && !going(at)
                    };
                    found.extend(above.into_iter().find(blocks).map(str::to_string));
                }
            }
        }
        Ok(found.into_iter().collect())
    }

    /// The branch did not move, yet some of its files may be the move's. Those, and only those,
    /// become again what the branch has. Answers the ones a program still holds.
    pub(crate) async fn put_back(
        &self,
        new_folders: &[String],
        line_ends: &[KeptEnds],
    ) -> Result<Vec<String>, WorkspacesError> {
        let top = self.top;
        let mut changes = self.changes().await?;
        // What the person has checked out since then holds is theirs, not this move's.
        let paths: Vec<&str> = changes.iter().map(|change| change.path.as_str()).collect();
        let now = self.git.entries("HEAD", &paths).await?;
        changes.retain(|change| now.get(&change.path) == change.old.as_ref());

        for half in self.half_changed(&changes).await? {
            if half.old.is_none()
                && !blocked(top, half.path)
                && let Err(error) = std::fs::remove_file(top.join(half.path))
            {
                tracing::warn!(file = half.path, %error, "workspaces.put_back_failed");
            }
        }
        for made in new_folders.iter().rev() {
            // Only an empty one goes.
            let _ = std::fs::remove_dir(top.join(made));
        }
        let old = self.half_changed(&changes).await?;
        // Git would remove a whole folder that stands where it writes a file.
        let old = (old.iter()).filter(|half| half.old.is_some() && !blocked(top, half.path));
        let old: Vec<&str> = old.map(|half| half.path).collect();
        if let Err(error) = self.git.write_files(self.from, &old).await {
            tracing::warn!(%error, "workspaces.put_back_failed");
        }
        let paths: Vec<&str> = changes.iter().map(|change| change.path.as_str()).collect();
        let staged = self.git.staged(&paths).await?;
        // A file written again can have other line ends, so another size than its entry
        // remembers, and Git would call it changed for that alone: its entry is set anew too.
        let is_back = |change: &&Change| match staged.get(&change.path) {
            entry if entry == change.new.as_ref() => true,
            entry => entry == change.old.as_ref() && old.contains(&change.path.as_str()),
        };
        let mut back: Vec<(&str, Option<&Entry>)> = changes
            .iter()
            .filter(is_back)
            .map(|change| (change.path.as_str(), change.old.as_ref()))
            .collect();
        // A name can go from file to folder: what leaves makes room for what comes.
        back.sort_by_key(|(_, entry)| entry.is_some());
        self.git.set_index(&back).await?;
        self.end_as_they_were(&changes, line_ends).await;
        let left = self.half_changed(&changes).await?;
        Ok(left.iter().map(|half| half.path.to_string()).collect())
    }

    /// The files a stopped move left as its own: its new content, the beginning of it, or
    /// nothing where the old file was. Any other content is the person's.
    async fn half_changed<'c>(
        &self,
        changes: &'c [Change],
    ) -> Result<Vec<Touched<'c>>, WorkspacesError> {
        let top = self.top;
        let touched = touched(changes);
        let old: Vec<&str> = (touched.iter().filter(|t| t.old.is_some()))
            .map(|t| t.path)
            .collect();
        let new: Vec<&str> = touched.iter().filter_map(|t| t.new).collect();
        let not_old = self.git.differing(self.from, &old).await?;
        let not_new = self.git.differing(self.to, &new).await?;
        let mut half = Vec::new();
        for one in touched {
            let at = top.join(one.path);
            let there = std::fs::symlink_metadata(&at).is_ok_and(|found| !found.is_dir());
            let as_it_was = match one.old {
                Some(_) => there && !not_old.contains(one.path),
                None => !there,
            };
            let is_half = match one.new {
                _ if as_it_was => false,
                _ if !there => true,
                Some(new) if !not_new.contains(new) => true,
                Some(new) => {
                    let whole = self.git.as_written(self.to, new).await?;
                    let found = std::fs::read(&at).ok();
                    found.is_some_and(|found| whole.starts_with(&found))
                }
                None => false,
            };
            if is_half {
                half.push(one);
            }
        }
        Ok(half)
    }
}

/// Whether something other than the file itself stands where `path` is written: a folder of its
/// name, or a file or link where a folder above it was.
fn blocked(top: &Path, path: &str) -> bool {
    let is = |at: &str, folder: bool| {
        let found = std::fs::symlink_metadata(top.join(at));
        found.is_ok_and(|found| found.is_dir() == folder)
    };
    is(path, true)
        || path
            .match_indices('/')
            .any(|(at, _)| is(&path[..at], false))
}
