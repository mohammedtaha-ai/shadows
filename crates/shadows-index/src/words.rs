//! One job: the words an identifier or a path is made of, so that `sendReport`,
//! `send_report` and `SendReport` are all found by "report" with "send".

/// Splits names and questions into lower-case words.
pub struct Words;

/// Words of a question that say nothing about where a thing is.
const EMPTY: &[&str] = &[
    "a",
    "an",
    "and",
    "are",
    "at",
    "be",
    "by",
    "can",
    "class",
    "code",
    "defined",
    "do",
    "does",
    "done",
    "find",
    "for",
    "from",
    "function",
    "functions",
    "handled",
    "handles",
    "happen",
    "happens",
    "how",
    "i",
    "implemented",
    "in",
    "into",
    "is",
    "it",
    "its",
    "method",
    "of",
    "on",
    "or",
    "our",
    "that",
    "the",
    "their",
    "this",
    "to",
    "we",
    "what",
    "when",
    "where",
    "which",
    "who",
    "with",
];

/// Words one project writes for what another calls by a neighbour's name. Each row
/// is one meaning a person asks for and code names in several ways.
const SAME: &[&[&str]] = &[
    &["login", "signin", "auth", "authenticate", "session"],
    &["logout", "signout"],
    &["signup", "register", "registration"],
    &["send", "deliver", "dispatch", "notify"],
    &["mail", "email", "smtp"],
    &["delete", "remove", "destroy"],
    &["create", "add", "insert", "new"],
    &["edit", "update", "change", "modify"],
    &["search", "find", "lookup", "query", "filter"],
    &["image", "picture", "photo", "avatar"],
    &[
        "settings",
        "preferences",
        "config",
        "configuration",
        "options",
    ],
    &["color", "colour", "theme", "palette"],
    &["payment", "pay", "checkout", "billing", "invoice"],
    &["upload", "attach", "attachment"],
    &["permission", "role", "access", "policy"],
    &["user", "account", "member", "profile"],
    &["home", "dashboard", "landing"],
    &["menu", "nav", "navigation", "sidebar"],
    &["popup", "modal", "dialog"],
];

impl Words {
    /// The other words code may use for `word`, for a question its own words do not
    /// answer.
    pub fn same_as(word: &str) -> &'static [&'static str] {
        SAME.iter()
            .find(|row| row.contains(&word))
            .copied()
            .unwrap_or_default()
    }

    /// `HTTPServer2.sendReport` is `http server2 send report`.
    pub fn of(text: &str) -> Vec<String> {
        let mut words = Vec::new();
        for run in text.split(|c: char| !c.is_alphanumeric()) {
            let chars: Vec<char> = run.chars().collect();
            let mut word = String::new();
            for (i, &c) in chars.iter().enumerate() {
                let before = i.checked_sub(1).map(|b| chars[b]);
                let starts = c.is_uppercase()
                    && (before.is_some_and(|b| !b.is_uppercase())
                        || chars.get(i + 1).is_some_and(|n| n.is_lowercase()) && before.is_some());
                if starts && !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                word.extend(c.to_lowercase());
            }
            if !word.is_empty() {
                words.push(word);
            }
        }
        words
    }

    /// The text a name is searched by: its words, each pair of neighbours joined
    /// (`log in` is also `login`), and the whole name joined.
    pub fn searchable(name: &str) -> String {
        let words = Self::of(name);
        let mut out = words.clone();
        if words.len() > 1 {
            out.extend(words.windows(2).map(|pair| pair.concat()));
        }
        if words.len() > 2 {
            out.push(words.concat());
        }
        out.join(" ")
    }

    /// A question's words that matter, each once; all of them when none does.
    pub fn asked(question: &str) -> Vec<String> {
        let all = Self::of(question);
        let mut asked: Vec<String> = Vec::new();
        for word in &all {
            if !EMPTY.contains(&word.as_str()) && !asked.contains(word) {
                asked.push(word.clone());
            }
        }
        if asked.is_empty() { all } else { asked }
    }
}
