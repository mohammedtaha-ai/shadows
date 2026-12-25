//! One job: what one changed line touches that the name of its file does not say.
//!
//! Only what the code does counts. Words a person reads (a comment, text in quotes, the text of a
//! page) and the names a file imports are left out, so a new greeting beside a sign-in button
//! stays a change of words.
use std::collections::BTreeSet;

use crate::tier::{ACCESS, MONEY, PathNames, TierRule};

/// Names of `ACCESS` that code says about other things: `crypto.randomUUID()` makes a key.
const NOT_IN_CODE: &[&str] = &["crypto", "security"];
/// What a check of a person's rights is called in code, and no file is named after.
const ONLY_IN_CODE: &[&str] = &["admin", "csrf", "forbidden", "superuser", "unauthorized"];

/// How the keys of common services begin, with the shortest one.
const KEYS: &[(&str, usize)] = &[
    ("AIza", 35),
    ("AKIA", 20),
    ("ghp_", 36),
    ("gho_", 36),
    ("github_pat_", 40),
    ("glpat-", 20),
    ("rk_live_", 24),
    ("sk-ant-", 30),
    ("sk-proj-", 30),
    ("sk_live_", 24),
    ("xoxb-", 24),
    ("xoxp-", 24),
];

const NAMES_A_SECRET: &[&str] = &[
    "accesskey",
    "apikey",
    "password",
    "privatekey",
    "secret",
    "token",
];

pub(crate) struct ChangedLine;

impl ChangedLine {
    /// The rule the code of `line` falls under.
    pub(crate) fn touches(line: &str) -> Option<TierRule> {
        let line = line.trim();
        if Self::only_said(line) {
            return None;
        }
        if Self::changes_stored_data(line) {
            return Some(TierRule::StoredData);
        }
        let code = Self::code(line);
        // A line of a page's text holds none of these.
        if !code.contains(['(', ')', '[', ']', '{', '}', '=', ';', '@']) {
            return None;
        }
        let names = Self::names(&code);
        let said = |word: &&str| names.contains(*word);
        let access = ACCESS.iter().filter(|word| !NOT_IN_CODE.contains(word));
        if access.chain(ONLY_IN_CODE).any(said) {
            return Some(TierRule::Access);
        }
        MONEY.iter().any(said).then_some(TierRule::Money)
    }

    /// Whether a secret itself is written in `line`, wherever it stands.
    pub(crate) fn holds_secret(line: &str) -> bool {
        if line.contains("-----BEGIN") && line.contains("PRIVATE KEY") {
            return true;
        }
        let of_a_key = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
        let known = |word: &str| {
            (KEYS.iter()).any(|(begins, least)| word.starts_with(begins) && word.len() >= *least)
        };
        line.split(|c| !of_a_key(c)).any(known) || Self::gives_a_secret(line)
    }

    /// `API_KEY = "…"`: a name that says secret, with a value that looks made by a machine.
    fn gives_a_secret(line: &str) -> bool {
        let Some((name, value)) = line.split_once(['=', ':']) else {
            return false;
        };
        let names = Self::names(name);
        if !NAMES_A_SECRET.iter().any(|word| names.contains(*word)) {
            return false;
        }
        let around = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | ',' | ';');
        let value = value.trim_matches(around);
        let made = |c: char| c.is_ascii_alphanumeric() || "_-+/=.".contains(c);
        let lower = value.to_lowercase();
        value.len() >= 16
            && value.chars().all(made)
            && value.contains(|c: char| c.is_ascii_digit())
            && value.contains(|c: char| c.is_ascii_alphabetic())
            && !["your", "example", "xxxx", "changeme"]
                .iter()
                .any(|stand_in| lower.contains(stand_in))
    }

    /// A comment, or a line that only brings names in.
    fn only_said(line: &str) -> bool {
        const COMMENTS: &[&str] = &["//", "/*", "* ", "*/", "<!--", "-- ", "# "];
        const IMPORTS: &[&str] = &[
            "import ", "from ", "use ", "pub use ", "using ", "include ", "#include", "require ",
            "require(", "package ", "mod ", "pub mod ",
        ];
        (COMMENTS.iter().chain(IMPORTS)).any(|begins| line.starts_with(begins))
            || line.contains("= require(")
    }

    fn changes_stored_data(line: &str) -> bool {
        // `DROP TABLE` in a query and `dropTable()` of a library are the same two words. A cart
        // has "Delete from" as well, so that one counts only as SQL writes it.
        line.contains("DELETE FROM")
            || PathNames::words_in(line).windows(2).any(|pair| {
                matches!(pair[0].as_str(), "drop" | "alter" | "truncate")
                    && matches!(pair[1].as_str(), "table" | "column" | "database" | "schema")
            })
    }

    /// `line` without its texts: what stands in quotes, between two tags, and after a comment
    /// begins.
    fn code(line: &str) -> String {
        let page = line.contains("</");
        let mut code = String::with_capacity(line.len());
        let mut rest = line;
        while let Some(letter) = rest.chars().next() {
            if rest.starts_with("//") || rest.starts_with("# ") {
                break;
            }
            let after = &rest[letter.len_utf8()..];
            // The one in `don't` opens nothing.
            let opens = matches!(letter, '"' | '`')
                || letter == '\'' && !code.ends_with(char::is_alphanumeric);
            if opens && let Some(end) = Self::closed_by(after, letter) {
                code.push(' ');
                rest = &after[end + letter.len_utf8()..];
                continue;
            }
            // An arrow's `>` closes no tag.
            if page
                && letter == '>'
                && !code.ends_with('=')
                && let Some(end) = after.find('<')
            {
                code.push('>');
                rest = &after[end..];
                continue;
            }
            code.push(letter);
            rest = after;
        }
        code
    }

    /// Where `quote` closes the text `after` begins with.
    fn closed_by(after: &str, quote: char) -> Option<usize> {
        let mut escaped = false;
        after.char_indices().find_map(|(at, letter)| {
            if escaped {
                escaped = false;
                return None;
            }
            escaped = letter == '\\';
            (letter == quote).then_some(at)
        })
    }

    /// The words of every name in `code`: `signIn` is `sign`, `in` and `signin`.
    fn names(code: &str) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for name in code.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            let words = PathNames::words_in(name);
            names.extend(words.windows(2).map(|pair| pair.concat()));
            names.extend(words);
        }
        names
    }
}

#[cfg(test)]
mod tests {
    use super::{ChangedLine, TierRule};

    #[test]
    fn a_line_touches_what_its_code_does_and_not_what_a_person_reads_in_it() {
        use TierRule::*;
        for (line, touches) in [
            (
                "if (!user.hasPermission('orders.write')) return",
                Some(Access),
            ),
            ("  if (!req.user.isAdmin) throw new Error()", Some(Access)),
            ("app.post('/orders', requireAuth, add)", Some(Access)),
            ("@login_required", Some(Access)),
            (
                "<button onClick={() => signIn(user)}>Go</button>",
                Some(Access),
            ),
            ("total = refund(order)", Some(Money)),
            ("await db.query(`DROP TABLE orders`)", Some(StoredData)),
            ("table.dropColumn('email')", Some(StoredData)),
            ("run(\"DELETE FROM orders WHERE id = ?\")", Some(StoredData)),
            // The words of a page, a comment, an import and a link.
            (
                "<button type=\"submit\">Login to your account</button>",
                None,
            ),
            ("  Login to see your payment", None),
            ("// the login and the payment are checked before", None),
            ("import { requireAuth } from './auth'", None),
            ("const auth = require('./auth')", None),
            ("<a href=\"/login\">Welcome</a>", None),
            ("say('Your password was changed'); // auth", None),
            ("remove: 'Delete from cart',", None),
            ("let key = crypto.randomUUID()", None),
            ("total = price * count", None),
        ] {
            assert_eq!(ChangedLine::touches(line), touches, "{line}");
        }
    }

    #[test]
    fn a_secret_is_known_by_its_shape_or_by_its_name() {
        // Put together here, so that no line of this file looks like one.
        let made = "a1b2c3d4".repeat(5);
        for line in [
            format!("key: ghp_{made}"),
            format!("const API_KEY = \"{made}\";"),
            format!("DB_PASSWORD={made}"),
            format!("-----BEGIN {} KEY-----", "RSA PRIVATE"),
        ] {
            assert!(ChangedLine::holds_secret(&line), "{line}");
        }
        for line in [
            "Set your password before you start.",
            "API_KEY=your_api_key_goes_here_1",
            "const token = await signIn(user, password2)",
            "password: process.env.DB_PASSWORD",
            "id = \"a1b2c3d4a1b2c3d4a1b2c3d4\"",
        ] {
            assert!(!ChangedLine::holds_secret(line), "{line}");
        }
    }
}
