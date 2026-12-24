//! One job: the code index types callers meet.

/// How a project's index stands.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum IndexState {
    Ready,
    /// Files done out of files found, so an agent knows an answer may be incomplete.
    Indexing {
        done: u32,
        found: u32,
    },
    /// Not in the active set: the index is as it was when the project left it.
    Inactive,
    /// A project without a stored directory.
    NoDirectory,
    DirectoryMissing,
}

/// A project's index: its state, its counts and its last update.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct ProjectStatus {
    /// The project's slug.
    pub project: String,
    pub state: IndexState,
    /// Files indexed: the skipped ones are counted in `skipped` only.
    pub files: u32,
    /// One per reason, with its count, by reason.
    pub skipped: Vec<Skipped>,
    pub updated_at: Option<String>,
}

/// Files not parsed, for one reason: `too_large`, `binary` or `not_utf8`.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct Skipped {
    pub reason: String,
    pub count: u32,
}

/// How the workers keep the index current.
#[derive(Debug, Clone, Copy)]
pub struct CodebaseConfig {
    /// How often each active project is scanned: the watcher can lose changes.
    pub rescan_every: std::time::Duration,
    /// How long no change has to arrive before the gathered paths are indexed.
    pub debounce: std::time::Duration,
}

impl Default for CodebaseConfig {
    fn default() -> Self {
        Self {
            rescan_every: std::time::Duration::from_secs(60),
            debounce: std::time::Duration::from_millis(500),
        }
    }
}

/// A project reading another's index. One way: `project` reads
/// `linked`, never the reverse.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct ProjectLink {
    /// The slug of the project that reads.
    pub project: String,
    /// The slug of the project it reads.
    pub linked: String,
    pub created_at: String,
}

/// What a listing asks for. Built by an adapter; never deserialized.
#[derive(Debug, Clone)]
pub struct InventoryQuery {
    /// A folder relative to the project's folder; "" for all of it.
    pub prefix: String,
    /// The `next` of the page before this one.
    pub after: Option<String>,
    /// 1 to 200.
    pub limit: u16,
}

impl Default for InventoryQuery {
    fn default() -> Self {
        Self {
            prefix: String::new(),
            after: None,
            limit: 100,
        }
    }
}

/// What one listed path is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum InventoryKind {
    Directory,
    File,
    Excluded,
}

/// How a project's file list stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum InventoryState {
    Missing,
    Indexing,
    Ready,
    Incomplete,
}

/// One path of a project's folder.
#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct InventoryEntry {
    /// Relative to the project's folder, with '/'. A folder has no trailing '/'.
    pub path: String,
    pub kind: InventoryKind,
    /// The language its extension names (`Codebase::language_for`); null for any other file.
    #[schema(required)]
    pub language: Option<String>,
    /// `dependencies`, `ignored`, `secret` or `link`; null unless `kind` is `excluded`.
    #[schema(required)]
    pub excluded_reason: Option<String>,
}

/// One page of a project's file list, in path order.
#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct InventoryPage {
    pub state: InventoryState,
    /// Moves by one each time a listing changed the stored entries; 0 before the first.
    pub generation: u64,
    pub entries: Vec<InventoryEntry>,
    /// What to pass as `after` for the following page; null on the last.
    #[schema(required)]
    pub next: Option<String>,
    /// When the last listing ended (RFC 3339); null before the first.
    #[schema(required)]
    pub observed_at: Option<String>,
}

/// How one language server stands for one project.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ServerState {
    /// Not running: the project is not active, or its files do not need it.
    Idle,
    Starting,
    Running,
    /// Its command is not found on this machine.
    NotInstalled,
    /// The person switched it off.
    Off,
    /// It exited or did not initialize; its last error line, when it wrote one.
    Failed {
        #[schema(required)]
        error: Option<String>,
    },
}

/// One catalog or added server, as a project sees it.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct ServerStatus {
    pub id: String,
    /// The person added it; it is not in the catalog.
    pub added: bool,
    /// The project holds a file with one of its extensions.
    pub wanted: bool,
    pub extensions: Vec<String>,
    pub state: ServerState,
    /// The command that installs it on this system; null when none is known.
    #[schema(required)]
    pub install: Option<String>,
}

/// One read operation of a language server, as Claude Code's LSP tool names it.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum LspOperation {
    GoToDefinition,
    FindReferences,
    Hover,
    DocumentSymbol,
    WorkspaceSymbol,
    GoToImplementation,
    IncomingCalls,
    OutgoingCalls,
}

/// A question to a project's language server. Lines and characters are one-based.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct LspQuestion {
    pub operation: LspOperation,
    /// Relative to the project's folder; every operation but `workspaceSymbol` needs it.
    #[serde(default)]
    pub file: Option<String>,
    /// One-based, as an editor shows it.
    #[serde(default)]
    pub line: Option<u32>,
    /// One-based, as an editor shows it.
    #[serde(default)]
    pub character: Option<u32>,
    /// What `workspaceSymbol` looks for.
    #[serde(default)]
    pub query: Option<String>,
    /// A linked project's slug; none is the asker's own project.
    #[serde(default)]
    pub project: Option<String>,
}

/// What a language-server question answers.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum LspAnswer {
    /// The server's result, its locations rewritten to `{ project, path, line,
    /// character }`, one-based and project-relative.
    Answered {
        server: String,
        result: serde_json::Value,
        /// Items or bytes past the bounds were left out.
        truncated: bool,
    },
    /// No running server reads the file.
    NoServer {
        extension: String,
        /// The server that would read it, if one is known.
        #[schema(required)]
        server: Option<String>,
        #[schema(required)]
        state: Option<ServerState>,
        /// How to install it on this system, when it is not installed.
        #[schema(required)]
        install: Option<String>,
    },
}

/// A server the person adds beside the catalog, on their own responsibility.
#[derive(Debug, Clone, serde::Deserialize, utoipa::ToSchema)]
pub struct AddedServer {
    /// Its name; not a catalog id.
    pub id: String,
    /// The program, by name on PATH or by path.
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// The file extensions it reads, each starting with `.`.
    pub extensions: Vec<String>,
}

/// One definition the index holds, or a whole file (`kind` is `file`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct CodeSymbol {
    /// Relative to the project's folder, with '/'.
    pub path: String,
    pub name: String,
    /// `file`, `function`, `method`, `class`, `struct`, `table`, `route`, …
    pub kind: String,
    /// The definitions it is inside, outermost first, joined with a dot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// One-based.
    pub line: u32,
    pub end_line: u32,
    /// The declaration without its body; empty for a file.
    pub signature: String,
    /// The first line of its doc comment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// Other files may use it, as its language says it.
    pub public: bool,
    /// It is a test, or stands in a test file.
    pub test: bool,
}

/// How a search of the index matched, best first.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SymbolMatch {
    /// The question is its name or its path.
    Exact,
    /// Every word is in its name.
    Name,
    /// Every word is in its name, what it is inside, or its path.
    Place,
    /// Every word is in one of those, its signature or its doc.
    Text,
    /// Some of the words are, or words that mean the same: a guess.
    Some,
}

/// What a caller asks the index: words, a name or a path.
#[derive(Debug, Clone)]
pub struct SymbolQuery {
    /// Empty for every symbol under `prefix`, in path order.
    pub query: String,
    /// Only files at or under this path.
    pub prefix: String,
    pub limit: u16,
}

/// The index's answer, and how complete the index is.
#[derive(Debug, Clone)]
pub struct SymbolHits {
    pub index: IndexState,
    /// Best first.
    pub hits: Vec<(SymbolMatch, CodeSymbol)>,
    pub more: bool,
}

/// One import that names a file of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileUse {
    pub path: String,
    pub line: u32,
    /// As the file writes it.
    pub name: String,
    /// One file, or for a whole package or namespace one of each folder holding it.
    pub targets: Vec<String>,
    /// The file the name is asked of, when that one hands it on from the target.
    pub through: Option<String>,
}

/// What one text imports.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextImports {
    pub found: Vec<FileUse>,
    /// The names that stand for no file here, as written.
    pub unresolved: Vec<String>,
}

/// Which file uses which, in one project.
#[derive(Debug, Clone)]
pub struct Imports {
    pub index: IndexState,
    pub found: Vec<FileUse>,
    /// Imports that name no file here: a library, or a name nothing places.
    pub unresolved: u32,
}

/// A project's folders and which uses which, small enough to read at once.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct Survey {
    pub index: IndexState,
    /// In path order; "" is the project's own folder.
    pub folders: Vec<SurveyFolder>,
    /// In path order.
    pub uses: Vec<FolderUse>,
    /// Imports that name no file of the project.
    pub unresolved: u32,
    /// What was left out to keep it small, or why it may be incomplete.
    #[schema(required)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct SurveyFolder {
    pub path: String,
    pub files: u32,
    /// What its files define at their top.
    pub symbols: u32,
    /// How many of each kind: `{"class": 4}`.
    pub kinds: std::collections::BTreeMap<String, u32>,
    /// A few of its public names.
    pub examples: Vec<String>,
}

/// One folder's files using another's.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct FolderUse {
    pub from: String,
    pub to: String,
    pub count: u32,
    pub examples: Vec<String>,
}
