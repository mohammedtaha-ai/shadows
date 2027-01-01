//! One job: the code record — whether the code holds what a task's contract
//! promised, and the verdicts that say so.
//!
//! Runs owns its check rows and calls `verify`; this service never calls Runs.
//! It asks Design for elements and the layout when answering `code_where`
//! and when writing the record's `digest`, and Codebase's symbol index for what
//! the files hold now. `structure` judges the project's imports by its layers.

mod code_index;
mod code_where;
mod described;
mod digest;
mod elements;
mod error;
mod model;
mod one;
mod ranking;
mod store;
mod structure;
mod verify;

use std::sync::Arc;

use codebase::Codebase;
use core_db::Storage;
use core_design::Design;
use core_standards::Standards;
use store::CodeRecordStore;

pub use described::{Described, DescribedSymbol};
pub use error::CodeRecordError;
pub use model::{
    BuildState, CodeFile, CodeHit, CodeMap, CodeOutline, CodeSymbols, Confirmation, DigestFile,
    DigestGap, DigestPart, DigestSymbol, DoneRecord, ElementEntry, ElementState, ElementTask,
    FileEntry, FileTask, FolderCount, Live, MapFile, MapGroup, MapSymbol, OneSymbol, OutlineFile,
    OwnedSymbol, Owner, PlannedPin, PromisedSymbol, Rank, RecordDigest, SymbolEntry, SymbolState,
    SymbolTask, UncheckedFile, Unpromised, UseLine, UsesLive, Verdict, VerdictOutcome, WhereAnswer,
    WhereEntry, WrittenFor,
};

pub use structure::{Rewritten, Trial, Violation, Violations};

/// What a test records as one file's answer, in place of a language server's.
#[cfg(feature = "test-support")]
#[derive(Debug, Clone)]
pub enum RecordedAnswer {
    /// A `documentSymbol` result, not truncated.
    Symbols(serde_json::Value),
    /// No language server reads the file.
    NoServer,
    /// The file does not exist.
    Absent,
    /// A `findReferences` result, under `"{path}#references@{line}"`; `truncated`
    /// stands for Codebase's bound cutting it.
    References {
        result: serde_json::Value,
        truncated: bool,
    },
    /// Under any key, the ask fails with this text, as a language server error would.
    Failed(String),
    /// The file's language server stays `Starting`: the start wait runs on a real clock.
    Starting,
}

/// Cheap to clone: its private store, the `Codebase` it asks and the `Design` it reads.
#[derive(Clone)]
pub struct CodeRecord {
    store: CodeRecordStore,
    code: Codebase,
    design: Design,
    /// The person's exceptions, and whether a violation refuses a report.
    standards: Standards,
    /// Answers recorded by tests, by path; asked before any language server.
    #[cfg(feature = "test-support")]
    recorded: Arc<std::sync::Mutex<std::collections::HashMap<String, RecordedAnswer>>>,
    /// A test's shorter start wait: how often, and how long in all.
    #[cfg(feature = "test-support")]
    start_wait: Arc<std::sync::Mutex<Option<(std::time::Duration, std::time::Duration)>>>,
}

impl CodeRecord {
    pub fn new(storage: Arc<Storage>, code: Codebase, design: Design) -> Self {
        Self {
            store: CodeRecordStore::new(storage.clone()),
            standards: Standards::new(storage),
            code,
            design,
            #[cfg(feature = "test-support")]
            recorded: Arc::default(),
            #[cfg(feature = "test-support")]
            start_wait: Arc::default(),
        }
    }

    /// The verdict stored under `key`, if one was.
    pub async fn verdict(&self, key: &str) -> Result<Option<Verdict>, CodeRecordError> {
        self.store.verdict(key).await
    }

    /// Answers `key` with `answer` from now on, in place of asking a server: a
    /// path for `documentSymbol`, or `"{path}#references@{line}"`.
    #[cfg(feature = "test-support")]
    pub fn record_answer_for_tests(&self, key: &str, answer: RecordedAnswer) {
        self.recorded
            .lock()
            .expect("recorded answers")
            .insert(key.to_string(), answer);
    }

    /// Asks a starting server again every `every`, for `total` in all, in place of 5 s and
    /// 2 minutes.
    #[cfg(feature = "test-support")]
    pub fn shorten_start_wait_for_tests(
        &self,
        every: std::time::Duration,
        total: std::time::Duration,
    ) {
        *self.start_wait.lock().expect("start wait") = Some((every, total));
    }
}
