//! One job: whether the tests a check names were run, read from what its command prints.
//!
//! The stored output keeps only its end, so the lines are read as they come.

/// The longest line looked at whole; the rest of a longer one is looked at in pieces.
const LINE: usize = 65_536;

/// The names one stream of a check's output still has to show.
pub(crate) struct Shown {
    /// The names not seen yet.
    wanted: Vec<String>,
    line: Vec<u8>,
}

impl Shown {
    pub(crate) fn of(wanted: &[String]) -> Self {
        Self {
            wanted: wanted.to_vec(),
            line: Vec::new(),
        }
    }

    pub(crate) fn read(&mut self, bytes: &[u8]) {
        if self.wanted.is_empty() {
            return;
        }
        for byte in bytes {
            // A redrawn line ends as a finished one does.
            let ends = matches!(byte, b'\n' | b'\r');
            if ends || self.line.len() >= LINE {
                self.end_line();
            }
            if !ends {
                self.line.push(*byte);
            }
        }
    }

    /// The names no line showed.
    pub(crate) fn missing(mut self) -> Vec<String> {
        self.end_line();
        self.wanted
    }

    fn end_line(&mut self) {
        let line = std::mem::take(&mut self.line);
        if line.is_empty() || self.wanted.is_empty() {
            return;
        }
        let line = Self::without_colours(&String::from_utf8_lossy(&line));
        self.wanted.retain(|name| !Self::ran(&line, name));
    }

    /// Whether `line` says that the test `name` ran, not that it began, waits or was left out.
    fn ran(line: &str, name: &str) -> bool {
        const BEGUN: [&str; 4] = ["=== RUN", "=== PAUSE", "=== CONT", "=== NAME"];
        const LEFT_OUT: [&str; 10] = [
            "# SKIP",
            "# TODO",
            "--- SKIP",
            "SKIPPED",
            "XFAIL",
            "... ignored",
            "↓",
            "﹣",
            "○",
            "↩",
        ];
        let Some(at) = line.find(name) else {
            return false;
        };
        // The runner's own words stand around the name, which may hold the same ones.
        let around = [&line[..at], &line[at + name.len()..]];
        let begins = line.trim_start();
        !BEGUN.iter().any(|mark| begins.starts_with(mark))
            && !around.iter().any(|part| {
                let first = part.split_whitespace().next();
                LEFT_OUT.iter().any(|mark| part.contains(mark))
                    || matches!(first, Some("Skipped" | "skipped" | "pending" | "todo"))
            })
    }

    fn without_colours(line: &str) -> String {
        let mut text = String::with_capacity(line.len());
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\u{1b}' && chars.peek() == Some(&'[') {
                chars.next();
                while chars.next().is_some_and(|c| !matches!(c, '@'..='~')) {}
            } else {
                text.push(c);
            }
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::Shown;

    fn missing(wanted: &[&str], pieces: &[&str]) -> Vec<String> {
        let wanted: Vec<String> = wanted.iter().map(|name| name.to_string()).collect();
        let mut shown = Shown::of(&wanted);
        for piece in pieces {
            shown.read(piece.as_bytes());
        }
        shown.missing()
    }

    #[test]
    fn a_test_that_ran_is_shown_in_each_runners_words() {
        for (name, line) in [
            (
                "a_retry_makes_one",
                "test orders::a_retry_makes_one ... ok\n",
            ),
            ("one order", "✔ a retry makes one order (0.51ms)\n"),
            ("one order", "ok 3 - a retry makes one order\n"),
            (
                "one order",
                "\u{1b}[32m✓\u{1b}[39m src/a.test.ts > orders > one order 3ms\n",
            ),
            (
                "TestRetry",
                "=== RUN   TestRetry\n--- PASS: TestRetry (0.00s)\n",
            ),
            (
                "test_retry",
                "tests/test_a.py::test_retry PASSED    [ 50%]\n",
            ),
            ("Retry", "  Passed Orders.Retry [12 ms]\n"),
            // Words of a skip inside the test's own name.
            ("a skipped order # SKIP", "✔ a skipped order # SKIP (1ms)\n"),
        ] {
            assert!(missing(&[name], &[line]).is_empty(), "{line}");
        }
    }

    #[test]
    fn a_test_left_out_or_only_begun_is_not_shown() {
        for (name, line) in [
            ("a_retry", "test a_retry ... ignored\n"),
            ("one order", "﹣ one order (0.1ms) # SKIP\n"),
            ("one order", "ok 3 - one order # SKIP\n"),
            ("one order", " ↓ src/a.test.ts > one order\n"),
            (
                "TestRetry",
                "=== RUN   TestRetry\n--- SKIP: TestRetry (0.00s)\n",
            ),
            (
                "test_retry",
                "tests/test_a.py::test_retry SKIPPED (no database)\n",
            ),
            ("Retry", "  Skipped Orders.Retry [< 1 ms]\n"),
            ("one order", "orders work\n"),
        ] {
            assert_eq!(missing(&[name], &[line]), [name], "{line}");
        }
    }

    #[test]
    fn a_name_cut_between_two_reads_is_still_found() {
        let read = ["ok 1 - a retry ma", "kes one order\nok 2 - ot", "her"];
        assert!(missing(&["a retry makes one order", "other"], &read).is_empty());
    }
}
