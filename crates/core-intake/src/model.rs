//! One job: the values of an intake, as its readers, its Planner and the person meet them.

use codebase::CodeSize;
use core_threads::ThreadId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Where a project stands on being known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum IntakeState {
    /// New, or Shadows planned it: there is nothing to take in.
    Known,
    /// Its files are still being listed; ask again in a moment.
    Indexing,
    /// It holds code Shadows does not know: the person says whether it is read.
    Offered,
    /// Readers go over it.
    Reading,
    /// The reading waits: the person stopped it, or `why` says what did.
    Stopped,
    /// Every area is in: the Planner writes the report.
    Report,
    /// The person has the report and chooses.
    Choice,
    /// IntakeChosen: vision, map and design are being written and approved.
    Recording,
    Done,
    /// The person did not want it read.
    Skipped,
}

/// Who reads: a harness, a model it offers, and an effort where the model has them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct ReaderChoice {
    pub harness: String,
    pub model: String,
    #[serde(default)]
    #[schema(required = true)]
    pub effort: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReadingState {
    Waiting,
    Reading,
    Read,
    Failed,
}

/// What the person decided about the project's structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IntakeChoice {
    /// As it is: its own structure is written down and followed.
    Keep,
    /// The chosen structure holds for new code; the old code's violations stay listed.
    NewOnly,
    /// The old code is moved into the chosen structure too, by an ordinary plan.
    Reorder,
}

impl IntakeChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::NewOnly => "new_only",
            Self::Reorder => "reorder",
        }
    }
}

/// A thing and where it is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct NamedAt {
    pub name: String,
    /// In a line: a table's main columns, a screen's route and what it is for.
    pub what: String,
    /// `path` or `path:line`.
    pub at: String,
}

/// Something the project does, from what starts it to its end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct FlowRead {
    pub name: String,
    /// Who or what starts it, then the steps, the rules and what can go wrong.
    pub steps: Vec<String>,
    /// The files it passes through, `path` or `path:line`.
    pub at: Vec<String>,
    /// The code finishes it: false for one that stops half way.
    pub works: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct TechnologyRead {
    pub name: String,
    /// Its version where a file says it.
    #[serde(default)]
    #[schema(required = true)]
    pub version: Option<String>,
    pub used_for: String,
}

/// Something wrong or risky, with the lines that show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct CodeFinding {
    pub what: String,
    /// `path:line`, a few at most.
    pub examples: Vec<String>,
}

/// What one reader says of its area: what the code cannot be asked by an index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct AreaReport {
    /// What this area is for, in two to five sentences.
    pub purpose: String,
    #[serde(default)]
    #[schema(required = true)]
    pub flows: Vec<FlowRead>,
    /// Tables, collections or files it stores data in.
    #[serde(default)]
    #[schema(required = true)]
    pub tables: Vec<NamedAt>,
    /// What a person sees: pages, views, commands.
    #[serde(default)]
    #[schema(required = true)]
    pub screens: Vec<NamedAt>,
    #[serde(default)]
    #[schema(required = true)]
    pub technologies: Vec<TechnologyRead>,
    /// Choices the code shows and keeps to: "money is kept in cents".
    #[serde(default)]
    #[schema(required = true)]
    pub decisions: Vec<String>,
    /// What its tests hold.
    #[serde(default)]
    #[schema(required = true)]
    pub tested: Vec<String>,
    /// What matters here and no test holds.
    #[serde(default)]
    #[schema(required = true)]
    pub untested: Vec<String>,
    /// Bugs, holes, code nothing uses, work left half way.
    #[serde(default)]
    #[schema(required = true)]
    pub risks: Vec<CodeFinding>,
}

/// One area of the project and how its reading stands.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct IntakeArea {
    pub number: u32,
    pub title: String,
    /// A folder with all under it, or `folder/*` for the files right in it.
    pub paths: Vec<String>,
    pub files: u32,
    pub state: ReadingState,
    /// Why it failed, or what went wrong before it was tried again.
    #[schema(required)]
    pub reason: Option<String>,
    /// The reader's own conversation, once it began.
    #[schema(required)]
    pub thread_id: Option<ThreadId>,
    #[schema(required)]
    pub report: Option<AreaReport>,
}

/// Where the code of one layer lives now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct LayerPlace {
    /// `kind.layer`, as structure_get names it: `app.controllers`.
    pub layer: String,
    /// The folder, or one file.
    pub path: String,
}

/// A structure of the library against the code as it is, counted by Shadows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StructureCandidate {
    pub structure: String,
    pub name: String,
    pub number: i64,
    pub places: Vec<LayerPlace>,
    /// Imports that go where their layer may not.
    pub violations: u32,
    /// The first of them, as sentences.
    pub examples: Vec<String>,
    /// How many of the project's files a layer of it holds: the rest it says nothing of.
    pub placed: u32,
    pub files: u32,
    /// The folders with the most files no layer holds: `config (12)`.
    pub outside: Vec<String>,
}

/// The structure the Planner recommends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct StructureFit {
    /// A structure's id, from structure_list.
    pub structure: String,
    pub why: String,
}

/// Which of the three the Planner advises.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, JsonSchema)]
pub struct ChoiceAdvice {
    pub choice: IntakeChoice,
    /// One or two sentences the person decides by.
    pub why: String,
}

/// The Planner's report of the whole project, with Shadows' counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct IntakeReport {
    pub what_it_is: String,
    pub how_it_is_divided: String,
    pub good: Vec<String>,
    pub wrong: Vec<CodeFinding>,
    /// None when no structure of the library suits it: its own is the one to keep.
    #[schema(required)]
    pub fits: Option<StructureFit>,
    pub candidates: Vec<StructureCandidate>,
    /// None in a report written before reports advised.
    #[serde(default)]
    #[schema(required)]
    pub advises: Option<ChoiceAdvice>,
    pub written_at: String,
}

/// How much of the code still goes against the structure that was chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct IntakeLeft {
    /// Imports that go where their layer may not, those the person allowed left out.
    pub violations: u32,
    /// Files a layer of the map holds, of `files`: the rest is not in order yet.
    pub placed: u32,
    pub files: u32,
}

/// A project's intake whole.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct IntakeView {
    pub state: IntakeState,
    #[schema(required)]
    pub why: Option<String>,
    pub size: CodeSize,
    /// How many readers it takes, or took.
    pub area_count: u32,
    /// Roughly what the reading uses of the person's limit, all readers together.
    pub estimated_tokens: u64,
    /// Who reads; before it began, who would.
    #[schema(required)]
    pub reader: Option<ReaderChoice>,
    pub areas: Vec<IntakeArea>,
    /// The Planner's conversation that is told.
    #[schema(required)]
    pub thread_id: Option<ThreadId>,
    #[schema(required)]
    pub report: Option<IntakeReport>,
    #[schema(required)]
    pub choice: Option<IntakeChoice>,
    /// Counted once a structure was chosen and the map is approved.
    #[schema(required)]
    pub left: Option<IntakeLeft>,
}
