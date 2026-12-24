//! One job: what one source file defines. A file's text goes in; its symbols
//! come out, each with its kind, parent, lines, signature and first doc line.
//!
//! It knows no project, no database and no file system: `codebase` reads the
//! files and stores what this answers. It gives definitions only. Who uses a
//! symbol is the language servers' to answer.

mod language;
mod outline;
mod patterns;
mod script;
mod words;

pub use language::Language;
pub use words::Words;

/// Raised when a language, a query or a rule here changes what a file gives, so
/// that every stored file is read once more.
pub const VERSION: i64 = 1;

/// One definition in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    /// `function`, `method`, `class`, `struct`, `table`, `route`, …
    pub kind: &'static str,
    /// The definitions it is inside, outermost first, joined with a dot.
    pub parent: Option<String>,
    /// One-based, first and last.
    pub line: u32,
    pub end_line: u32,
    /// The declaration without its body, on one line.
    pub signature: String,
    /// The first line of its doc comment.
    pub doc: Option<String>,
    /// Other files may use it, as its language says it.
    pub public: bool,
    /// It is a test, or a helper of tests.
    pub test: bool,
}

/// What one file holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outline {
    /// The first line of what the file says of itself.
    pub doc: Option<String>,
    pub lines: u32,
    /// In file order.
    pub symbols: Vec<Symbol>,
}
