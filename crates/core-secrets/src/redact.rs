//! One job: keeping secret values out of a text.
//!
//! What a program prints goes by as a stream, and loses each value of the project it runs for.
//! A text that is kept, or told to an agent, is somebody's words: there only what looks like a
//! secret is replaced, and an ordinary word that was also saved as a value stays.
use crate::token_shape::{MARK as TOKEN, TokenShape};

/// A shorter value is part of ordinary text, and hiding it would garble every line.
const SHORTEST: usize = 4;
/// What takes the place of a value the text's writer was never given. It has no name, since the
/// name is not theirs to read either.
const UNNAMED: &str = "[hidden secret]";

/// Replaces each secret's value by `[secret NAME]`: in a stream read in pieces, or in a whole
/// text. A value split across two reads is still found: the end of a piece that could begin one
/// waits for the next.
#[derive(Clone, Default)]
pub struct Redactor {
    /// For a stream. Longest first, so a value that contains another is replaced whole.
    values: Vec<(Vec<u8>, Vec<u8>)>,
    pending: Vec<u8>,
    /// For a whole text, longest first too.
    kept: Vec<Kept>,
}

/// A saved value as it is looked for in a whole text.
#[derive(Clone)]
struct Kept {
    value: String,
    mark: String,
    /// It can be nothing else, so it is found inside a longer word too.
    anywhere: bool,
}

impl Kept {
    /// At least this long, and of more than one kind of character, a value is no ordinary word.
    const MIXED: usize = 8;
    /// At least this long, it is taken for a secret whatever it is made of.
    const LONG: usize = 16;
    /// The least of a value that is known by its being random.
    const RANDOM: usize = 20;

    fn new(value: &str, mark: String) -> Self {
        Self {
            value: value.to_owned(),
            mark,
            anywhere: TokenShape::random(value, Self::RANDOM),
        }
    }

    /// Whether `value` is told from the words of a text. `true`, `main` and `3000` are not.
    fn is_told(value: &str) -> bool {
        let length = value.chars().count();
        let has = |of: fn(char) -> bool| usize::from(value.chars().any(of));
        let kinds = has(char::is_numeric)
            + has(char::is_uppercase)
            + has(|c| c.is_alphabetic() && !c.is_uppercase())
            + has(|c| !c.is_alphanumeric() && !c.is_whitespace());
        length >= Self::LONG || (length >= Self::MIXED && kinds >= 2)
    }

    /// The random pieces of a value of several lines, such as a key or an account's file, which
    /// may be quoted by the line. Its other lines are ordinary words.
    fn pieces(value: &str) -> impl Iterator<Item = &str> {
        let apart = |c: char| c.is_whitespace() || "\"',;:".contains(c);
        let several = value.trim().lines().count() > 1;
        let pieces = value.split(apart).filter(move |_| several);
        pieces.filter(|piece| TokenShape::random(piece, Self::RANDOM))
    }

    /// Whether it stands at the head of `rest`, and not as a part of a longer word.
    fn stands(&self, before: Option<char>, rest: &str) -> bool {
        let Some(after) = rest.strip_prefix(self.value.as_str()) else {
            return false;
        };
        let first = self.value.chars().next();
        let last = self.value.chars().next_back();
        self.anywhere
            || !(Self::one_word(before, first) || Self::one_word(last, after.chars().next()))
    }

    /// Whether both belong to one word. An Arabic letter joined to a Latin word is not of it.
    fn one_word(a: Option<char>, b: Option<char>) -> bool {
        let of_word = |c: char| c.is_alphanumeric() || c == '_';
        let (Some(a), Some(b)) = (a, b) else {
            return false;
        };
        of_word(a) && of_word(b) && a.is_ascii() == b.is_ascii()
    }
}

impl Redactor {
    /// Over each secret's name and value.
    pub fn new(secrets: &[(String, String)]) -> Self {
        let mut values = Vec::new();
        for (name, value) in secrets {
            // A program may print a value of several lines, such as a key, line by line.
            for part in std::iter::once(value.as_str()).chain(value.lines()) {
                let part = part.trim();
                if part.len() >= SHORTEST {
                    values.push((
                        part.as_bytes().to_vec(),
                        format!("[secret {name}]").into_bytes(),
                    ));
                }
            }
        }
        values.sort_by_key(|(value, _)| std::cmp::Reverse(value.len()));
        values.dedup_by(|a, b| a.0 == b.0);
        Self {
            values,
            ..Self::for_text(secrets, &[])
        }
    }

    /// For whole texts only: over the secrets their writer or reader may have been given, by
    /// name, and over the `others` that are long and random. Any other value of the others would
    /// answer a guess: what comes back changed was right.
    pub(crate) fn for_text(given: &[(String, String)], others: &[String]) -> Self {
        let mut kept = Vec::new();
        for (name, value) in given {
            let mark = format!("[secret {name}]");
            let whole = Some(value.trim()).filter(|value| Kept::is_told(value));
            let parts = whole.into_iter().chain(Kept::pieces(value));
            kept.extend(parts.map(|part| Kept::new(part, mark.clone())));
        }
        for value in others {
            let value = value.trim();
            let whole = Some(value).filter(|value| TokenShape::random(value, Kept::RANDOM));
            let parts = whole.into_iter().chain(Kept::pieces(value));
            kept.extend(parts.map(|part| Kept::new(part, UNNAMED.into())));
        }
        // A value saved in both keeps its name: the sort leaves equals as they came.
        kept.sort_by_key(|kept| std::cmp::Reverse(kept.value.len()));
        Self {
            kept,
            ..Self::default()
        }
    }

    /// The part of the stream that is safe to pass on now.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<u8> {
        if self.values.is_empty() {
            return bytes.to_vec();
        }
        self.pending.extend_from_slice(bytes);
        self.take(false)
    }

    /// The rest, once the stream ended.
    pub fn finish(&mut self) -> Vec<u8> {
        self.take(true)
    }

    /// A whole text that is kept, or told to an agent: without the saved values that look like
    /// secrets, and without what has the shape of a secret nobody saved. A stream passes such a
    /// shape, since a person may run a command to read a token it prints. A text that went
    /// through here comes out of it again as it is.
    pub fn text(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let (mut before, mut rest) = (None, text);
        while let Some(next) = rest.chars().next() {
            let (put, length) = if let Some(mark) = self.mark(rest) {
                (mark, mark.len())
            } else if let Some(kept) = self.kept.iter().find(|kept| kept.stands(before, rest)) {
                (kept.mark.as_str(), kept.value.len())
            } else {
                (&rest[..next.len_utf8()], next.len_utf8())
            };
            out.push_str(put);
            before = put.chars().next_back();
            rest = &rest[length..];
        }
        TokenShape::hide(&out)
    }

    /// The mark `rest` begins with, from this redactor or from one before it whose secret may be
    /// gone since.
    fn mark<'a>(&self, rest: &'a str) -> Option<&'a str> {
        for mark in [TOKEN, UNNAMED] {
            if rest.starts_with(mark) {
                return Some(&rest[..mark.len()]);
            }
        }
        let name = rest.strip_prefix("[secret ")?;
        let mark = &rest[..rest.len() - name.len() + name.find(']')? + 1];
        let name = &name[..name.find(']')?];
        let of_name = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
        let known = self.kept.iter().any(|kept| kept.mark == mark);
        (known || (!name.is_empty() && name.chars().all(of_name))).then_some(mark)
    }

    fn take(&mut self, last: bool) -> Vec<u8> {
        let input = std::mem::take(&mut self.pending);
        let mut out = Vec::with_capacity(input.len());
        let mut at = 0;
        while at < input.len() {
            let rest = &input[at..];
            if !last
                && self
                    .values
                    .iter()
                    .any(|(v, _)| v.len() > rest.len() && v.starts_with(rest))
            {
                self.pending = rest.to_vec();
                break;
            }
            // What is hidden already stays as it is, even when a value is a word of the mark.
            if let Some((_, mark)) = self.values.iter().find(|(_, m)| rest.starts_with(m)) {
                out.extend_from_slice(mark);
                at += mark.len();
                continue;
            }
            match self
                .values
                .iter()
                .find(|(value, _)| rest.starts_with(value))
            {
                Some((value, mark)) => {
                    out.extend_from_slice(mark);
                    at += value.len();
                }
                None => {
                    out.push(input[at]);
                    at += 1;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::Redactor;

    fn over(secrets: &[(&str, &str)]) -> Redactor {
        let secrets = secrets.iter().map(|(a, b)| (a.to_string(), b.to_string()));
        Redactor::for_text(&secrets.collect::<Vec<_>>(), &[])
    }

    #[test]
    fn an_ordinary_word_saved_as_a_value_stays_in_a_text() {
        let redactor = over(&[
            ("NODE_ENV", "test"),
            ("PORT", "3000"),
            ("FLAG", "true"),
            ("BRANCH", "main"),
            ("PASSWORD", "sunshine"),
            ("PW", "من"),
            ("RELEASE", "Order123"),
            (
                "ACCOUNT",
                "{\n  \"type\": \"service_account\",\n  \"scopes\": \"read\"\n}",
            ),
        ]);
        for text in [
            "All true: 12 tests in main.rs, on 3000, under the sunshine.",
            "خرج من البيت من غير مفتاح",
            "Order1234 and Order123_handler are names",
            "The file has \"type\": \"service_account\", and \"read\"",
        ] {
            assert_eq!(redactor.text(text), text);
        }
    }

    #[test]
    fn what_looks_like_a_secret_is_replaced_where_it_is_a_whole_word() {
        let random = "a8Kd02mZq9Lw4Xc7Rt5B";
        let account = format!("{{\n  \"type\": \"account\",\n  \"id\": \"{random}\"\n}}");
        let redactor = over(&[
            ("PIN", "Order123"),
            ("PHRASE", "correct-horse-battery"),
            ("ACCOUNT", account.as_str()),
        ]);
        let inside = format!("key_{random}x");
        for (text, kept) in [
            (
                "كلمته Order123، وبOrder123",
                "كلمته [secret PIN]، وب[secret PIN]",
            ),
            ("(correct-horse-battery)", "([secret PHRASE])"),
            (inside.as_str(), "key_[secret ACCOUNT]x"),
        ] {
            assert_eq!(redactor.text(text), kept);
        }
    }

    #[test]
    fn a_text_hidden_once_comes_out_as_it_is() {
        let github = format!("ghp_{}", "0123456789abcdefghijklmnopqrstuvwxyz");
        let redactor = over(&[("KEY", "ORDER_KEY"), ("other", "hidden token")]);
        let once = redactor.text(&format!("{github} [secret ORDER_KEY] ORDER_KEY"));
        assert_eq!(once, "[hidden token] [secret ORDER_KEY] [secret KEY]");
        assert_eq!(redactor.text(&once), once);
    }

    #[test]
    fn another_scopes_value_goes_only_when_nobody_could_guess_it() {
        let random = "a8Kd02mZq9Lw4Xc7Rt5B";
        let others = [
            "4821",
            "Passw0rd",
            "orders-service-production-2026",
            "MyCompanyProductionDb01",
            random,
        ];
        let redactor = Redactor::for_text(&[], &others.map(String::from));
        let kept = "4821 Passw0rd orders-service-production-2026 MyCompanyProductionDb01";
        let text = redactor.text(&format!("{kept} {random}"));
        assert_eq!(text, format!("{kept} [hidden secret]"));
        assert_eq!(redactor.text(&text), text);
    }

    #[test]
    fn a_secret_never_passes_whole_or_split_across_reads() {
        let secrets = [
            ("KEY".to_string(), "sk-live-12345".to_string()),
            ("PEM".to_string(), "BEGIN one\nmiddle\nEND one".to_string()),
        ];
        let text = "a sk-live-12345 b sk-live-9 \nmiddle\n sk-li";
        for size in 1..text.len() {
            let mut redactor = Redactor::new(&secrets);
            let mut out = Vec::new();
            for piece in text.as_bytes().chunks(size) {
                out.extend(redactor.push(piece));
            }
            out.extend(redactor.finish());
            assert_eq!(
                String::from_utf8(out).unwrap(),
                "a [secret KEY] b sk-live-9 \n[secret PEM]\n sk-li",
                "read in pieces of {size}"
            );
        }
    }
}
