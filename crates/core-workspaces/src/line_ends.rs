//! One job: how the lines of a file end, noted before Git writes it and put back after.
//!
//! Git writes a whole file with the line ends its settings name, whatever the file had. The note
//! holds numbers only, never a word of the file.
use std::path::Path;

use codebase::{Codebase, LineEndings};
use serde::{Deserialize, Serialize};

use crate::checkout::Passage;
use crate::error::WorkspacesError;
use crate::folder;
use crate::git::{Change, Entry, EolRule};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LineEnds {
    Lf,
    Crlf,
    /// How many lines in a row end in LF, then how many in CRLF, and so on in turn.
    Mixed(Vec<u32>),
}

/// The line ends of one file whose content was the blob `of`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct KeptEnds {
    pub(crate) path: String,
    pub(crate) of: String,
    pub(crate) ends: LineEnds,
}

/// A file Git wrote: where it is, and what it holds now and held before.
struct Written<'a> {
    path: &'a str,
    /// Its name before, which differs in case at most.
    was_at: &'a str,
    now: &'a Entry,
    was: Option<&'a Entry>,
}

/// `text` with every CRLF as LF, as Git keeps it.
fn plain(text: &[u8]) -> Vec<u8> {
    let mut plain = Vec::with_capacity(text.len());
    for (at, byte) in text.iter().enumerate() {
        if !(*byte == b'\r' && text.get(at + 1) == Some(&b'\n')) {
            plain.push(*byte);
        }
    }
    plain
}

impl LineEnds {
    fn mixed(text: &[u8]) -> Self {
        let mut runs = vec![0];
        let mut is_crlf = false;
        for (at, _) in text.iter().enumerate().filter(|(_, byte)| **byte == b'\n') {
            let this = at > 0 && text[at - 1] == b'\r';
            if this != is_crlf {
                runs.push(0);
                is_crlf = this;
            }
            if let Some(run) = runs.last_mut() {
                *run += 1;
            }
        }
        Self::Mixed(runs)
    }

    /// `plain` with its lines ended so; none when it has another number of lines.
    fn onto(&self, plain: &[u8]) -> Option<Vec<u8>> {
        let lines = plain.iter().filter(|byte| **byte == b'\n').count();
        let all;
        let runs = match self {
            Self::Lf => return Some(plain.to_vec()),
            Self::Crlf => {
                all = [0, u32::try_from(lines).ok()?];
                &all[..]
            }
            Self::Mixed(runs) => runs,
        };
        if runs.iter().map(|run| *run as usize).sum::<usize>() != lines {
            return None;
        }
        let mut ends = (runs.iter().enumerate())
            .flat_map(|(at, run)| std::iter::repeat_n(at % 2 == 1, *run as usize));
        let mut text = Vec::with_capacity(plain.len() + lines);
        for byte in plain {
            if *byte == b'\n' && ends.next() == Some(true) {
                text.push(b'\r');
            }
            text.push(*byte);
        }
        Some(text)
    }
}

impl Passage<'_> {
    /// How the files that `changes` writes over or removes end their lines, where Git would not
    /// end them so itself. A rule of the repository about a file is not the person's habit: that
    /// file is left to Git.
    pub(crate) async fn line_ends(
        &self,
        changes: &[Change],
    ) -> Result<Vec<KeptEnds>, WorkspacesError> {
        let old: Vec<(&str, &Entry)> = (changes.iter().filter(|change| change.on_disk()))
            .filter_map(|change| Some((change.path.as_str(), change.old.as_ref()?)))
            .collect();
        if old.is_empty() {
            return Ok(Vec::new());
        }
        let paths: Vec<&str> = old.iter().map(|(path, _)| *path).collect();
        let (found, setting) = tokio::join!(self.git.eols(&paths), self.git.eol_setting());
        let (found, setting) = (found?, setting?);
        let mut kept = Vec::new();
        for (path, entry) in old {
            let Some(eol) = found.get(path).filter(|eol| eol.index == "lf") else {
                continue;
            };
            let written = match &eol.rule {
                EolRule::Named => continue,
                rule => setting.written(*rule == EolRule::Text),
            };
            let ends = match (eol.folder.as_str(), written) {
                ("lf", Some("crlf")) => LineEnds::Lf,
                ("crlf", Some("lf")) => LineEnds::Crlf,
                ("mixed", Some(_)) => match std::fs::read(self.top.join(path)) {
                    Ok(text) => LineEnds::mixed(&text),
                    Err(_) => continue,
                },
                _ => continue,
            };
            kept.push(KeptEnds {
                path: path.to_string(),
                of: entry.blob.clone(),
                ends,
            });
        }
        // To Git a file with another name is a new one. One that only moved keeps its bytes.
        let is_gone = |path: &str| {
            let of = |change: &&Change| change.path == path;
            (changes.iter().find(of)).is_some_and(|change| change.new.is_none())
        };
        let made = changes.iter().filter(|change| change.old.is_none());
        let moved = made.filter_map(|change| {
            let blob = &change.new.as_ref()?.blob;
            let from = kept.iter().find(|k| k.of == *blob && is_gone(&k.path))?;
            Some(KeptEnds {
                path: change.path.clone(),
                ..from.clone()
            })
        });
        let moved: Vec<KeptEnds> = moved.collect();
        kept.extend(moved);
        Ok(kept)
    }

    /// Of `applied`, noted when a result came in, what holds for the way back: a file that is
    /// gone, or that stands as the result left it, gets the very bytes it had.
    pub(crate) async fn ends_before(
        &self,
        changes: &[Change],
        applied: Vec<KeptEnds>,
    ) -> Result<Vec<KeptEnds>, WorkspacesError> {
        let mut back = Vec::new();
        for kept in applied {
            let change = changes.iter().find(|change| {
                change.path == kept.path && change.new.as_ref().is_some_and(|n| n.blob == kept.of)
            });
            let Some(change) = change else { continue };
            if let Some(old) = &change.old {
                let texts = [kept.of.clone(), old.blob.clone()];
                let texts = self.git.contents(&texts).await?;
                let [Some(first), Some(result)] = &texts[..] else {
                    continue;
                };
                let left =
                    (kept.ends.onto(first)).map(|first| LineEndings::restore_bytes(&first, result));
                if left.is_none() || std::fs::read(self.top.join(&kept.path)).ok() != left {
                    continue;
                }
            }
            back.push(kept);
        }
        Ok(back)
    }

    /// Git wrote the new files: they end their lines as `kept` says.
    pub(crate) async fn end_as_before(&self, changes: &[Change], kept: &[KeptEnds]) {
        let written = Self::touched(changes).into_iter().filter_map(|touched| {
            let path = touched.new?;
            let now = changes.iter().find(|change| change.path == path)?;
            Some(Written {
                path,
                was_at: touched.path,
                now: now.new.as_ref()?,
                was: touched.old,
            })
        });
        self.end_again(written.collect(), kept).await;
    }

    /// The same for files that are back as they were.
    pub(crate) async fn end_as_they_were(&self, changes: &[Change], kept: &[KeptEnds]) {
        let written = changes.iter().filter_map(|change| {
            Some(Written {
                path: &change.path,
                was_at: &change.path,
                now: change.old.as_ref()?,
                was: None,
            })
        });
        self.end_again(written.collect(), kept).await;
    }

    /// A file that cannot be written now keeps what Git gave it: its words are right.
    async fn end_again(&self, written: Vec<Written<'_>>, kept: &[KeptEnds]) {
        if kept.is_empty() {
            return;
        }
        if let Err(error) = self.ended_again(written, kept).await {
            tracing::warn!(%error, "workspaces.line_ends_left");
        }
    }

    async fn ended_again(
        &self,
        written: Vec<Written<'_>>,
        kept: &[KeptEnds],
    ) -> Result<(), WorkspacesError> {
        // The very bytes when it holds again what was noted, else line by line.
        let noted = |file: &Written, of: &str| {
            let of = |kept: &&KeptEnds| kept.path == file.was_at && kept.of == of;
            kept.iter().find(of)
        };
        let mut wanted = Vec::new();
        for file in written
            .into_iter()
            .filter(|f| f.now.mode.starts_with("100"))
        {
            if let Some(kept) = noted(&file, &file.now.blob) {
                wanted.push((file, kept));
            } else if let Some(was) = file.was
                && let Some(kept) = noted(&file, &was.blob)
            {
                wanted.push((file, kept));
            }
        }
        if wanted.is_empty() {
            return Ok(());
        }
        let paths: Vec<&str> = wanted.iter().map(|(file, _)| file.path).collect();
        // The move can have brought a rule, and somebody can have staged something since.
        let (eols, staged) = tokio::join!(self.git.eols(&paths), self.git.staged(&paths));
        let (eols, staged) = (eols?, staged?);
        wanted.retain(|(file, _)| {
            let ruled = (eols.get(file.path)).is_none_or(|eol| eol.rule == EolRule::Named);
            !ruled && staged.get(file.path) == Some(file.now)
        });
        let blobs = wanted.iter();
        let blobs = blobs.flat_map(|(file, kept)| [file.now.blob.clone(), kept.of.clone()]);
        let blobs = self.git.contents(&blobs.collect::<Vec<_>>()).await?;
        let mut done: Vec<(&str, Option<&Entry>)> = Vec::new();
        for ((file, kept), texts) in wanted.iter().zip(blobs.chunks(2)) {
            let [Some(now), Some(noted)] = texts else {
                continue;
            };
            let Some(noted) = kept.ends.onto(noted).filter(|_| !now.contains(&b'\r')) else {
                continue;
            };
            let bytes = match kept.of == file.now.blob {
                true => noted,
                false => LineEndings::restore_bytes(&noted, now),
            };
            let (at, now) = (self.top.join(file.path), now.clone());
            let ended = folder::blocking(move || write_ends(&at, &now, &bytes)).await;
            match ended.map_err(WorkspacesError::Git)? {
                Ok(true) => done.push((file.path, Some(file.now))),
                Ok(false) => {}
                Err(error) => {
                    tracing::warn!(file = file.path, %error, "workspaces.line_ends_left");
                }
            }
        }
        // Git takes a file for edited when its size is not the one it remembers.
        self.git.set_index(&done).await?;
        if !done.is_empty() {
            self.git.look_again().await?;
        }
        Ok(())
    }
}

/// Writes `bytes` at `at` when the file there is `now` but for its line ends: anything else was
/// written by somebody since, or by a filter of the person's. False when nothing was to be
/// written.
fn write_ends(at: &Path, now: &[u8], bytes: &[u8]) -> std::io::Result<bool> {
    if !std::fs::symlink_metadata(at).is_ok_and(|found| found.is_file()) {
        return Ok(false);
    }
    let stands = std::fs::read(at)?;
    if stands == bytes || plain(&stands) != now {
        return Ok(false);
    }
    Codebase::replace_file(at, &stands, bytes)
}

#[cfg(test)]
mod tests {
    use super::{LineEnds, plain};

    #[test]
    fn a_note_of_the_ends_gives_back_the_very_bytes() {
        for text in ["a\r\nb\nc\r\n\r\nd", "a\nb\r\n", "\r\n\n", "none", ""] {
            let text = text.as_bytes();
            let noted = LineEnds::mixed(text);
            assert_eq!(noted.onto(&plain(text)).as_deref(), Some(text));
        }
        let two = LineEnds::Mixed(vec![1, 1]);
        assert_eq!(two.onto(b"a\nb\nc\n"), None, "another file's note");
    }
}
