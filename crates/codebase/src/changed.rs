//! One job: which of the files a note is about the project's branch changed after the note.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use core_db::Storage;
use core_projects::ProjectId;

use crate::Codebase;
use crate::git::{NAMED_AT_ONCE, Refusal};

/// How long the whole question may take: it goes with an answer somebody waits for.
const BOUND: Duration = Duration::from_secs(2);

/// What a commit's time stands behind, so that no file's name is read as one.
const TIME: u8 = 1;

impl Codebase {
    /// For each note, the time it was written and the files it is about, named as the project's
    /// files are: those of its files the checked-out branch changed after it. A change no commit
    /// holds is not counted, nor one made in the very second of the note. `None` when git did not
    /// say: no repository, no commit, or no answer within two seconds.
    pub async fn changed_since(
        &self,
        project: &ProjectId,
        notes: &[(&str, &[String])],
    ) -> Option<Vec<Vec<String>>> {
        // Git tells a commit's time in whole seconds.
        let second = |at: &str| {
            let nanos = Storage::instant(at).ok()?;
            i64::try_from(nanos.div_euclid(1_000_000_000)).ok()
        };
        let times: Vec<i64> = (notes.iter().map(|(at, _)| second(at))).collect::<Option<_>>()?;
        let asked = times.iter().zip(notes);
        let asked = asked.filter(|(_, (_, files))| !files.is_empty());
        let Some(first) = asked.map(|(time, _)| *time).min() else {
            return Some(vec![Vec::new(); notes.len()]);
        };
        let paths: BTreeSet<&str> = (notes.iter().flat_map(|(_, files)| files.iter()))
            .map(String::as_str)
            .filter(|path| Self::below_the_folder(path))
            .collect();
        let paths: Vec<&str> = paths.into_iter().collect();
        let last = self.last_changes(project, first + 1, &paths).await?;
        let after = |time: i64, files: &[String]| -> Vec<String> {
            let changed = |file: &&String| last.get(*file).is_some_and(|at| *at > time);
            files.iter().filter(changed).cloned().collect()
        };
        let each = times.iter().zip(notes);
        Some(each.map(|(time, (_, files))| after(*time, files)).collect())
    }

    /// When each of `paths` was last changed on the checked-out branch by what came to it at
    /// `since` or after, both in Unix seconds. A path nothing changed is not in the answer.
    async fn last_changes(
        &self,
        project: &ProjectId,
        since: i64,
        paths: &[&str],
    ) -> Option<HashMap<String, i64>> {
        let root = self.folder(project).await?;
        let git = self.git(&root).await;
        let since = format!("--since=@{since} +0000");
        let mut changed = HashMap::new();
        let read = async {
            for some in paths.chunks(NAMED_AT_ONCE) {
                // A merge counts once, by what it brought to this branch when it was made. The
                // repository's settings may ask for signatures, which a program it names checks.
                let mut args = vec![
                    "log",
                    "--no-show-signature",
                    "-z",
                    "--first-parent",
                    "-m",
                    "--no-renames",
                    "--name-only",
                    "--relative",
                    "--format=%x01%ct",
                    since.as_str(),
                    "HEAD",
                    "--",
                ];
                args.extend(some);
                let mut at = 0;
                git.each(&args, 0, |piece| {
                    let piece = piece.strip_prefix(b"\n").unwrap_or(piece);
                    match piece.strip_prefix(&[TIME]) {
                        Some(time) => at = String::from_utf8_lossy(time).parse().unwrap_or(at),
                        // The newest commit is told first.
                        None if !piece.is_empty() => {
                            let path = String::from_utf8_lossy(piece).into_owned();
                            changed.entry(path).or_insert(at);
                        }
                        None => {}
                    }
                    true
                })
                .await?;
            }
            Ok::<(), Refusal>(())
        };
        match tokio::time::timeout(BOUND, read).await {
            Ok(Ok(())) => Some(changed),
            Ok(Err(_)) | Err(_) => {
                tracing::debug!(project = project.as_str(), "code.changes_unread");
                None
            }
        }
    }

    /// Git refuses the whole question for one path outside its repository.
    fn below_the_folder(path: &str) -> bool {
        let named = !path.is_empty() && !path.contains(['\0', ':', '\\']);
        named && !path.starts_with('/') && !path.split('/').any(|part| part == "..")
    }
}
