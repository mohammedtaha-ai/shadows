//! What an agent has kept for itself, read, corrected and forgotten by the person.
use crate::notes::MAX_NOTE_BYTES;
use crate::{Agents, AgentsError};
use core_db::{CommandContext, StorageError};
use std::path::Path;

/// The notes in an agent's own home.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct AgentMemory {
    /// The agent's home on this machine; every path below is inside it.
    pub home: String,
    pub keeping: NoteKeeping,
    /// By path.
    pub notes: Vec<MemoryNote>,
    /// What stands among the notes and was not opened, so a gap never reads as nothing.
    pub unread: Vec<UnreadMemory>,
}

/// Whether the agent's program keeps notes, and where, by the agent's own settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NoteKeeping {
    Here,
    /// Its settings turn notes off: it writes none and reads none.
    Off,
    /// Its settings name another folder, which is not read here.
    Elsewhere,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct MemoryNote {
    /// Inside the agent's home, with `/`.
    pub path: String,
    /// The index: its text opens every new conversation. The other notes are read when needed.
    pub index: bool,
    pub modified_at: String,
    pub size: u64,
    #[serde(flatten)]
    pub content: NoteContent,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum NoteContent {
    Text {
        /// Every line ending as `\n`; a correction puts the file's own back.
        text: String,
        /// The digest of the file's bytes, which a correction names as its base.
        hash: String,
    },
    TooLarge,
    NotText,
}

impl NoteContent {
    pub(crate) fn hash(&self) -> Option<&str> {
        match self {
            Self::Text { hash, .. } => Some(hash),
            Self::TooLarge | Self::NotText => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct UnreadMemory {
    pub path: String,
    pub reason: UnreadReason,
    /// The system's own words, when it gave any.
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnreadReason {
    /// It leads to another place, which is not followed.
    Link,
    TooMany,
    Failed,
}

/// What became of a change to a note.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum NoteOutcome {
    /// The note holds the text; `hash` is the base of the next correction.
    Corrected { hash: String },
    /// The note and the index's lines that lead to it are out of the folder.
    Forgotten,
    /// The note is not the one that was read; nothing was written. This is what is there now,
    /// null when it is gone.
    Changed {
        #[schema(required)]
        current: Option<MemoryNote>,
    },
    /// The file could not be changed.
    NotDone { message: String },
}

const FORGOTTEN: &str = "forgotten";

impl NoteOutcome {
    /// What the command's record keeps of a change that was made.
    fn recorded(&self) -> Option<&str> {
        match self {
            Self::Corrected { hash } => Some(hash),
            Self::Forgotten => Some(FORGOTTEN),
            Self::Changed { .. } | Self::NotDone { .. } => None,
        }
    }

    fn from_record(outcome: String) -> Self {
        if outcome == FORGOTTEN {
            Self::Forgotten
        } else {
            Self::Corrected { hash: outcome }
        }
    }
}

impl Agents {
    /// What a live agent keeps now, read from its home.
    pub async fn memory(&self, slug: &str) -> Result<AgentMemory, AgentsError> {
        self.store.require_live(slug).await?;
        let home = self.home(slug)?;
        tokio::task::spawn_blocking(move || AgentMemory::read(&home))
            .await
            .map_err(stopped)
    }

    /// Puts the person's text in the place of the note they read at `base`.
    pub async fn correct_note(
        &self,
        command_id: String,
        slug: &str,
        path: String,
        base: String,
        text: String,
    ) -> Result<NoteOutcome, AgentsError> {
        if text.len() > MAX_NOTE_BYTES || text.contains('\0') {
            return Err(AgentsError::Invalid("invalid note text".into()));
        }
        let command = CommandContext::user(
            command_id,
            "agent.note.correct",
            serde_json::json!({
                "slug": slug, "path": path, "base": base, "text": Self::hash(text.as_bytes())
            }),
        );
        self.change_note(command, slug, move |home| {
            Self::correct_at(home, &path, &base, &text)
        })
        .await
    }

    /// Removes the note the person read at `base` from the agent's folder. `base` is null for
    /// a note whose text could not be shown.
    pub async fn forget_note(
        &self,
        command_id: String,
        slug: &str,
        path: String,
        base: Option<String>,
    ) -> Result<NoteOutcome, AgentsError> {
        let command = CommandContext::user(
            command_id,
            "agent.note.forget",
            serde_json::json!({"slug": slug, "path": path, "base": base}),
        );
        self.change_note(command, slug, move |home| {
            Self::forget_at(home, &path, base.as_deref())
        })
        .await
    }

    /// One change at a time. It ends even when its caller is gone, so what was done is recorded;
    /// a change whose record was lost finds the file already as asked.
    async fn change_note(
        &self,
        command: CommandContext,
        slug: &str,
        change: impl FnOnce(&Path) -> Result<NoteOutcome, AgentsError> + Send + 'static,
    ) -> Result<NoteOutcome, AgentsError> {
        self.store.require_live(slug).await?;
        let home = self.home(slug)?;
        let store = self.store.clone();
        let turn = self.notes.clone().lock_owned().await;
        tokio::spawn(async move {
            let _one_at_a_time = turn;
            if let Some(done) = store.recorded_note(&command).await? {
                return Ok(NoteOutcome::from_record(done));
            }
            let outcome = tokio::task::spawn_blocking(move || change(&home))
                .await
                .map_err(stopped)??;
            if let Some(done) = outcome.recorded() {
                store.record_note(command, done.to_owned()).await?;
            }
            Ok(outcome)
        })
        .await
        .map_err(stopped)?
    }
}

fn stopped(error: tokio::task::JoinError) -> AgentsError {
    StorageError::Unavailable(format!("the notes' work stopped: {error}")).into()
}
