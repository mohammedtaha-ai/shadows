//! One job: telling a secret nobody saved here by its shape.
//!
//! It knows the tokens whose makers gave them a mark to be known by, signed web tokens, private
//! keys, what follows `Bearer`, and a password inside an address. A password that is an ordinary
//! word has no shape, and passes.

const MARK: &str = "[hidden token]";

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
            let word = before.is_none_or(|c: char| !Self::of_token(c));
            match Self::at(rest, word) {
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

    /// The secret `rest` begins with. `word` says that `rest` is not the middle of a word.
    fn at(rest: &str, word: bool) -> Option<Found> {
        if let Some(address) = rest.strip_prefix("://") {
            return Self::password(address).map(|(stays, hidden)| (stays + 3, hidden));
        }
        if !word {
            return None;
        }
        if rest.starts_with("-----BEGIN ") {
            return Self::private_key(rest);
        }
        if let Some(value) = rest.strip_prefix("Bearer ") {
            let length = Self::run(value, |c| Self::of_token(c) || ".~+/=".contains(c));
            let long = length >= 20 && Self::mixed(&value[..length]);
            return long.then_some(("Bearer ".len(), length));
        }
        if rest.starts_with("eyJ") {
            return Self::signed(rest);
        }
        let (mark, least) = MARKED.iter().find(|(mark, _)| rest.starts_with(mark))?;
        let dotted = mark.ends_with('.');
        let tail = &rest[mark.len()..];
        let length = Self::run(tail, |c| Self::of_token(c) || (dotted && c == '.'));
        (length >= *least && Self::mixed(&tail[..length])).then_some((0, mark.len() + length))
    }

    /// A signed web token: a header, a body and a signature with a dot between them.
    fn signed(rest: &str) -> Option<Found> {
        let length = Self::run(rest, |c| Self::of_token(c) || c == '.');
        let token = rest[..length].trim_end_matches('.');
        let parts: Vec<&str> = token.split('.').collect();
        let whole = parts.len() == 3 && parts.iter().all(|part| part.len() >= 10);
        whole.then_some((0, token.len()))
    }

    /// A private key from its first line to its last, or to the end of a text that was cut.
    fn private_key(rest: &str) -> Option<Found> {
        const END: &str = "-----END ";
        let head = rest.lines().next()?;
        if !head.contains("PRIVATE KEY-----") {
            return None;
        }
        let Some(end) = rest.find(END) else {
            return Some((0, rest.len()));
        };
        let after = &rest[end + END.len()..];
        let close = after.find("-----").map_or(after.len(), |at| at + 5);
        Some((0, end + END.len() + close))
    }

    /// `name:password@` at the head of an address.
    fn password(address: &str) -> Option<Found> {
        let end = address.find(|c: char| c == '/' || c.is_whitespace() || "\"'`<>".contains(c));
        let place = &address[..end.unwrap_or(address.len())];
        let (person, _) = place.rsplit_once('@')?;
        let (name, password) = person.split_once(':')?;
        (!password.is_empty()).then_some((name.len() + 1, password.len()))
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
        let key = joined(
            "-----BEGIN RSA ",
            "PRIVATE KEY-----\nabc\n-----END RSA PRIVATE KEY-----",
        );
        for (text, kept) in [
            (format!("كلمته {api}، انتهى"), "كلمته [hidden token]، انتهى"),
            (format!("KEY={github}\nnext"), "KEY=[hidden token]\nnext"),
            (format!("a {signed}. b"), "a [hidden token]. b"),
            (format!("a\n{key}\nb"), "a\n[hidden token]\nb"),
            (
                "Authorization: Bearer abcdefghij0123456789+/=".into(),
                "Authorization: Bearer [hidden token]",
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
    fn ordinary_words_of_a_report_stay() {
        let text = "Commit 0123456789abcdef0123456789abcdef01234567 in task-runner-configuration-1. \
            See https://example.invalid/a:b@c, sk-learn and the sk-first-second-third-fourth-fifth \
            branch. Bearer tokens are refused. -----BEGIN CERTIFICATE-----";
        assert_eq!(TokenShape::hide(text), text);
    }
}
