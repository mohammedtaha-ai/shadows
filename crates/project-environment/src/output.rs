//! One job: the last lines each command printed, held in memory for its readers.
use std::collections::VecDeque;

const MAX_LINES: usize = 5_000;
const MAX_BYTES: usize = 1_048_576;
const MAX_LINE: usize = 8_192;

/// Turns one stream's bytes into lines: a carriage return starts the line again, as a
/// terminal shows a progress bar, and colour codes are left out.
#[derive(Default)]
pub(crate) struct Lines {
    partial: Vec<u8>,
}

impl Lines {
    pub(crate) fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        for byte in bytes {
            match byte {
                b'\n' => out.push(self.line()),
                // A line without end is cut, so a binary stream cannot grow it for ever.
                _ if self.partial.len() >= MAX_LINE => {
                    out.push(self.line());
                    self.partial.push(*byte);
                }
                _ => self.partial.push(*byte),
            }
        }
        out
    }

    pub(crate) fn finish(&mut self) -> Vec<String> {
        if self.partial.is_empty() {
            Vec::new()
        } else {
            vec![self.line()]
        }
    }

    fn line(&mut self) -> String {
        let bytes = std::mem::take(&mut self.partial);
        let text = String::from_utf8_lossy(&bytes);
        let text = text.trim_end_matches('\r');
        plain(text.rsplit('\r').next().unwrap_or_default())
    }
}

/// `text` without its terminal escape sequences.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            if c == '\t' || !c.is_control() {
                out.push(c);
            }
            continue;
        }
        match chars.next() {
            Some('[') => while chars.next().is_some_and(|c| !('@'..='~').contains(&c)) {},
            // A window title or a link: up to the bell or the string's end.
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\u{7}' || (c == '\u{1b}' && chars.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The address a development server prints once it listens.
pub(crate) fn printed_url(line: &str) -> Option<String> {
    let start = line.find("http://").or_else(|| line.find("https://"))?;
    let url: &str = line[start..]
        .split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ')' | ','))
        .next()?;
    let url = url.trim_end_matches('.');
    let host = url.split_once("://")?.1;
    let local = ["localhost", "127.0.0.1", "0.0.0.0", "[::1]", "[::]"]
        .iter()
        .find(|name| host.starts_with(**name))?;
    host[local.len()..]
        .strip_prefix(':')
        .filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))?;
    // An address that means "every interface" is not one a browser opens.
    Some(
        url.replacen("0.0.0.0", "localhost", 1)
            .replacen("[::]", "localhost", 1),
    )
}

#[derive(Default)]
pub(crate) struct Ring {
    first: u64,
    lines: VecDeque<String>,
    bytes: usize,
}

impl Ring {
    /// Keeps `lines` and answers the number of the first.
    pub(crate) fn add(&mut self, lines: &[String]) -> u64 {
        let at = self.first + self.lines.len() as u64;
        for line in lines {
            self.bytes += line.len();
            self.lines.push_back(line.clone());
        }
        while self.lines.len() > MAX_LINES || self.bytes > MAX_BYTES {
            let Some(line) = self.lines.pop_front() else {
                break;
            };
            self.bytes -= line.len();
            self.first += 1;
        }
        at
    }

    /// The last `count` lines and the number of the first of them.
    pub(crate) fn last(&self, count: usize) -> (u64, Vec<String>) {
        let skip = self.lines.len().saturating_sub(count);
        (
            self.first + skip as u64,
            self.lines.iter().skip(skip).cloned().collect(),
        )
    }

    pub(crate) fn end(&self) -> u64 {
        self.first + self.lines.len() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::{Lines, printed_url};

    #[test]
    fn a_server_line_is_plain_text_and_gives_its_address() {
        let mut lines = Lines::default();
        let out = lines.push(
            b"10%\r50%\r100%\r\n  \x1b[32m\xe2\x9e\x9c\x1b[39m  \
            \x1b[1mLocal\x1b[22m:   \
            \x1b[36mhttp://localhost:\x1b[1m5173\x1b[22m/\x1b[39m\n",
        );
        assert_eq!(out[0], "100%");
        assert_eq!(
            printed_url(&out[1]).as_deref(),
            Some("http://localhost:5173/")
        );
        assert_eq!(
            printed_url("Listening on http://0.0.0.0:8080."),
            Some("http://localhost:8080".into())
        );
        assert_eq!(printed_url("see https://vite.dev/guide"), None);
    }
}
