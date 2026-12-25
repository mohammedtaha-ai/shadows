//! One job: a file's line endings, kept through an edit.
//!
//! A browser's text box turns every line ending into `\n`, so an edited text
//! cannot say how its file ends its lines. The file on disk still does: each
//! line the person left alone takes its own ending back, and a new one takes
//! the ending of the line before it.

use std::time::{Duration, Instant};

use similar::{Algorithm, DiffOp, capture_diff_slices_deadline};

/// How long lines are matched one by one in a file of mixed endings; past it
/// a changed stretch is matched by position.
const MATCHING: Duration = Duration::from_secs(1);

/// How a file ends its lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LineEndings {
    Lf,
    Crlf,
    Cr,
    /// More than one kind; each line keeps its own.
    Mixed,
    /// One line, with no ending.
    None,
}

/// One line without its ending, and the ending (`""` for a last line without one).
struct Line<'a> {
    text: &'a str,
    end: &'a str,
}

fn lines(text: &str) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let at = rest.find(['\n', '\r']).unwrap_or(rest.len());
        let end = match &rest.as_bytes()[at..] {
            [b'\r', b'\n', ..] => 2,
            [] => 0,
            _ => 1,
        };
        out.push(Line {
            text: &rest[..at],
            end: &rest[at..at + end],
        });
        rest = &rest[at + end..];
    }
    out
}

impl LineEndings {
    pub(crate) fn of(text: &str) -> Self {
        let mut found = Self::None;
        for line in lines(text) {
            let this = match line.end {
                "" => continue,
                "\n" => Self::Lf,
                "\r" => Self::Cr,
                _ => Self::Crlf,
            };
            if found == Self::None {
                found = this;
            } else if found != this {
                return Self::Mixed;
            }
        }
        found
    }

    /// `text` with every line ending as `\n`: what the person edits.
    pub(crate) fn plain(text: &str) -> String {
        if !text.contains('\r') {
            return text.to_string();
        }
        text.replace("\r\n", "\n").replace('\r', "\n")
    }

    /// `restore` for the bytes of a file in any encoding that writes a line's
    /// end as ASCII does.
    pub fn restore_bytes(file: &[u8], edited: &[u8]) -> Vec<u8> {
        // Each byte as the letter of its number, there and back.
        let text = |bytes: &[u8]| bytes.iter().map(|byte| char::from(*byte)).collect();
        let (file, edited): (String, String) = (text(file), text(edited));
        let ended = Self::restore(&file, &edited);
        ended.chars().map(|letter| letter as u8).collect()
    }

    /// `edited`, whose lines end in `\n`, with the endings of `file`, the text
    /// it was edited from. A file that has none gets `\n`.
    pub(crate) fn restore(file: &str, edited: &str) -> String {
        let one = match Self::of(file) {
            Self::Lf | Self::None => return edited.to_string(),
            Self::Crlf => Some("\r\n"),
            Self::Cr => Some("\r"),
            Self::Mixed => None,
        };
        if let Some(end) = one {
            return edited.replace('\n', end);
        }
        let (old, new) = (lines(file), lines(edited));
        let mut ends = vec![""; new.len()];
        let matched = capture_diff_slices_deadline(
            Algorithm::Myers,
            &old.iter().map(|line| line.text).collect::<Vec<_>>(),
            &new.iter().map(|line| line.text).collect::<Vec<_>>(),
            Some(Instant::now() + MATCHING),
        );
        for op in matched {
            let (from, to, len) = match op {
                DiffOp::Equal {
                    old_index,
                    new_index,
                    len,
                } => (old_index, new_index, len),
                DiffOp::Replace {
                    old_index,
                    old_len,
                    new_index,
                    new_len,
                } => (old_index, new_index, old_len.min(new_len)),
                DiffOp::Delete { .. } | DiffOp::Insert { .. } => continue,
            };
            for at in 0..len {
                ends[to + at] = old[from + at].end;
            }
        }
        let first = old.iter().map(|line| line.end).find(|end| !end.is_empty());
        let mut last = first.unwrap_or("\n");
        let mut out = String::with_capacity(edited.len() + old.len());
        for (line, own) in new.iter().zip(ends) {
            out.push_str(line.text);
            if line.end.is_empty() {
                continue;
            }
            if !own.is_empty() {
                last = own;
            }
            out.push_str(last);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::LineEndings;

    #[test]
    fn a_mixed_file_keeps_each_lines_own_ending() {
        let file = "one\r\ntwo\nthree\rfour\r\n\nsix";
        let edit = |from: &str, to: &str| {
            LineEndings::restore(file, &LineEndings::plain(file).replace(from, to))
        };
        assert_eq!(edit("x", "x"), file);
        assert_eq!(edit("three", "3"), file.replace("three", "3"));
        // A new line ends as the one before it; the rest keep theirs.
        assert_eq!(
            edit("four\n", "four\nfive\n"),
            "one\r\ntwo\nthree\rfour\r\nfive\r\n\nsix"
        );
        assert_eq!(edit("two\n", ""), "one\r\nthree\rfour\r\n\nsix");
        // Two edits apart from each other leave what is between them.
        let both = LineEndings::plain(file)
            .replace("one", "1")
            .replace("six", "6\n");
        assert_eq!(
            LineEndings::restore(file, &both),
            "1\r\ntwo\nthree\rfour\r\n\n6\n"
        );
    }
}
