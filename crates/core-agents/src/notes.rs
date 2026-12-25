//! The files an agent's notes are, inside its home and nowhere else.
//!
//! Claude Code keeps an agent's memory under `<home>/projects/<folder>/memory`: one file per
//! note, and an index, `MEMORY.md`, whose lines open every new conversation. A note is only ever
//! reached by finding it in such a folder, so no path a caller writes can name another file.
use crate::memory::{
    AgentMemory, MemoryNote, NoteContent, NoteKeeping, NoteOutcome, UnreadMemory, UnreadReason,
};
use crate::{Agents, AgentsError};
use core_db::Storage;
use sha2::{Digest, Sha256};
use std::io::{Error, ErrorKind, Write};
use std::path::Path;

/// The largest note opened, in bytes; a conversation is given far less.
pub(crate) const MAX_NOTE_BYTES: usize = 256 * 1024;
const MAX_NOTES: usize = 1000;
const MAX_DEPTH: usize = 8;
const INDEX: &str = "MEMORY.md";
const BOM: &str = "\u{feff}";

impl AgentMemory {
    /// What the agent's home keeps now (blocking).
    pub(crate) fn read(home: &Path) -> Self {
        let mut memory = Self {
            home: home.to_string_lossy().into_owned(),
            keeping: keeping(home),
            notes: Vec::new(),
            unread: Vec::new(),
        };
        for (name, project) in memory.folder(home, "projects") {
            if project {
                let rel = format!("projects/{name}/memory");
                memory.walk(home, &rel, 0);
            }
        }
        memory
    }

    /// The names in the folder at `rel` and whether each is a folder, in order. What is not
    /// there holds nothing; a link, or what cannot be read, is said.
    fn folder(&mut self, home: &Path, rel: &str) -> Vec<(String, bool)> {
        match entries(&home.join(rel)) {
            Ok(Some(found)) => {
                let mut names = Vec::with_capacity(found.len());
                for (name, kind) in found {
                    if name.starts_with('.') {
                        // The program's own locks and drafts.
                        continue;
                    }
                    if kind.is_dir() || kind.is_file() {
                        names.push((name, kind.is_dir()));
                    } else {
                        self.missed(&format!("{rel}/{name}"), UnreadReason::Link, "");
                    }
                }
                names
            }
            Ok(None) => {
                self.missed(rel, UnreadReason::Link, "");
                Vec::new()
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
            Err(error) => {
                self.missed(rel, UnreadReason::Failed, &error.to_string());
                Vec::new()
            }
        }
    }

    fn walk(&mut self, home: &Path, rel: &str, depth: usize) {
        for (name, is_folder) in self.folder(home, rel) {
            let path = format!("{rel}/{name}");
            if self.notes.len() >= MAX_NOTES || depth >= MAX_DEPTH {
                self.missed(rel, UnreadReason::TooMany, "");
                return;
            }
            if is_folder {
                self.walk(home, &path, depth + 1);
                continue;
            }
            match note(home, &path) {
                Ok(note) => self.notes.push(note),
                Err(error) => self.missed(&path, UnreadReason::Failed, &error.to_string()),
            }
        }
    }

    fn missed(&mut self, path: &str, reason: UnreadReason, message: &str) {
        self.unread.push(UnreadMemory {
            path: path.into(),
            reason,
            message: message.into(),
        });
    }

    /// The note at `path`; `Err` when it stands where something could not be read.
    fn find(self, path: &str) -> Result<Option<MemoryNote>, String> {
        let missed = self.unread.iter().find(|missed| {
            path.strip_prefix(&missed.path)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        });
        let why = missed.map(|missed| match missed.reason {
            UnreadReason::Link => format!("{} is a link to another place", missed.path),
            UnreadReason::TooMany => format!("{} holds too many files", missed.path),
            UnreadReason::Failed => missed.message.clone(),
        });
        match (self.notes.into_iter().find(|note| note.path == path), why) {
            (Some(note), _) => Ok(Some(note)),
            (None, Some(why)) => Err(why),
            (None, None) => Ok(None),
        }
    }
}

impl Agents {
    /// Puts `text` in the place of the note read at `base` (blocking).
    pub(crate) fn correct_at(
        home: &Path,
        path: &str,
        base: &str,
        text: &str,
    ) -> Result<NoteOutcome, AgentsError> {
        split(path)?;
        let found = match AgentMemory::read(home).find(path) {
            Ok(found) => found,
            Err(message) => return Ok(NoteOutcome::NotDone { message }),
        };
        let Some(note) = found else {
            return Ok(NoteOutcome::Changed { current: None });
        };
        let text = text.replace("\r\n", "\n");
        match &note.content {
            // Already as the person wants it, as after a write whose record was lost.
            NoteContent::Text { text: now, hash } if *now == text => {
                Ok(NoteOutcome::Corrected { hash: hash.clone() })
            }
            NoteContent::Text { hash, .. } if hash == base => {
                Ok(rewrite(home, path, base, |_| text))
            }
            _ => Ok(NoteOutcome::Changed {
                current: Some(note),
            }),
        }
    }

    /// Takes the note read at `base` out of the folder, and the index's lines that lead to it
    /// first: one of those lines alone would tell the next conversation what it said (blocking).
    pub(crate) fn forget_at(
        home: &Path,
        path: &str,
        base: Option<&str>,
    ) -> Result<NoteOutcome, AgentsError> {
        let (folder, own) = split(path)?;
        let memory = AgentMemory::read(home);
        match memory.clone().find(path) {
            Ok(Some(note)) if note.content.hash() != base => {
                return Ok(NoteOutcome::Changed {
                    current: Some(note),
                });
            }
            Ok(_) => {}
            Err(message) => return Ok(NoteOutcome::NotDone { message }),
        }
        if own != INDEX
            && let Err(message) = forget_pointers(home, memory, &format!("{folder}/{INDEX}"), own)
        {
            return Ok(NoteOutcome::NotDone { message });
        }
        Ok(match std::fs::remove_file(home.join(path)) {
            Ok(()) => NoteOutcome::Forgotten,
            Err(error) if error.kind() == ErrorKind::NotFound => NoteOutcome::Forgotten,
            Err(error) => NoteOutcome::NotDone {
                message: error.to_string(),
            },
        })
    }

    pub(crate) fn hash(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }
}

/// Takes the lines that lead to the note `own` out of the index at `index`, or says why it
/// could not.
fn forget_pointers(home: &Path, memory: AgentMemory, index: &str, own: &str) -> Result<(), String> {
    let Some(note) = memory.find(index)? else {
        return Ok(());
    };
    let NoteContent::Text { text, hash } = note.content else {
        return Err(format!(
            "{INDEX} is not text, and it may still tell this note"
        ));
    };
    if !text.lines().any(|line| leads_to(line, own)) {
        return Ok(());
    }
    let without = |text: &str| {
        (text.split_inclusive('\n'))
            .filter(|line| !leads_to(line, own))
            .collect()
    };
    match rewrite(home, index, &hash, without) {
        NoteOutcome::NotDone { message } => Err(message),
        NoteOutcome::Changed { .. } => Err(format!("{INDEX} changed while it was read")),
        NoteOutcome::Corrected { .. } | NoteOutcome::Forgotten => Ok(()),
    }
}

/// The memory folder of a note's path and the note's own name in it. Only what `read` can answer
/// has that shape.
fn split(path: &str) -> Result<(&str, &str), AgentsError> {
    let refuse = || AgentsError::Invalid("not one of the agent's notes".into());
    let parts: Vec<&str> = path.split('/').collect();
    let plain = |part: &&str| {
        !part.is_empty() && !part.starts_with('.') && !part.contains(['\\', ':', '\0'])
    };
    if parts.len() < 4 || parts[0] != "projects" || parts[2] != "memory" || !parts.iter().all(plain)
    {
        return Err(refuse());
    }
    let folder = parts[..3].iter().map(|part| part.len() + 1).sum::<usize>();
    Ok((&path[..folder - 1], &path[folder..]))
}

/// Whether a line of the index links to the note `own`.
fn leads_to(line: &str, own: &str) -> bool {
    line.split("](").skip(1).any(|rest| {
        let target = rest.split(')').next().unwrap_or(rest).trim();
        let target = target.trim_start_matches('<').trim_end_matches('>');
        let target = target.replace('\\', "/").replace("%20", " ");
        target.strip_prefix("./").unwrap_or(&target) == own
    })
}

/// A folder's names, sorted; `None` for a link in its place.
fn entries(folder: &Path) -> Result<Option<Vec<(String, std::fs::FileType)>>, Error> {
    if std::fs::symlink_metadata(folder)?.file_type().is_symlink() {
        return Ok(None);
    }
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        found.push((
            entry.file_name().to_string_lossy().into_owned(),
            entry.file_type()?,
        ));
    }
    found.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(Some(found))
}

fn note(home: &Path, path: &str) -> Result<MemoryNote, Error> {
    let file = home.join(path);
    let meta = std::fs::symlink_metadata(&file)?;
    let content = if meta.len() > MAX_NOTE_BYTES as u64 {
        NoteContent::TooLarge
    } else {
        let bytes = std::fs::read(&file)?;
        match std::str::from_utf8(&bytes) {
            Ok(text) if !text.contains('\0') => NoteContent::Text {
                text: text.strip_prefix(BOM).unwrap_or(text).replace("\r\n", "\n"),
                hash: Agents::hash(&bytes),
            },
            _ => NoteContent::NotText,
        }
    };
    Ok(MemoryNote {
        path: path.into(),
        index: path.split('/').skip(3).eq([INDEX]),
        modified_at: Storage::format_time(meta.modified()?.into()),
        size: meta.len(),
        content,
    })
}

/// Whether the agent's own settings let Claude Code keep notes where they are looked for.
fn keeping(home: &Path) -> NoteKeeping {
    let settings: serde_json::Value = std::fs::read(home.join("settings.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    if settings["autoMemoryEnabled"] == serde_json::Value::Bool(false) {
        NoteKeeping::Off
    } else if settings["autoMemoryDirectory"].is_string() {
        NoteKeeping::Elsewhere
    } else {
        NoteKeeping::Here
    }
}

/// Writes what `change` makes of the text file at `path`, whole or not at all, while its bytes
/// are still the ones `base` names. Its line endings and its byte order mark stay.
fn rewrite(
    home: &Path,
    path: &str,
    base: &str,
    change: impl FnOnce(&str) -> String,
) -> NoteOutcome {
    let file = home.join(path);
    let write = || -> Result<Option<String>, Error> {
        let bytes = std::fs::read(&file)?;
        if Agents::hash(&bytes) != base {
            return Ok(None);
        }
        let raw = String::from_utf8(bytes).map_err(Error::other)?;
        let (mark, body) = match raw.strip_prefix(BOM) {
            Some(body) => (BOM, body),
            None => ("", raw.as_str()),
        };
        let mut text = change(&body.replace("\r\n", "\n"));
        if body.contains("\r\n") {
            text = text.replace('\n', "\r\n");
        }
        let new = format!("{mark}{text}").into_bytes();
        replace(home, &file, base, &new)
    };
    match write() {
        Ok(Some(hash)) => NoteOutcome::Corrected { hash },
        Ok(None) => NoteOutcome::Changed {
            current: note(home, path).ok(),
        },
        Err(error) => NoteOutcome::NotDone {
            message: error.to_string(),
        },
    }
}

/// Gives `file` the bytes in one step, from a draft beside the agent's settings, where neither
/// Claude Code nor the page looks for notes. `None` when the file is no longer the one at `base`.
fn replace(home: &Path, file: &Path, base: &str, bytes: &[u8]) -> Result<Option<String>, Error> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let draft = home.join(format!(".note-{}-{nanos}.tmp", std::process::id()));
    let put = || -> Result<Option<String>, Error> {
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&draft)?;
        out.write_all(bytes)?;
        out.sync_all()?;
        drop(out);
        // On Windows an indexer or an antivirus may hold the file just written, and the rename
        // is denied until it lets go: the same is tried again for a while, unless she wrote.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            if Agents::hash(&std::fs::read(file)?) != base {
                return Ok(None);
            }
            match std::fs::rename(&draft, file) {
                Ok(()) => return Ok(Some(Agents::hash(bytes))),
                Err(error)
                    if cfg!(windows)
                        && matches!(error.raw_os_error(), Some(5 | 32))
                        && std::time::Instant::now() < until =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
                Err(error) => return Err(error),
            }
        }
    };
    let done = put();
    if !matches!(done, Ok(Some(_))) {
        let _ = std::fs::remove_file(&draft);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = "projects/C--بيت-her-home/memory";

    fn home(notes: &[(&str, &str)]) -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        for (name, text) in notes {
            let file = home.path().join(FOLDER).join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        home
    }

    fn at(name: &str) -> String {
        format!("{FOLDER}/{name}")
    }

    fn paths(home: &Path) -> Vec<String> {
        (AgentMemory::read(home).notes.into_iter())
            .map(|note| note.path)
            .collect()
    }

    fn hash(home: &Path, name: &str) -> String {
        Agents::hash(&std::fs::read(home.join(at(name))).unwrap())
    }

    #[cfg(windows)]
    fn link(from: &Path, to: &Path) {
        // cmd reads a `/` in a path as the start of a switch.
        let plain = |path: &Path| path.to_string_lossy().replace('/', "\\");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J", &plain(from), &plain(to)])
            .output()
            .unwrap();
        assert!(made.status.success());
    }
    #[cfg(unix)]
    fn link(from: &Path, to: &Path) {
        std::os::unix::fs::symlink(to, from).unwrap();
    }

    #[test]
    fn only_her_notes_are_listed() {
        let home = home(&[("MEMORY.md", "- [Tea](tea.md)"), ("team/plan.md", "x")]);
        std::fs::write(home.path().join("settings.json"), "{}").unwrap();
        std::fs::write(home.path().join(".credentials.json"), "secret").unwrap();
        std::fs::write(
            home.path().join("projects/C--بيت-her-home/talk.jsonl"),
            "{}",
        )
        .unwrap();
        std::fs::write(home.path().join(at(".lock")), "1").unwrap();
        let memory = AgentMemory::read(home.path());
        assert_eq!(paths(home.path()), [at("MEMORY.md"), at("team/plan.md")]);
        assert!(memory.notes[0].index && !memory.notes[1].index);
        assert!(memory.unread.is_empty());
    }

    #[test]
    fn a_link_out_of_the_folder_is_named_and_never_followed() {
        let home = home(&[("a.md", "mine")]);
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret.md"), "theirs").unwrap();
        link(&home.path().join(at("out")), outside.path());
        let memory = AgentMemory::read(home.path());
        assert_eq!(paths(home.path()), [at("a.md")]);
        assert_eq!(memory.unread[0].path, at("out"));
        assert_eq!(memory.unread[0].reason, UnreadReason::Link);
        for done in [
            Agents::forget_at(home.path(), &at("out/secret.md"), None).unwrap(),
            Agents::correct_at(home.path(), &at("out/secret.md"), "x", "mine").unwrap(),
        ] {
            assert!(matches!(done, NoteOutcome::NotDone { .. }), "{done:?}");
        }
        let kept = std::fs::read_to_string(outside.path().join("secret.md")).unwrap();
        assert_eq!(kept, "theirs");
    }

    #[test]
    fn no_other_file_can_be_named() {
        let home = home(&[("a.md", "mine")]);
        std::fs::write(home.path().join("settings.json"), "{}").unwrap();
        for path in [
            "settings.json",
            "../settings.json",
            "projects/x/memory/../../../settings.json",
            "projects/x/memory/..\\..\\..\\settings.json",
            "projects/x/memory",
            "projects/x/talk.jsonl",
            "projects/x/memory/C:/secret.md",
        ] {
            let refused = Agents::forget_at(home.path(), path, None);
            assert!(matches!(refused, Err(AgentsError::Invalid(_))), "{path}");
            let refused = Agents::correct_at(home.path(), path, "", "x");
            assert!(matches!(refused, Err(AgentsError::Invalid(_))), "{path}");
        }
        assert!(home.path().join("settings.json").is_file());
    }

    #[test]
    fn a_note_she_changed_meanwhile_is_not_written_over() {
        let home = home(&[("a.md", "old\r\n")]);
        let read = hash(home.path(), "a.md");
        std::fs::write(home.path().join(at("a.md")), "hers").unwrap();
        let outcomes = [
            Agents::correct_at(home.path(), &at("a.md"), &read, "mine").unwrap(),
            Agents::forget_at(home.path(), &at("a.md"), Some(&read)).unwrap(),
        ];
        for outcome in outcomes {
            let NoteOutcome::Changed { current } = outcome else {
                panic!("{outcome:?}");
            };
            let NoteContent::Text { text, .. } = current.unwrap().content else {
                panic!("not text");
            };
            assert_eq!(text, "hers");
        }
    }

    #[test]
    fn a_correction_keeps_the_files_line_endings_and_is_safe_to_repeat() {
        let home = home(&[("a.md", "one\r\ntwo\r\n")]);
        let read = hash(home.path(), "a.md");
        let correct = || Agents::correct_at(home.path(), &at("a.md"), &read, "one\n2\n").unwrap();
        let first = correct();
        let file = std::fs::read(home.path().join(at("a.md"))).unwrap();
        assert_eq!(file, b"one\r\n2\r\n");
        assert_eq!(correct(), first);
        let left = std::fs::read_dir(home.path()).unwrap().count();
        assert_eq!(left, 1, "no draft stays");
    }

    #[test]
    fn a_forgotten_note_leaves_the_index_too() {
        let index = "- [Tea](tea.md) — green\n- [Tea room](team/tea.md) — two\nplain\n";
        let home = home(&[
            ("MEMORY.md", index),
            ("tea.md", "green"),
            ("team/tea.md", "x"),
        ]);
        let read = hash(home.path(), "tea.md");
        let forget = || Agents::forget_at(home.path(), &at("tea.md"), Some(&read)).unwrap();
        assert_eq!(forget(), NoteOutcome::Forgotten);
        assert_eq!(paths(home.path()), [at("MEMORY.md"), at("team/tea.md")]);
        let index = std::fs::read_to_string(home.path().join(at("MEMORY.md"))).unwrap();
        assert_eq!(index, "- [Tea room](team/tea.md) — two\nplain\n");
        assert_eq!(forget(), NoteOutcome::Forgotten, "again changes nothing");
    }

    /// Her index may still say what the note said: a note is never called forgotten then.
    #[test]
    fn an_index_that_cannot_be_read_stops_the_forgetting() {
        let home = home(&[("tea.md", "green")]);
        std::fs::write(home.path().join(at("MEMORY.md")), [0xff, 0xfe, 0]).unwrap();
        let read = hash(home.path(), "tea.md");
        let outcome = Agents::forget_at(home.path(), &at("tea.md"), Some(&read)).unwrap();
        assert!(matches!(outcome, NoteOutcome::NotDone { .. }));
        assert!(home.path().join(at("tea.md")).is_file());
    }
}
