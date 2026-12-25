//! The trial an item may carry beside its files: an example, one check over it, and its limits.
//!
//! `trial.json` in the item's folder, with what the example needs in `trial/`:
//! `{"example": {"input": "trial/a", "good": "trial/b"},
//!   "check": {"command": ["node", "trial/check.mjs"], "seconds": 20}, "limits": ["..."]}`
use crate::files::Content;
use serde::{Deserialize, Serialize};

const MAX_BYTES: usize = 16 * 1024;
const MAX_SECONDS: u64 = 120;
const MAX_WORDS: usize = 32;
const MAX_WORD: usize = 1000;
const MAX_LIMITS: usize = 10;
const MAX_LIMIT: usize = 300;

/// An item's trial as its page shows it.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct Trial {
    /// What goes in.
    pub input: TrialFile,
    /// What a good result looks like.
    pub good: TrialFile,
    /// The program and each of its arguments, exactly as they run.
    pub command: Vec<String>,
    pub seconds: u64,
    /// When not to use the item, and what it does not cover.
    pub limits: Vec<String>,
}

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct TrialFile {
    pub path: String,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    example: Example,
    check: Check,
    limits: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Example {
    input: String,
    good: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    command: Vec<String>,
    seconds: u64,
}

impl Trial {
    pub(super) const FILE: &str = "trial.json";
    const FOLDER: &str = "trial/";

    /// Whether a file of an item with a trial belongs to the trial, not to the item's work.
    pub(super) fn owns(name: &str) -> bool {
        name == Self::FILE || name.starts_with(Self::FOLDER)
    }

    /// The item's trial, `None` when it carries none, or what is wrong with it.
    pub(super) fn read(content: &Content) -> Result<Option<Self>, String> {
        let Some(bytes) = content.file(Self::FILE) else {
            return Ok(None);
        };
        Self::parse(bytes, content)
            .map(Some)
            .map_err(|wrong| format!("{}: {wrong}", Self::FILE))
    }

    fn parse(bytes: &[u8], content: &Content) -> Result<Self, String> {
        if bytes.len() > MAX_BYTES {
            return Err(format!("it is longer than {MAX_BYTES} bytes"));
        }
        let written: Written = serde_json::from_slice(bytes).map_err(|wrong| wrong.to_string())?;
        let Check { command, seconds } = written.check;
        Self::check_command(&command)?;
        if !(1..=MAX_SECONDS).contains(&seconds) {
            return Err(format!("check.seconds is from 1 to {MAX_SECONDS}"));
        }
        let limits = written.limits;
        let said = |limit: &String| !limit.trim().is_empty() && limit.chars().count() <= MAX_LIMIT;
        if !(1..=MAX_LIMITS).contains(&limits.len()) || !limits.iter().all(said) {
            return Err(format!(
                "limits holds 1 to {MAX_LIMITS} lines, each of at most {MAX_LIMIT} letters"
            ));
        }
        Ok(Self {
            input: Self::example("example.input", written.example.input, content)?,
            good: Self::example("example.good", written.example.good, content)?,
            command,
            seconds,
            limits,
        })
    }

    fn example(key: &str, path: String, content: &Content) -> Result<TrialFile, String> {
        // Only a file that was read from inside the item is found, so no other path passes.
        let bytes = content
            .file(&path)
            .filter(|_| path.starts_with(Self::FOLDER));
        let text = bytes
            .filter(|bytes| bytes.len() <= MAX_BYTES)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .ok_or_else(|| {
                format!(
                    "{key} is `{path}`, and it must name a text file of at most {MAX_BYTES} \
                     bytes in the item's {} folder",
                    Self::FOLDER
                )
            })?
            .to_owned();
        Ok(TrialFile { path, text })
    }

    /// This keeps a mistake from pointing outside the item. It does not confine the program:
    /// the person reads the whole command before running it.
    fn check_command(command: &[String]) -> Result<(), String> {
        // A character that is not seen, or turns the line around, would show another command.
        let unseen = |c: char| {
            c.is_control()
                || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                    | '\u{2060}'..='\u{2069}' | '\u{feff}')
        };
        let word = |word: &String| word.len() <= MAX_WORD && !word.contains(unseen);
        if !(1..=MAX_WORDS).contains(&command.len()) || !command.iter().all(word) {
            return Err(format!(
                "check.command holds 1 to {MAX_WORDS} words of at most {MAX_WORD} bytes, each \
                 on one line and with no hidden characters"
            ));
        }
        let program = &command[0];
        let bare = |c: char| c.is_ascii_alphanumeric() || "-_.+".contains(c);
        if !program.starts_with(|c: char| c.is_ascii_alphanumeric()) || !program.chars().all(bare) {
            return Err(format!(
                "check.command starts with `{program}`, and it must start with the name of a \
                 program on the computer, such as `node`, with the item's script after it"
            ));
        }
        match command[1..].iter().find(|word| Self::leaves(word)) {
            Some(outside) => Err(format!(
                "check.command names `{outside}`, which is outside the item's folder"
            )),
            None => Ok(()),
        }
    }

    /// Whether an argument, or the value of an `--option=value`, is a path out of the item.
    fn leaves(word: &str) -> bool {
        let path = match word.split_once('=') {
            Some((option, value)) if option.starts_with('-') => value,
            _ => word,
        };
        let drive = path.as_bytes();
        path.starts_with(['/', '\\', '~'])
            || (drive.len() >= 2 && drive[0].is_ascii_alphabetic() && drive[1] == b':')
            || path.split(['/', '\\']).any(|part| part == "..")
    }
}
