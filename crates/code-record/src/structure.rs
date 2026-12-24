//! Whether the code keeps to the project's structure: each import from a file one
//! layer holds to a file another holds, against what `may_use` allows and what the
//! person excepted.
//!
//! Never a violation: an import that names no file of the project, a file no layer
//! holds, a test, a generated file.

use std::collections::BTreeMap;

use codebase::{FileUse, IndexState};
use core_design::{LayerName, ProjectLayout};
use core_projects::ProjectId;
use core_standards::{
    Enforce, ExceptionInput, ExceptionState, StandardsError, StructureContent, StructureException,
};

use crate::{CodeRecord, CodeRecordError};

/// One import that goes where its layer may not.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Violation {
    pub path: String,
    pub line: u32,
    /// The name the file imports, as it writes it.
    pub imports: String,
    /// The file that name stands for.
    pub target: String,
    pub from: LayerName,
    pub to: LayerName,
    /// The layers `from` may use, as `kind.layer`.
    pub allowed: Vec<String>,
    /// The person's exception that allows it; null for none.
    #[schema(required)]
    pub exception: Option<StructureException>,
    /// An agent asked the person to allow it and they have not answered.
    #[serde(skip)]
    pub waits: bool,
}

/// What breaks the structure now.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct Violations {
    pub index: IndexState,
    /// In path and line order, those the person excepted with them.
    pub found: Vec<Violation>,
    /// How many no exception covers.
    pub count: u32,
    pub checked_at: String,
}

/// One file as a work left it and as it was before, `None` where it was not there.
#[derive(Debug, Clone)]
pub struct Rewritten {
    pub path: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

impl Violation {
    /// `path:line imports …`, with both layers and what is allowed: what an agent
    /// reads to fix it.
    pub fn told(&self) -> String {
        let allowed = match self.allowed.as_slice() {
            [] => "may use no other layer".to_string(),
            all => format!("may use only {}", all.join(", ")),
        };
        format!(
            "{}:{} imports `{}` ({}): it is in {}, which {allowed}, and that file is in {}",
            self.path, self.line, self.imports, self.target, self.from, self.to
        )
    }
}

impl CodeRecord {
    /// Every import of the project that breaks its structure.
    pub async fn violations(&self, project: &ProjectId) -> Result<Violations, CodeRecordError> {
        let rules = self.rules(project).await?;
        let read = self.code.imports(project).await?;
        let found = rules.judge(&read.found);
        Ok(Violations {
            index: read.index,
            count: found.iter().filter(|v| v.exception.is_none()).count() as u32,
            found,
            checked_at: core_db::Storage::now(),
        })
    }

    /// What would break `content`, read at the places the map has now; None where the
    /// map places none of its layers yet.
    pub async fn violations_under(
        &self,
        project: &ProjectId,
        content: &StructureContent,
    ) -> Result<Option<Vec<Violation>>, CodeRecordError> {
        let Rules { layout, exceptions } = self.rules(project).await?;
        let Some(layout) = layout.under(content) else {
            return Ok(None);
        };
        let rules = Rules { layout, exceptions };
        let mut found = rules.judge(&self.code.imports(project).await?.found);
        found.retain(|v| v.exception.is_none());
        Ok(Some(found))
    }

    /// The violations `files` hold now and did not before, none the person
    /// excepted. A file that moved keeps what it had: its old text is the one of a
    /// removed file with its name.
    pub async fn added_violations(
        &self,
        project: &ProjectId,
        files: Vec<Rewritten>,
    ) -> Result<Vec<Violation>, CodeRecordError> {
        let rules = self.rules(project).await?;
        // A structure whose layers stand nowhere yet judges nothing.
        if !files
            .iter()
            .any(|f| rules.layout.layer_of(&f.path).is_some())
        {
            return Ok(Vec::new());
        }
        let changed: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
        let mut texts = Vec::new();
        let mut after = Vec::new();
        for file in &files {
            for (now, text) in [(true, &file.after), (false, &file.before)] {
                if let Some(text) = text {
                    texts.push((file.path.clone(), text.clone()));
                    after.push(now);
                }
            }
        }
        let read = self.code.imports_of(project, &changed, texts).await?;
        let (mut now, mut before, mut lost) = (Vec::new(), Vec::new(), Vec::new());
        for (read, is_now) in read.iter().zip(after) {
            let found = rules.judge(&read.found);
            if is_now {
                now.extend(found);
            } else {
                before.extend(found);
                lost.extend(read.unresolved.iter().map(|name| last(name)));
            }
        }
        let removed: Vec<&str> = (files.iter().filter(|f| f.after.is_none()))
            .map(|f| f.path.as_str())
            .collect();
        now.retain(|v| {
            let had = before.iter().any(|old| {
                let same_file = old.path == v.path
                    || (removed.contains(&old.path.as_str()) && last(&old.path) == last(&v.path));
                same_file && old.target == v.target
            });
            // The file it imports moved: the old text's name stands for nothing now.
            !had && !lost.contains(&last(&v.imports)) && v.exception.is_none()
        });
        Ok(now)
    }

    /// Puts an agent's request before the person, or answers the one that stands.
    pub async fn ask_exception(
        &self,
        project: &ProjectId,
        asked_by: &str,
        input: ExceptionInput,
    ) -> Result<StructureException, StandardsError> {
        self.standards.ask_exception(project, asked_by, input).await
    }

    pub async fn enforce(&self, project: &ProjectId) -> Result<Enforce, CodeRecordError> {
        Ok(self.standards.enforce(project).await?)
    }

    async fn rules(&self, project: &ProjectId) -> Result<Rules, CodeRecordError> {
        Ok(Rules {
            layout: self.design.layout(project).await?,
            exceptions: self.standards.exceptions(project).await?,
        })
    }
}

/// What an import or a path ends with, without an extension: `db` for `../data/db.js`,
/// `App\Data\db` and `app.data.db`.
fn last(name: &str) -> &str {
    let end = name.rsplit(['/', '\\', ':']).next().unwrap_or(name);
    if name.contains('/') {
        end.split('.').next().unwrap_or(end)
    } else {
        end.rsplit('.').next().unwrap_or(end)
    }
}

/// What a project's imports are judged by.
struct Rules {
    layout: ProjectLayout,
    exceptions: Vec<StructureException>,
}

impl Rules {
    fn judge(&self, uses: &[FileUse]) -> Vec<Violation> {
        // One file has one layer, however many imports name it.
        let mut layers: BTreeMap<&str, Option<LayerName>> = BTreeMap::new();
        let mut layer = |path| -> Option<LayerName> {
            (layers.entry(path))
                .or_insert_with(|| self.layout.layer_of(path))
                .clone()
        };
        let mut found = Vec::new();
        for used in uses {
            let Some(from) = layer(&used.path) else {
                continue;
            };
            // A package that stands in more than one layer names none of them.
            let to: Vec<_> = used.targets.iter().map(|t| layer(t)).collect();
            let (Some(Some(to)), true) = (to.first(), to.windows(2).all(|p| p[0] == p[1])) else {
                continue;
            };
            // Asked of a layer it may use, which hands it on: that layer answers for it.
            let through = used.through.as_deref().and_then(&mut layer);
            if self.layout.may_use(&from, to)
                || through.is_some_and(|named| self.layout.may_use(&from, &named))
            {
                continue;
            }
            let named = to.to_string();
            let covering = |state| {
                (self.exceptions.iter())
                    .find(|e| e.state == state && e.covers(&used.path, &named))
                    .cloned()
            };
            let exception = covering(ExceptionState::Granted);
            found.push(Violation {
                path: used.path.clone(),
                line: used.line,
                imports: used.name.clone(),
                target: used.targets[0].clone(),
                allowed: self
                    .layout
                    .allowed(&from)
                    .iter()
                    .map(LayerName::to_string)
                    .collect(),
                waits: exception.is_none() && covering(ExceptionState::Asked).is_some(),
                exception,
                to: to.clone(),
                from,
            });
        }
        found
    }
}
