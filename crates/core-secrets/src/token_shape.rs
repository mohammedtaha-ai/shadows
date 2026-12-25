//! One job: telling a secret nobody saved here by its shape.
//!
//! It knows the tokens whose makers gave them a mark to be known by, signed web tokens, private
//! keys, the address of a Slack hook, what follows `Bearer`, and a password inside an address. A
//! password that is an ordinary word has no shape, and passes.

pub(crate) const MARK: &str = "[hidden token]";

/// What a maker's tokens begin with, and the least that follows in one. Longer beginnings stand
/// before the shorter ones they contain.
const MARKED: &[(&str, usize)] = &[
    ("github_pat_", 30),
    ("ghp_", 30),
    ("gho_", 30),
    ("ghu_", 30),
    ("ghs_", 30),
    ("ghr_", 30),
    ("glpat-", 18),
    ("sk_live_", 16),
    ("sk_test_", 16),
    ("rk_live_", 16),
    ("rk_test_", 16),
    ("whsec_", 20),
    ("sk-", 20),
    ("xoxb-", 16),
    ("xoxp-", 16),
    ("xoxa-", 16),
    ("xoxr-", 16),
    ("xoxs-", 16),
    ("xapp-", 16),
    ("AKIA", 16),
    ("ASIA", 16),
    ("AIza", 30),
    ("ya29.", 20),
    ("npm_", 30),
    ("pypi-", 30),
    ("hf_", 30),
    ("shpat_", 30),
    ("dop_v1_", 40),
    ("SG.", 30),
];

/// The part of a text that stays and, after it, the part to hide: both in bytes.
type Found = (usize, usize);

pub(crate) struct TokenShape;

impl TokenShape {
    /// `text` with each secret's place taken by a mark.
    pub(crate) fn hide(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut before = None;
        let mut rest = text;
        while let Some(next) = rest.chars().next() {
            match Self::at(rest, before) {
                Some((stays, hidden)) => {
                    out.push_str(&rest[..stays]);
                    out.push_str(MARK);
                    before = rest[..stays + hidden].chars().next_back();
                    rest = &rest[stays + hidden..];
                }
                None => {
                    out.push(next);
                    before = Some(next);
                    rest = &rest[next.len_utf8()..];
                }
            }
        }
        out
    }

    /// Whether `value` holds `least` letters and digits or more, in no order a person would
    /// write: its kinds of characters change again and again. A long name made of words, with a
    /// year or a number in it, does not, nor does one written in capitals and small letters.
    pub(crate) fn random(value: &str, least: usize) -> bool {
        if !value.is_ascii() || value.contains(char::is_whitespace) {
            return false;
        }
        let bytes = value.bytes().filter(u8::is_ascii_alphanumeric);
        let plain: Vec<u8> = bytes.collect();
        let changes = plain.windows(2).filter(|pair| {
            let (a, b) = (pair[0], pair[1]);
            a.is_ascii_digit() != b.is_ascii_digit()
                || (a.is_ascii_lowercase() && b.is_ascii_uppercase())
        });
        let digits = plain.iter().any(u8::is_ascii_digit);
        plain.len() >= least && digits && changes.count() * 4 >= plain.len()
    }

    /// The secret `rest` begins with, after the character `before`.
    fn at(rest: &str, before: Option<char>) -> Option<Found> {
        if let Some(address) = rest.strip_prefix("://") {
            return Self::password(address).map(|(stays, hidden)| (stays + 3, hidden));
        }
        // `TOKEN_ghp_…` holds a token after its name.
        if before.is_some_and(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        if rest.starts_with("-----BEGIN ") {
            return Self::private_key(rest).map(|hidden| (0, hidden));
        }
        const BEARER: &str = "Bearer ";
        let named = rest.get(..BEARER.len());
        if named.is_some_and(|name| name.eq_ignore_ascii_case(BEARER)) {
            let value = &rest[BEARER.len()..];
            let length = Self::run(value, |c| Self::of_token(c) || ".~+/=".contains(c));
            let long = length >= 20 && Self::mixed(&value[..length]);
            return long.then_some((BEARER.len(), length));
        }
        const SLACK: &str = "hooks.slack.com/services/";
        if let Some(path) = rest.strip_prefix(SLACK) {
            let length = Self::run(path, |c| c.is_ascii_alphanumeric() || c == '/');
            return (length >= 20).then_some((SLACK.len(), length));
        }
        if rest.starts_with("eyJ") {
            return Self::signed(rest);
        }
        let (mark, least) = MARKED.iter().find(|(mark, _)| rest.starts_with(mark))?;
        let dotted = mark.ends_with('.');
        let tail = &rest[mark.len()..];
        let length = Self::run(tail, |c| Self::of_token(c) || (dotted && c == '.'));
        let long = length >= *least && Self::generated(&tail[..length]);
        long.then_some((0, mark.len() + length))
    }

    /// A signed web token: a header, a body and a signature with a dot between them.
    fn signed(rest: &str) -> Option<Found> {
        let length = Self::run(rest, |c| Self::of_token(c) || c == '.');
        let token = rest[..length].trim_end_matches('.');
        let parts: Vec<&str> = token.split('.').collect();
        let whole = parts.len() == 3 && parts.iter().all(|part| part.len() >= 10);
        whole.then_some((0, token.len()))
    }

    /// How much of `rest` is a private key: its first line with the lines of key that follow it,
    /// to its last line when that is there. `None` for a text that only names the first line.
    fn private_key(rest: &str) -> Option<usize> {
        const BEGIN: &str = "-----BEGIN ";
        const END: &str = "-----END ";
        let name = &rest[BEGIN.len()..];
        let name = &name[..name.find("-----")?];
        if !name.contains("PRIVATE KEY") || name.contains('\n') || name.len() > 40 {
            return None;
        }
        let mut at = BEGIN.len() + name.len() + "-----".len();
        // Where what is a key without doubt ends, and whether anything stood on a line before it.
        let (mut known, mut any) = (None, false);
        loop {
            let (gap, new_line) = Self::gap(&rest[at..]);
            at += gap;
            let piece = &rest[at..];
            if let Some(last) = piece.strip_prefix(END) {
                let close = last.find("-----").filter(|at| *at <= 40);
                let end = at + END.len() + close.map_or(0, |at| at + "-----".len());
                return (known.is_some() || any).then_some(end);
            }
            // `Proc-Type: 4,ENCRYPTED`, before the lines of an old key.
            let head = Self::run(piece, |c| c.is_ascii_alphabetic() || c == '-');
            if new_line && head > 0 && piece[head..].starts_with(": ") {
                at += Self::run(piece, |c| c != '\n' && c != '\\');
                continue;
            }
            let length = Self::run(piece, |c| c.is_ascii_alphanumeric() || "+/=".contains(c));
            let after = &piece[length..];
            let (space, line_ends) = Self::gap(after);
            let closed = after.is_empty() || after.starts_with(['"', '\'']);
            if length == 0 || (space == 0 && !closed) {
                return known;
            }
            let piece = &piece[..length];
            at += length;
            // The last line of a key is a short one, with nothing beside it.
            let last = after[space..].starts_with(END);
            let mixed = piece.contains('=') || Self::mixed(piece);
            let tail = known.is_some() && (last || (mixed && (line_ends || closed)));
            if length >= 40 || Self::random(piece, 16) || tail {
                known = Some(at);
            } else if known.is_some() || !new_line {
                return known;
            }
            any = true;
        }
    }

    /// How many bytes at the head of `text` part two lines of a key, and whether a line ends in
    /// them. A key kept in a file of settings has its line ends written as `\n`.
    fn gap(text: &str) -> (usize, bool) {
        let (mut length, mut new_line) = (0, false);
        loop {
            let rest = &text[length..];
            if let Some(end) = ["\\n", "\\r", "\n"]
                .iter()
                .find(|end| rest.starts_with(**end))
            {
                (length, new_line) = (length + end.len(), true);
            } else if rest.starts_with([' ', '\t', '\r']) {
                length += 1;
            } else {
                return (length, new_line);
            }
        }
    }

    /// `name:password@` at the head of an address. A name that stands for the password is none.
    fn password(address: &str) -> Option<Found> {
        let end = address.find(|c: char| c == '/' || c.is_whitespace() || "\"'`<>".contains(c));
        let place = &address[..end.unwrap_or(address.len())];
        let (person, _) = place.rsplit_once('@')?;
        let (name, password) = person.split_once(':')?;
        let stands_for = password.starts_with(['$', '{']) || password == "password";
        (!password.is_empty() && !stands_for).then_some((name.len() + 1, password.len()))
    }

    /// Whether a machine made what follows a maker's mark: one part of it is long and mixed, or
    /// the whole is random. `sk-refactor-orders-table-2026` is a branch.
    fn generated(tail: &str) -> bool {
        let letters = |part: &str| part.bytes().any(|b| b.is_ascii_alphabetic());
        let long = |part: &str| part.len() >= 12 && Self::mixed(part) && letters(part);
        tail.split(['-', '_', '.']).any(long) || Self::random(tail, 16)
    }

    /// How many bytes of `text` from its beginning are made of `of`.
    fn run(text: &str, of: impl Fn(char) -> bool) -> usize {
        text.find(|c| !of(c)).unwrap_or(text.len())
    }

    /// A generated value holds digits; a long name written with dashes does not.
    fn mixed(value: &str) -> bool {
        value.bytes().any(|b| b.is_ascii_digit())
    }

    fn of_token(c: char) -> bool {
        c.is_ascii_alphanumeric() || c == '_' || c == '-'
    }
}

#[cfg(test)]
mod tests {
    use super::TokenShape;

    /// Written in two pieces, so that no scanner takes this file for a leak.
    fn joined(mark: &str, rest: &str) -> String {
        format!("{mark}{rest}")
    }

    #[test]
    fn what_has_the_shape_of_a_secret_is_hidden_where_it_stands() {
        let api = joined("sk-", "synthetic-0123456789abcdef");
        let github = joined("ghp_", "0123456789abcdefghijklmnopqrstuvwxyz");
        let signed = joined("eyJ", "hbGciOiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl");
        let slack = joined("hooks.slack.com/", "services/T00000000/B00000000/abcdefgh");
        for (text, kept) in [
            (format!("كلمته {api}، انتهى"), "كلمته [hidden token]، انتهى"),
            (format!("KEY={github}\nnext"), "KEY=[hidden token]\nnext"),
            (format!("TOKEN_{github}"), "TOKEN_[hidden token]"),
            (format!("a {signed}. b"), "a [hidden token]. b"),
            (
                format!("https://{slack}."),
                "https://hooks.slack.com/services/[hidden token].",
            ),
            (
                "authorization: bearer abcdefghij0123456789+/=".into(),
                "authorization: bearer [hidden token]",
            ),
            (
                "postgres://app:s3cret@db:5432/main".into(),
                "postgres://app:[hidden token]@db:5432/main",
            ),
        ] {
            assert_eq!(TokenShape::hide(&text), kept);
        }
    }

    #[test]
    fn a_private_key_goes_with_its_own_lines_only() {
        let head = joined("-----BEGIN RSA ", "PRIVATE KEY-----");
        let last = joined("-----END RSA ", "PRIVATE KEY-----");
        let line = "MIIEpAIBAAKCAQEA7n3k2Yt5";
        let old = "Proc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,0A1B\n\n";
        for (text, kept) in [
            (format!("a\n{head}\nabc\n{last}\nb"), "a\n[hidden token]\nb"),
            (format!("{head}\n{old}{line}\n{last} b"), "[hidden token] b"),
            // Cut before its last line.
            (
                format!("key: {head}\n{line}\nq8w=\n12 tests ran. Do not deploy."),
                "key: [hidden token]\n12 tests ran. Do not deploy.",
            ),
            (
                format!("\"{head}\\n{line}\\n\", b"),
                "\"[hidden token]\\n\", b",
            ),
        ] {
            assert_eq!(TokenShape::hide(&text), kept);
        }
        for text in [
            format!("Refuse a file that holds {head} anywhere. Never delete the original."),
            format!("The check for `{head}` is in upload.rs.\nThe migration was NOT run."),
            format!("What stands between {head} and {last} is refused."),
        ] {
            assert_eq!(TokenShape::hide(&text), text);
        }
    }

    #[test]
    fn ordinary_words_of_a_report_stay() {
        let text = "Commit 0123456789abcdef0123456789abcdef01234567 in task-runner-configuration-1. \
            See https://example.invalid/a:b@c, sk-learn, the sk-first-second-third-fourth-fifth \
            and sk-refactor-orders-table-2026 branches, npm_config_registry_for_the_build_agent2 \
            and postgres://user:password@localhost/db. Bearer tokens are refused. \
            -----BEGIN CERTIFICATE-----";
        assert_eq!(TokenShape::hide(text), text);
    }
}
