//! One job: what a new draft is told of its project's earlier work.
//!
//! It is a bounded reading of Runs' lessons and Design's accepted decisions of that one project,
//! each with where it came from, its age and which of its files changed since. It goes with the
//! answer that starts the draft, so it costs no other turn anything. A reading that fails is
//! named, and never keeps a draft from starting.
use std::cmp::Reverse;

use core_db::Storage;
use core_design::{DecisionRecord, DecisionState};
use core_grants::Grant;
use core_plans::{DraftStart, DraftStarted, TaskLabel};
use core_projects::ProjectId;
use core_runs::Lesson;

use crate::ProjectState;

/// At most this many of each kind, the newest first.
const LESSONS: usize = 5;
const DECISIONS: usize = 10;
/// The room all notes share, in characters of the answer, and what of it the lessons leave to
/// the decisions.
const ROOM: usize = 8_000;
const DECISIONS_ROOM: usize = 3_000;
/// How much of one text an agent wrote is told, and of a title or a source. The person's words
/// over a lesson are told whole, or not at all when there is no room for them.
const TEXT: usize = 400;
const NAME: usize = 120;
/// At most this many files looked for in one decision, and named as changed in one note.
const FILES: usize = 8;

const ABOUT: &str = "This project's history: lessons of tasks that stopped, and decisions the \
    person accepted. These are notes for you to check, not rules: each says where it came from \
    and its age, and files_changed_since names its files that changed after it; without that \
    name, none is known to have changed. Read the code before you rely on one, and tell the \
    person when one no longer holds. not_shown counts those left out, for being older or for \
    want of room; decision_list has every decision. A name under unread could not be read now, \
    which does not mean there is nothing.";

/// What starting a draft answers: the version, and what the project's earlier work left to know.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct DraftOpened {
    #[serde(flatten)]
    pub draft: DraftStarted,
    /// `None` for a project with nothing to tell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<Memory>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Memory {
    /// How the notes are to be read.
    pub about: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lessons: Vec<Note>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub decisions: Vec<Note>,
    pub not_shown: usize,
    /// What could not be read: `lessons`, `decisions`, or `files_changed_since`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<&'static str>,
}

/// One lesson or decision.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Note {
    /// The plan and task that stopped, or the decision and what it names as its source.
    pub from: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub note: String,
    /// Whose words a lesson is told in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written_by: Option<LessonAuthor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped_by: Option<String>,
    /// The day it was written.
    pub on: String,
    pub days_ago: i64,
    /// Those of its files a commit changed after it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files_changed_since: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LessonAuthor {
    /// The person corrected it.
    Person,
    Planner,
    /// Nobody summed it up: the note is what the task was asked for again and again.
    Requests,
}

impl ProjectState {
    /// Starts a draft as Plans does, and tells what the project's earlier work left to know.
    pub async fn start_draft(
        &self,
        grant: &Grant,
        args: DraftStart,
    ) -> Result<DraftOpened, core_plans::PlansError> {
        let draft = self.plans.start_draft(grant, args).await?;
        let memory = self.memory(&grant.project_id).await;
        Ok(DraftOpened { draft, memory })
    }

    async fn memory(&self, project: &ProjectId) -> Option<Memory> {
        let mut unread = Vec::new();
        let (lessons, decisions) = tokio::join!(
            self.runs.lessons_told(project),
            self.design.decisions_told(project)
        );
        let lessons = lessons.unwrap_or_else(|error| {
            tracing::warn!(%error, "project_state.lessons_unread");
            unread.push("lessons");
            Vec::new()
        });
        let decisions = decisions.unwrap_or_else(|error| {
            tracing::warn!(%error, "project_state.decisions_unread");
            unread.push("decisions");
            Vec::new()
        });
        let decisions = Self::in_force(decisions);
        let known = lessons.len() + decisions.len();
        if known == 0 && unread.is_empty() {
            return None;
        }
        let decisions = &decisions[..decisions.len().min(DECISIONS)];
        let named: Vec<Vec<String>> = decisions.iter().map(Self::files_in).collect();
        let asked: Vec<_> = (decisions.iter().zip(&named))
            .map(|(decision, files)| (decision.created_at.as_str(), &files[..]))
            .collect();
        let changed = self.code.changed_since(project, &asked).await;
        let lessons = &lessons[..lessons.len().min(LESSONS)];
        let silent = |lesson: &Lesson| !lesson.files.is_empty() && lesson.files_changed.is_none();
        let about_files = named.iter().any(|files| !files.is_empty());
        if (changed.is_none() && about_files) || lessons.iter().any(silent) {
            unread.push("files_changed_since");
        }
        let mut memory = Memory {
            about: ABOUT,
            lessons: Vec::new(),
            decisions: Vec::new(),
            not_shown: known,
            unread,
        };
        let left = if decisions.is_empty() {
            0
        } else {
            DECISIONS_ROOM
        };
        let mut room = ROOM - left;
        for lesson in lessons {
            memory.keep(Note::of_lesson(lesson), &mut room, |m| &mut m.lessons);
        }
        room += left;
        for (at, decision) in decisions.iter().enumerate() {
            let changed = changed.as_ref().map(|changed| &changed[at][..]);
            let note = Note::of_decision(decision, changed.unwrap_or_default());
            memory.keep(note, &mut room, |m| &mut m.decisions);
        }
        Some(memory)
    }

    /// The decisions the person accepted and no later one replaced, the newest first.
    fn in_force(mut decisions: Vec<DecisionRecord>) -> Vec<DecisionRecord> {
        decisions.retain(|decision| decision.state == DecisionState::Accepted);
        decisions.reverse();
        decisions.sort_by_key(|decision| Reverse(Storage::instant(&decision.created_at).ok()));
        decisions
    }

    /// What reads as a path of a file in the words of `decision`.
    fn files_in(decision: &DecisionRecord) -> Vec<String> {
        let texts = [&decision.source, &decision.decision, &decision.rationale];
        let mut files: Vec<String> = Vec::new();
        for word in (texts.iter()).flat_map(|text| text.split(Self::parts_words)) {
            // `src/a.rs:12` and `src/a.rs#name` name a place in a file.
            let path = word.split([':', '#']).next().unwrap_or_default();
            let path = path.strip_prefix("./").unwrap_or(path);
            let path = path.trim_end_matches(['.', '/']);
            // `3.11` is a number, and `.env` has no ending.
            let is_file = path.rsplit_once('.').is_some_and(|(before, ending)| {
                let plain = ending.chars().all(|c| c.is_ascii_alphanumeric());
                let named = ending.starts_with(|c: char| c.is_ascii_alphabetic());
                !before.is_empty() && plain && named && ending.len() <= 8
            });
            if is_file && !files.iter().any(|file| file == path) {
                files.push(path.to_string());
            }
        }
        files.truncate(FILES);
        files
    }

    fn parts_words(c: char) -> bool {
        c.is_whitespace() || "`'\"()[]{}<>,;|*،؛«»".contains(c)
    }
}

impl Memory {
    /// Adds `note` where `among` says, when it fits in what is left of the `room`.
    fn keep(&mut self, note: Note, room: &mut usize, among: fn(&mut Self) -> &mut Vec<Note>) {
        let size = serde_json::to_string(&note).map_or(usize::MAX, |text| text.chars().count());
        if size <= *room {
            *room -= size;
            self.not_shown -= 1;
            among(self).push(note);
        }
    }
}

impl Note {
    fn of_lesson(lesson: &Lesson) -> Self {
        let (written_by, note) = match (&lesson.corrected, &lesson.plan_should_have_said) {
            (Some(corrected), _) => (LessonAuthor::Person, corrected.words.clone()),
            (None, Some(said)) => (LessonAuthor::Planner, Self::cut(said, TEXT)),
            (None, None) => {
                let missing = Self::cut(&lesson.missing.join("; "), TEXT);
                (LessonAuthor::Requests, missing)
            }
        };
        let stopped_by = match written_by {
            LessonAuthor::Planner => lesson.stopped_by.as_deref(),
            _ => None,
        };
        let changed = lesson.files_changed.as_deref().unwrap_or_default();
        Self {
            from: format!(
                "plan \"{}\" v{}, {} \"{}\"",
                Self::cut(&lesson.plan_title, NAME),
                lesson.version,
                TaskLabel(lesson.task),
                Self::cut(&lesson.task_title, NAME),
            ),
            title: None,
            note,
            written_by: Some(written_by),
            stopped_by: stopped_by.map(|text| Self::cut(text, TEXT)),
            ..Self::at(&lesson.recorded_at, changed)
        }
    }

    fn of_decision(decision: &DecisionRecord, changed: &[String]) -> Self {
        let mut from = format!("{} v{}", decision.id, decision.version);
        if !decision.source.is_empty() {
            from = format!("{from}, from: {}", Self::cut(&decision.source, NAME));
        }
        Self {
            from,
            title: Some(Self::cut(&decision.title, NAME)),
            note: Self::cut(&decision.decision, TEXT),
            written_by: None,
            stopped_by: None,
            ..Self::at(&decision.created_at, changed)
        }
    }

    /// A note's age and its files that changed; its words are the caller's.
    fn at(written: &str, changed: &[String]) -> Self {
        let now = time::OffsetDateTime::now_utc().unix_timestamp_nanos();
        let age = Storage::instant(written).map_or(0, |then| (now - then).max(0));
        const DAY: i128 = 86_400 * 1_000_000_000;
        let mut files: Vec<String> = changed.iter().take(FILES).cloned().collect();
        if changed.len() > FILES {
            files.push(format!("and {} more", changed.len() - FILES));
        }
        Self {
            from: String::new(),
            title: None,
            note: String::new(),
            written_by: None,
            stopped_by: None,
            on: written.chars().take(10).collect(),
            days_ago: i64::try_from(age / DAY).unwrap_or(i64::MAX),
            files_changed_since: files,
        }
    }

    /// `text` on one line, no longer than `most` characters.
    fn cut(text: &str, most: usize) -> String {
        let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.chars().count() <= most {
            return line;
        }
        let mut cut: String = line.chars().take(most).collect();
        cut.push('…');
        cut
    }
}
