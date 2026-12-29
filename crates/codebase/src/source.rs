//! Current project text, independent of the language server and its index.
use crate::{Codebase, CodebaseError};
use core_projects::ProjectId;
use serde_json::Value;
use std::io::Read;

const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_PAGE: usize = 32768;

/// Some lines of one file as it is now.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct SourcePage {
    pub file: String,
    /// One-based, as an editor counts.
    pub start_line: usize,
    pub end_line: usize,
    pub text: String,
    /// The file goes on after `end_line`, or its last line here was cut.
    pub truncated: bool,
    pub digest: String,
}

impl Codebase {
    pub async fn read_source(
        &self,
        project: &ProjectId,
        file: &str,
        start_line: usize,
        line_count: usize,
    ) -> Result<SourcePage, CodebaseError> {
        let dir = self.folder(project).await.ok_or_else(|| {
            CodebaseError::InvalidCommand("Source is missing, excluded or unreadable.".into())
        })?;
        Self::read_source_in(dir, file, start_line, line_count).await
    }

    /// `read_source` of the folder `dir`: the project's own, or a worktree of it.
    pub async fn read_source_in(
        dir: std::path::PathBuf,
        file: &str,
        start_line: usize,
        line_count: usize,
    ) -> Result<SourcePage, CodebaseError> {
        if start_line == 0 || !(1..=200).contains(&line_count) {
            return Err(CodebaseError::InvalidCommand(
                "Use one-based lines and request 1 to 200 lines.".into(),
            ));
        }
        let invalid =
            || CodebaseError::InvalidCommand("Source is missing, excluded or unreadable.".into());
        let file = Self::inside(file)?;
        let path = Self::checked_path(&dir, &file, false).await?;
        tokio::task::spawn_blocking(move || {
            if Self::listed_now(&dir, std::slice::from_ref(&file)).is_empty() {
                return Err(invalid());
            }
            let source = Self::read_text_source(path).ok_or_else(invalid)?;
            let digest =
                core_db::CommandContext::fingerprint("source", &Value::String(source.clone()));
            let mut lines = source.split_inclusive('\n').skip(start_line - 1).peekable();
            let mut text = String::new();
            let mut end_line = start_line - 1;
            let mut partial = false;
            for line in lines.by_ref().take(line_count) {
                let room = MAX_PAGE - text.len();
                let boundary = line.floor_char_boundary(room.min(line.len()));
                if boundary > 0 {
                    text.push_str(&line[..boundary]);
                    end_line += 1;
                }
                if boundary < line.len() {
                    partial = true;
                    break;
                }
            }
            Ok(SourcePage {
                file,
                start_line,
                end_line,
                text,
                truncated: partial || lines.peek().is_some(),
                digest,
            })
        })
        .await
        .map_err(|_| invalid())?
    }
}

impl Codebase {
    pub(super) fn read_text_source(path: std::path::PathBuf) -> Option<String> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(MAX_FILE + 1).read_to_end(&mut bytes))
            .ok()?;
        if bytes.len() as u64 > MAX_FILE || bytes.contains(&0) {
            return None;
        }
        String::from_utf8(bytes).ok()
    }
}
