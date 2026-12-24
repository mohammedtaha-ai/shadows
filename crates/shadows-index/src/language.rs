//! One job: which language a path is, and how that language is read. Adding a
//! language is one row here, with its grammar's query file or its patterns.

use std::sync::OnceLock;

use tree_sitter::Query;

use crate::patterns::Patterns;
use crate::{Outline, outline, patterns, script};

/// How a language's files are read.
#[derive(Clone, Copy)]
pub(crate) enum Reader {
    /// A tree-sitter grammar with a query naming its definitions.
    Grammar(fn() -> tree_sitter::Language, &'static str),
    /// Declarations found by pattern, one per match.
    Patterns(&'static [(&'static str, &'static str)]),
    /// Markup around `<script>`, whose text is TypeScript.
    Scripts,
    /// Its own name and first heading only.
    FileOnly,
}

/// One language Shadows knows a file by.
pub struct Language {
    name: &'static str,
    /// Without the dot, lower case.
    extensions: &'static [&'static str],
    pub(crate) reader: Reader,
    query: OnceLock<Option<Query>>,
    patterns: OnceLock<Patterns>,
}

const fn row(name: &'static str, extensions: &'static [&'static str], reader: Reader) -> Language {
    Language {
        name,
        extensions,
        reader,
        query: OnceLock::new(),
        patterns: OnceLock::new(),
    }
}

const JS: &str = include_str!("../queries/javascript.scm");
const TS: &str = include_str!("../queries/typescript.scm");

static LANGUAGES: [Language; 36] = [
    row(
        "rust",
        &["rs"],
        Reader::Grammar(
            || tree_sitter_rust::LANGUAGE.into(),
            include_str!("../queries/rust.scm"),
        ),
    ),
    row(
        "typescript",
        &["ts", "mts", "cts"],
        Reader::Grammar(|| tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(), TS),
    ),
    row(
        "tsx",
        &["tsx"],
        Reader::Grammar(|| tree_sitter_typescript::LANGUAGE_TSX.into(), TS),
    ),
    row(
        "javascript",
        &["js", "mjs", "cjs", "jsx"],
        Reader::Grammar(|| tree_sitter_javascript::LANGUAGE.into(), JS),
    ),
    row(
        "go",
        &["go"],
        Reader::Grammar(
            || tree_sitter_go::LANGUAGE.into(),
            include_str!("../queries/go.scm"),
        ),
    ),
    row(
        "python",
        &["py", "pyi"],
        Reader::Grammar(
            || tree_sitter_python::LANGUAGE.into(),
            include_str!("../queries/python.scm"),
        ),
    ),
    row(
        "php",
        &["php"],
        Reader::Grammar(
            || tree_sitter_php::LANGUAGE_PHP.into(),
            include_str!("../queries/php.scm"),
        ),
    ),
    row(
        "java",
        &["java"],
        Reader::Grammar(
            || tree_sitter_java::LANGUAGE.into(),
            include_str!("../queries/java.scm"),
        ),
    ),
    row(
        "csharp",
        &["cs"],
        Reader::Grammar(
            || tree_sitter_c_sharp::LANGUAGE.into(),
            include_str!("../queries/csharp.scm"),
        ),
    ),
    row(
        "ruby",
        &["rb", "rake"],
        Reader::Grammar(
            || tree_sitter_ruby::LANGUAGE.into(),
            include_str!("../queries/ruby.scm"),
        ),
    ),
    row(
        "kotlin",
        &["kt", "kts"],
        Reader::Grammar(
            || tree_sitter_kotlin_ng::LANGUAGE.into(),
            include_str!("../queries/kotlin.scm"),
        ),
    ),
    row(
        "c",
        &["c", "h"],
        Reader::Grammar(
            || tree_sitter_c::LANGUAGE.into(),
            include_str!("../queries/c.scm"),
        ),
    ),
    row(
        "cpp",
        &["cpp", "cc", "cxx", "hpp", "hh", "hxx"],
        Reader::Grammar(
            || tree_sitter_cpp::LANGUAGE.into(),
            include_str!("../queries/cpp.scm"),
        ),
    ),
    row(
        "swift",
        &["swift"],
        Reader::Grammar(
            || tree_sitter_swift::LANGUAGE.into(),
            include_str!("../queries/swift.scm"),
        ),
    ),
    row(
        "dart",
        &["dart"],
        Reader::Grammar(
            || tree_sitter_dart::LANGUAGE.into(),
            include_str!("../queries/dart.scm"),
        ),
    ),
    row(
        "css",
        &["css"],
        Reader::Grammar(
            || tree_sitter_css::LANGUAGE.into(),
            include_str!("../queries/css.scm"),
        ),
    ),
    row(
        "scss",
        &["scss", "sass", "less"],
        Reader::Patterns(patterns::SCSS),
    ),
    row("sql", &["sql"], Reader::Patterns(patterns::SQL)),
    row("prisma", &["prisma"], Reader::Patterns(patterns::PRISMA)),
    row(
        "graphql",
        &["graphql", "gql"],
        Reader::Patterns(patterns::GRAPHQL),
    ),
    row("protobuf", &["proto"], Reader::Patterns(patterns::PROTO)),
    row(
        "shell",
        &["sh", "bash", "zsh"],
        Reader::Patterns(patterns::SHELL),
    ),
    row(
        "powershell",
        &["ps1", "psm1"],
        Reader::Patterns(patterns::POWERSHELL),
    ),
    row("elixir", &["ex", "exs"], Reader::Patterns(patterns::ELIXIR)),
    row("lua", &["lua"], Reader::Patterns(patterns::LUA)),
    row("scala", &["scala"], Reader::Patterns(patterns::SCALA)),
    row("terraform", &["tf"], Reader::Patterns(patterns::TERRAFORM)),
    row("vue", &["vue"], Reader::Scripts),
    row("svelte", &["svelte"], Reader::Scripts),
    row("astro", &["astro"], Reader::Scripts),
    row("html", &["html", "htm"], Reader::Scripts),
    row("markdown", &["md", "mdx"], Reader::FileOnly),
    row("json", &["json", "jsonc"], Reader::FileOnly),
    row("yaml", &["yaml", "yml"], Reader::FileOnly),
    row("toml", &["toml"], Reader::FileOnly),
    row(
        "template",
        &["twig", "ejs", "hbs", "erb", "cshtml", "xaml"],
        Reader::FileOnly,
    ),
];

impl Language {
    /// The language a path's extension names, or `None`.
    pub fn of(path: &str) -> Option<&'static Language> {
        let name = path.rsplit('/').next()?;
        let (stem, extension) = name.rsplit_once('.')?;
        if stem.is_empty() {
            return None;
        }
        let extension = extension.to_ascii_lowercase();
        LANGUAGES
            .iter()
            .find(|l| l.extensions.contains(&extension.as_str()))
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Whether its files give symbols, not only a row for the file.
    pub fn has_symbols(&self) -> bool {
        !matches!(self.reader, Reader::FileOnly)
    }

    /// What `text` holds (blocking). A file that does not fully parse still
    /// gives what was found, and a generated one gives only its row.
    pub fn read(&self, path: &str, text: &str) -> Outline {
        let lines = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
        let mut read = Outline {
            doc: outline::file_doc(text),
            lines,
            ..Outline::default()
        };
        if Self::generated(path, text) {
            return read;
        }
        match self.reader {
            Reader::Grammar(grammar, _) => outline::read(self, &grammar(), text, &mut read),
            Reader::Patterns(_) => read.symbols = self.compiled_patterns().symbols(text),
            Reader::Scripts => script::read(text, &mut read),
            Reader::FileOnly => {}
        }
        if Self::test_path(path) {
            for symbol in &mut read.symbols {
                symbol.test = true;
            }
        }
        read
    }

    /// Whether a path names a test file, by the folders and names projects use.
    pub fn test_path(path: &str) -> bool {
        let mut parts: Vec<&str> = path.split('/').collect();
        let name = parts.pop().unwrap_or_default();
        let folder = parts.iter().any(|p| {
            matches!(
                p.to_ascii_lowercase().as_str(),
                "test"
                    | "tests"
                    | "__tests__"
                    | "spec"
                    | "specs"
                    | "e2e"
                    | "fixtures"
                    | "testdata"
                    | "__mocks__"
                    | "cypress"
            )
        });
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        folder
            || stem.ends_with(".test")
            || stem.ends_with(".spec")
            || stem.ends_with("_test")
            || stem.ends_with("_tests")
            || stem.ends_with("_spec")
            || stem.starts_with("test_")
            || stem == "conftest"
            || (stem.ends_with("Test") || stem.ends_with("Tests"))
    }

    /// A file a tool wrote or a bundler packed: its names are no one's to edit.
    fn generated(path: &str, text: &str) -> bool {
        let name = path.rsplit('/').next().unwrap_or(path);
        let head = &text[..text.floor_char_boundary(400)];
        name.contains(".min.")
            || name.contains(".generated.")
            || name.ends_with(".pb.go")
            || head.contains("@generated")
            || head.contains("DO NOT EDIT")
            || head.contains("auto-generated by openapi-typescript")
            || text.lines().take(5).any(|line| line.len() > 5_000)
    }

    pub(crate) fn query(&self, grammar: &tree_sitter::Language) -> Option<&Query> {
        let Reader::Grammar(_, source) = self.reader else {
            return None;
        };
        self.query
            .get_or_init(|| Query::new(grammar, source).ok())
            .as_ref()
    }

    fn compiled_patterns(&self) -> &Patterns {
        self.patterns.get_or_init(|| match self.reader {
            Reader::Patterns(rows) => Patterns::new(rows),
            _ => Patterns::new(&[]),
        })
    }

    pub(crate) fn typescript() -> &'static Language {
        &LANGUAGES[2]
    }
}

#[cfg(test)]
mod tests {
    use super::{LANGUAGES, Reader};
    use tree_sitter::Query;

    #[test]
    fn every_query_and_pattern_fits_its_language() {
        for language in &LANGUAGES {
            match language.reader {
                Reader::Grammar(grammar, source) => {
                    if let Err(error) = Query::new(&grammar(), source) {
                        panic!("{}: {error}", language.name);
                    }
                }
                Reader::Patterns(rows) => {
                    for (kind, pattern) in rows {
                        if let Err(error) = regex::Regex::new(pattern) {
                            panic!("{} {kind}: {error}", language.name);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
