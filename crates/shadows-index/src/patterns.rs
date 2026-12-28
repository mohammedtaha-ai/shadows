//! One job: the declarations of languages with no grammar here. Each is a
//! keyword and a name, which a pattern finds in every dialect; SQL's grammars
//! each know one dialect and lose the rest of a file at the first surprise.

use regex::Regex;

use crate::Symbol;
use crate::outline;

type Rows = &'static [(&'static str, &'static str)];

pub(crate) const SQL: Rows = &[
    (
        "table",
        concat!(
            r#"(?im)^\s*create\s+(?:(?:global|local|temp|temporary|unlogged|virtual)"#,
            r#"\s+)*table\s+(?:if\s+not\s+exists\s+)?(?:[\w"`\[\]]+\.)*["`\[]?(?P<name>\w+)"#,
        ),
    ),
    (
        "view",
        concat!(
            r#"(?im)^\s*create\s+(?:or\s+replace\s+)?(?:(?:temp|temporary|materialized)"#,
            r#"\s+)*view\s+(?:if\s+not\s+exists\s+)?(?:[\w"`\[\]]+\.)*["`\[]?(?P<name>\w+)"#,
        ),
    ),
    (
        "function",
        concat!(
            r#"(?im)^\s*create\s+(?:or\s+(?:replace|alter)\s+)?(?:definer\s*=\s*\S+"#,
            r#"\s+)?(?:function|procedure|proc)\s+(?:if\s+not\s+exists"#,
            r#"\s+)?(?:[\w"`\[\]]+\.)*["`\[]?(?P<name>\w+)"#,
        ),
    ),
    (
        "trigger",
        concat!(
            r#"(?im)^\s*create\s+(?:or\s+replace\s+)?trigger\s+(?:if\s+not\s+exists"#,
            r#"\s+)?(?:[\w"`\[\]]+\.)*["`\[]?(?P<name>\w+)"#,
        ),
    ),
    (
        "type",
        r#"(?im)^\s*create\s+type\s+(?:[\w"`\[\]]+\.)*["`\[]?(?P<name>\w+)"#,
    ),
    (
        "column",
        concat!(
            r#"(?im)^\s*alter\s+table\s+(?:only\s+)?(?:if\s+exists"#,
            r#"\s+)?(?:[\w"`\[\]]+\.)*["`\[]?(?P<parent>\w+)["`\]]?\s+add\s+(?:column"#,
            r#"\s+)?(?:if\s+not\s+exists\s+)?["`\[]?(?P<name>\w+)["`\]]?\s+\w"#,
        ),
    ),
];
pub(crate) const PRISMA: Rows = &[
    ("table", r"(?m)^\s*model\s+(?P<name>\w+)\s*\{"),
    ("enum", r"(?m)^\s*enum\s+(?P<name>\w+)\s*\{"),
];
pub(crate) const GRAPHQL: Rows = &[
    (
        "type",
        r"(?m)^(?:extend\s+)?(?:type|input|interface|union|scalar)\s+(?P<name>\w+)",
    ),
    ("enum", r"(?m)^enum\s+(?P<name>\w+)"),
    (
        "query",
        r"(?m)^(?:query|mutation|subscription|fragment)\s+(?P<name>\w+)",
    ),
];
pub(crate) const PROTO: Rows = &[
    ("message", r"(?m)^\s*message\s+(?P<name>\w+)"),
    ("enum", r"(?m)^\s*enum\s+(?P<name>\w+)"),
    ("interface", r"(?m)^\s*service\s+(?P<name>\w+)"),
    ("method", r"(?m)^\s*rpc\s+(?P<name>\w+)"),
];
pub(crate) const SHELL: Rows = &[
    (
        "function",
        r"(?m)^\s*(?:function\s+)?(?P<name>[\w-]+)\s*\(\)\s*\{?",
    ),
    ("function", r"(?m)^\s*function\s+(?P<name>[\w-]+)\s*\{"),
];
pub(crate) const POWERSHELL: Rows = &[("function", r"(?im)^\s*function\s+(?P<name>[\w-]+)")];
pub(crate) const ELIXIR: Rows = &[
    ("module", r"(?m)^\s*defmodule\s+(?P<name>[\w.]+)"),
    (
        "function",
        r"(?m)^\s*(?:def|defp|defmacro)\s+(?P<name>\w+[?!]?)",
    ),
];
pub(crate) const LUA: Rows = &[
    (
        "function",
        r"(?m)^\s*(?:local\s+)?function\s+(?P<name>[\w.:]+)",
    ),
    (
        "function",
        r"(?m)^\s*(?:local\s+)?(?P<name>[\w.]+)\s*=\s*function\b",
    ),
];
pub(crate) const SCALA: Rows = &[
    (
        "class",
        concat!(
            r"(?m)^\s*(?:(?:final|sealed|abstract|private|implicit|case)",
            r"\s+)*(?:class|object)\s+(?P<name>\w+)",
        ),
    ),
    (
        "trait",
        r"(?m)^\s*(?:(?:sealed|private)\s+)*trait\s+(?P<name>\w+)",
    ),
    (
        "function",
        r"(?m)^\s*(?:(?:override|private|protected|final|implicit|inline)\s+)*def\s+(?P<name>\w+)",
    ),
];
pub(crate) const TERRAFORM: Rows = &[
    (
        "resource",
        r#"(?m)^(?:resource|data)\s+"(?P<parent>[\w-]+)"\s+"(?P<name>[\w-]+)""#,
    ),
    (
        "variable",
        r#"(?m)^(?:variable|output|module)\s+"(?P<name>[\w-]+)""#,
    ),
];
pub(crate) const SCSS: Rows = &[
    ("variable", r"(?m)^\s*(?P<name>(?:\$|--|@)[\w-]+)\s*:"),
    (
        "function",
        r"(?m)^\s*@(?:mixin|function)\s+(?P<name>[\w-]+)",
    ),
    ("class", r"(?m)^\.(?P<name>[\w-]+)\s*[{,]"),
    ("keyframes", r"(?m)^\s*@keyframes\s+(?P<name>[\w-]+)"),
];

/// One language's rows, compiled once.
pub(crate) struct Patterns(Vec<(&'static str, Regex)>);

impl Patterns {
    pub(crate) fn new(rows: Rows) -> Self {
        Self(
            rows.iter()
                .filter_map(|(kind, pattern)| Some((*kind, Regex::new(pattern).ok()?)))
                .collect(),
        )
    }

    /// Every declaration, in file order, each name once per kind.
    pub(crate) fn symbols(&self, text: &str) -> Vec<Symbol> {
        let lines: Vec<&str> = text.lines().collect();
        let mut symbols: Vec<Symbol> = Vec::new();
        for (kind, pattern) in &self.0 {
            for found in pattern.captures_iter(text) {
                let Some(name) = found.name("name") else {
                    continue;
                };
                let row = text[..name.start()].matches('\n').count();
                let parent = found.name("parent").map(|p| p.as_str().to_string());
                let again = symbols
                    .iter()
                    .any(|s| s.name == name.as_str() && s.kind == *kind && s.parent == parent);
                if again {
                    continue;
                }
                let start = found.get(0).map_or(name.start(), |m| {
                    m.start() + (m.as_str().len() - m.as_str().trim_start().len())
                });
                let signature = if *kind == "table" {
                    columns(&text[start..])
                } else {
                    outline::one_line(lines.get(row).copied().unwrap_or_default())
                };
                symbols.push(Symbol {
                    name: name.as_str().to_string(),
                    kind,
                    public: true,
                    parent,
                    line: row as u32 + 1,
                    end_line: end(&lines, row) as u32 + 1,
                    signature,
                    doc: outline::doc_above(&lines, row),
                    test: false,
                });
            }
        }
        symbols.sort_by(|a, b| (a.line, &a.name).cmp(&(b.line, &b.name)));
        symbols.truncate(outline::SYMBOLS_MAX);
        symbols
    }
}

/// The row a declaration's block ends on: the first line back at the margin that
/// closes it, or its own row when it opens none.
fn end(lines: &[&str], row: usize) -> usize {
    let opens = lines[row].trim_end();
    if !(opens.ends_with(['{', '(']) || opens.ends_with("do")) {
        return row;
    }
    let margin = opens.len() - opens.trim_start().len();
    lines[row + 1..]
        .iter()
        .position(|line| {
            let text = line.trim_start();
            line.len() - text.len() <= margin
                && (text.starts_with(['}', ')']) || text.starts_with("end"))
        })
        .map_or(row, |more| row + 1 + more)
}

/// A table as its name and columns: `reports (id, user_id, sent_at)`.
fn columns(text: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "primary",
        "foreign",
        "unique",
        "check",
        "constraint",
        "key",
        "index",
        "exclude",
        "like",
        "fulltext",
        "partition",
    ];
    let Some(open) = text.find(['(', '{']) else {
        return outline::one_line(text.lines().next().unwrap_or_default());
    };
    let head = text[..open].trim();
    let mut depth = 0;
    let mut names: Vec<String> = Vec::new();
    let mut at_start = true;
    let mut word = String::new();
    let mut chars = text[open..].chars().peekable();
    // Comments and strings may hold commas and brackets that are not the table's.
    while let Some(c) = chars.next() {
        if c == '-' && chars.peek() == Some(&'-') {
            for c in chars.by_ref() {
                if c == '\n' {
                    break;
                }
            }
            continue;
        }
        if c == '\'' {
            for c in chars.by_ref() {
                if c == '\'' {
                    break;
                }
            }
            continue;
        }
        let named = c.is_alphanumeric() || c == '_';
        if depth == 1 && at_start && named {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            if !KEYWORDS.contains(&word.to_lowercase().as_str()) {
                names.push(std::mem::take(&mut word));
            }
            word.clear();
            at_start = false;
        }
        match c {
            '(' | '{' => depth += 1,
            ')' | '}' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            ',' | '\n' if depth == 1 && (c == ',' || text[open..].starts_with('{')) => {
                at_start = true;
            }
            _ => {}
        }
    }
    outline::one_line(&format!("{head} ({})", names.join(", ")))
}
