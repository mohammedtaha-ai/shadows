//! One job: what one project file defines as it stands on disk now, read by its
//! grammar and not from the stored index, which may be a scan behind.

use std::path::Path;

use shadows_index::Language;

use crate::model::CodeSymbol;
use crate::text_file::FileContent;
use crate::{Codebase, CodebaseError};
use core_projects::ProjectId;

impl Codebase {
    /// The definitions of the file at `path`, in file order; `None` when it cannot
    /// say: the index reads no code in that language, or the file is not there, is
    /// too large, is not text or holds secrets. A path outside the project, under
    /// `.git` or through a link is refused. An empty answer is no proof that a
    /// name is absent: a generated file gives none.
    pub async fn definitions(
        &self,
        project: &ProjectId,
        path: &str,
    ) -> Result<Option<Vec<CodeSymbol>>, CodebaseError> {
        let dir = self.edited_folder(project).await?;
        self.definitions_in(&dir, path).await
    }

    /// `definitions` in the folder `dir` that a work has of its own, the project's elsewhere.
    pub async fn definitions_in(
        &self,
        dir: &Path,
        path: &str,
    ) -> Result<Option<Vec<CodeSymbol>>, CodebaseError> {
        let path = Codebase::person_path(path)?;
        // A style sheet's `class` is a selector, not code.
        let language =
            Language::of(&path).filter(|l| l.has_symbols() && !matches!(l.name(), "css" | "scss"));
        let Some(language) = language else {
            return Ok(None);
        };
        let dir = dir.to_path_buf();
        let read = tokio::task::spawn_blocking(move || {
            let file = Codebase::open(&dir, &path)?.file;
            let FileContent::Text { text, .. } = file.content else {
                return Ok(None);
            };
            let symbols = language.read(&file.path, &text).symbols.into_iter();
            let symbols = symbols.map(|s| CodeSymbol {
                path: file.path.clone(),
                name: s.name,
                kind: s.kind.to_string(),
                parent: s.parent,
                line: s.line,
                end_line: s.end_line,
                signature: s.signature,
                doc: s.doc,
                public: s.public,
                test: s.test,
            });
            Ok(Some(symbols.collect()))
        });
        read.await.map_err(Codebase::stopped)?
    }
}
