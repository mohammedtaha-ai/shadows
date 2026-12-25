//! One job: every file that differs from a commit, each with the lines that differ.
use std::path::{Path, PathBuf};

use core_plans::ChangedFile;

use crate::git::Git;

/// A file longer than this that Git does not follow yet is known by its name alone.
const MAX_NEW: u64 = 200_000;

/// A file that differs, from the repository's top.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ChangedLines {
    pub(crate) path: String,
    gone: bool,
    /// The lines added and taken away; none for a file that has no lines to read.
    lines: Option<String>,
}

impl ChangedLines {
    pub(crate) fn weighed(&self) -> ChangedFile<'_> {
        ChangedFile {
            path: &self.path,
            gone: self.gone,
            lines: self.lines.as_deref(),
        }
    }

    /// Reads what `git … --raw -z -p` answers: a record for each file, then a patch for each in
    /// the same order.
    fn parse(out: &[u8]) -> Result<Vec<Self>, String> {
        let mut files = Vec::new();
        // A file that became a link, or the reverse, has two patches: it goes and it comes.
        let mut patches = Vec::new();
        let mut rest = out;
        while let Some(record) = rest.strip_prefix(b":") {
            let mut fields = record.splitn(3, |byte| *byte == 0);
            let (Some(head), Some(path), Some(after)) =
                (fields.next(), fields.next(), fields.next())
            else {
                return Err("git named a changed file without its path".into());
            };
            let kind = head.rsplit(|byte| *byte == b' ').next();
            let kind = kind.and_then(|kind| kind.first()).copied();
            patches.extend(std::iter::repeat_n(
                files.len(),
                if kind == Some(b'T') { 2 } else { 1 },
            ));
            files.push(Self {
                path: String::from_utf8_lossy(path).into_owned(),
                gone: kind == Some(b'D'),
                lines: None,
            });
            rest = after;
        }
        let patch = String::from_utf8_lossy(rest);
        let (mut patches, mut file, mut in_lines) = (patches.into_iter(), None, false);
        for line in patch.trim_start_matches('\0').lines() {
            if line.starts_with("diff --git ") {
                file = Some(patches.next().ok_or("git answered a patch of no file")?);
                in_lines = false;
            } else if line.starts_with("@@ ") {
                in_lines = true;
            } else if let (true, Some(at)) = (in_lines, file)
                && let Some(text) = line.strip_prefix(['+', '-'])
            {
                let lines = files[at].lines.get_or_insert_default();
                lines.push_str(text);
                lines.push('\n');
            }
        }
        match patches.next() {
            None => Ok(files),
            Some(_) => Err("git named a changed file without its patch".into()),
        }
    }

    /// What `commit` changed since `base`, or since the commit before it.
    pub(crate) async fn committed(
        git: &Git,
        base: Option<&str>,
        commit: &str,
    ) -> Result<Vec<Self>, String> {
        match base {
            Some(base) => Self::read(git, &["diff"], &[base, commit]).await,
            None => Self::read(git, &["show", "--format="], &[commit]).await,
        }
    }

    /// What the folder of `git`, `prefix` below the repository's top, holds that `base` does
    /// not: committed since, changed, and new files Git does not follow yet.
    pub(crate) async fn standing(
        git: &Git,
        folder: &Path,
        prefix: &str,
        base: Option<&str>,
    ) -> Result<Vec<Self>, String> {
        let changed = async {
            match base {
                Some(base) => Self::read(git, &["diff"], &[base]).await,
                None => Ok(Vec::new()),
            }
        };
        let status = ["status", "--porcelain=v1", "-z", "-uall", "--no-renames"];
        let (changed, status) = tokio::join!(changed, git.run(&status));
        let (mut files, status) = (changed?, status?);
        let above = prefix.split('/').filter(|part| !part.is_empty()).count();
        let top = folder.ancestors().nth(above).unwrap_or(folder);
        for record in status.split(|byte| *byte == 0) {
            let Some(path) = record.strip_prefix(b"?? ") else {
                continue;
            };
            let path = String::from_utf8_lossy(path).into_owned();
            // A folder that is a repository of its own.
            if path.ends_with('/') {
                continue;
            }
            let lines = Self::text(top.join(&path)).await;
            let gone = false;
            files.push(Self { path, gone, lines });
        }
        Ok(files)
    }

    async fn text(file: PathBuf) -> Option<String> {
        let size = tokio::fs::symlink_metadata(&file).await.ok()?;
        if !size.is_file() || size.len() > MAX_NEW {
            return None;
        }
        let text = tokio::fs::read(&file).await.ok()?;
        (!text.contains(&0)).then(|| String::from_utf8_lossy(&text).into_owned())
    }

    async fn read(git: &Git, how: &[&str], between: &[&str]) -> Result<Vec<Self>, String> {
        let plain = [
            "--raw",
            "-z",
            "-p",
            "-U0",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
        ];
        Self::parse(&git.run(&[how, &plain, between, &["--"]].concat()).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::ChangedLines;

    #[test]
    fn each_file_has_its_own_lines_whatever_they_look_like() {
        let out = b":100644 100644 a b M\0b.bin\0:100644 000000 a 0 D\0g.js\0\
            :100644 100644 a b M\0x y.txt\0\0diff --git a/b.bin b/b.bin\n\
            Binary files a/b.bin and b/b.bin differ\ndiff --git a/g.js b/g.js\n\
            --- a/g.js\n+++ /dev/null\n@@ -1 +0,0 @@\n-gone\ndiff --git a/x y.txt b/x y.txt\n\
            --- a/x y.txt\t\n+++ b/x y.txt\t\n@@ -2 +2,2 @@ a\n-b\n+++ b/fake\n+diff --git a b\n";
        let read = ChangedLines::parse(out).unwrap();
        let file = |path: &str, gone, lines: Option<&str>| ChangedLines {
            path: path.into(),
            gone,
            lines: lines.map(Into::into),
        };
        assert_eq!(
            read,
            [
                file("b.bin", false, None),
                file("g.js", true, Some("gone\n")),
                file("x y.txt", false, Some("b\n++ b/fake\ndiff --git a b\n")),
            ]
        );
        // A name without its patch would hide what the file holds.
        assert!(ChangedLines::parse(b":100644 100644 a b M\0one.js\0\0").is_err());
    }
}
