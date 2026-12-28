//! One job: what one source file defines and imports. A file's text goes in; its
//! symbols come out, each with its kind, parent, lines, signature and first doc
//! line, and its imports as they are written.
//!
//! It knows no project, no database and no file system: `codebase` reads the
//! files, stores what this answers and finds which file an import names. Who uses
//! a symbol is the language servers' to answer.

mod imports;
mod language;
mod outline;
mod patterns;
mod script;
mod words;

pub use language::Language;
pub use words::Words;

/// Raised when a language, a query or a rule here changes what a file gives, so
/// that every stored file is read once more.
pub const VERSION: i64 = 2;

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
    /// In line order. None for a language whose imports are not read, and none for
    /// a generated file.
    pub imports: Vec<Import>,
    /// The package or namespace it declares, as Java, Kotlin, C# and PHP do.
    pub package: Option<String>,
}

/// One thing a file asks of another, by the name it writes: `./list`,
/// `crate::store::Row`, `App\Models\User`, `com.acme.Users`, `.models.User`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub name: String,
    /// One-based, where the name is first written.
    pub line: u32,
}
