//! One job: what the functions of some files do, in few words, for whoever is about to work on
//! them: the text a done task recorded for the code as it is, else the function's own comment.

use std::path::Path;

use codebase::{Codebase, Definition};
use core_projects::ProjectId;

use crate::store::{Detail, SymbolRow};
use crate::{CodeRecord, CodeRecordError, WrittenFor};

/// The most characters of texts and signatures one answer holds.
const CHARS_MAX: usize = 12_000;

/// Functions and types of some files, best first, and how many did not fit.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Described {
    pub symbols: Vec<DescribedSymbol>,
    /// Those left out for length, or for having no text: `code_outline` lists them.
    pub left_out: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DescribedSymbol {
    /// `Class.method` for a method.
    pub name: String,
    /// `path:first-last`.
    pub at: String,
    pub signature: String,
    pub does: String,
    /// `this_code`, or `other_code` when its code changed since a task described it; absent when
    /// `does` is the comment in the code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written_for: Option<WrittenFor>,
}

impl CodeRecord {
    /// What is defined in `paths` and does something a reader can be told, as `folder` holds it,
    /// or the project's own folder. `named`, the contract's own symbols by path and name, come
    /// first; then the files in the order given, each one's shared symbols from the top.
    pub async fn described(
        &self,
        project: &ProjectId,
        folder: Option<&Path>,
        paths: &[String],
        named: &[(String, String)],
    ) -> Result<Described, CodeRecordError> {
        let paths: Vec<String> = (paths.iter())
            .filter(|path| Codebase::reads_symbols(path))
            .cloned()
            .collect();
        let detail = self.store.files_detail(project, &paths).await?;
        let (mut first, mut rest) = (Vec::new(), Vec::new());
        let mut left_out = 0;
        for path in &paths {
            let now = self.code.file_definitions(project, folder, path).await;
            for found in now.iter().filter(|found| !found.symbol.test) {
                let name = Self::full_name(found);
                let asked = (named.iter())
                    .any(|(at, want)| at == path && Self::defined(&now, want) == Some(found));
                if !asked && !found.symbol.public {
                    continue;
                }
                let text = Self::text_for(&detail, path, &name, Some(found)).or_else(|| {
                    // A contract may name a method of an only class without its class.
                    Self::text_for(&detail, path, &found.symbol.name, Some(found))
                });
                let (does, written_for) = match text {
                    Some((row, written_for)) => (Self::behavior(row)?.join(" "), written_for),
                    None => (found.symbol.doc.clone().unwrap_or_default(), None),
                };
                if does.is_empty() {
                    left_out += usize::from(!asked);
                    continue;
                }
                let symbol = DescribedSymbol {
                    name,
                    at: format!("{path}:{}-{}", found.symbol.line, found.symbol.end_line),
                    signature: found.symbol.signature.clone(),
                    does,
                    written_for,
                };
                match asked {
                    true => first.push(symbol),
                    false => rest.push(symbol),
                }
            }
        }
        let mut symbols = Vec::new();
        let mut chars = 0;
        for symbol in first.into_iter().chain(rest) {
            let long = symbol.name.len() + symbol.at.len() + symbol.signature.len();
            chars += long + symbol.does.len();
            if chars > CHARS_MAX {
                left_out += 1;
            } else {
                symbols.push(symbol);
            }
        }
        Ok(Described { symbols, left_out })
    }

    /// `Class.method`, as a contract names it, or the bare name at the top of a file.
    fn full_name(found: &Definition) -> String {
        match found.symbol.parent.as_deref() {
            Some(parent) => {
                let class = parent.rsplit('.').next().unwrap_or(parent);
                format!("{class}.{}", found.symbol.name)
            }
            None => found.symbol.name.clone(),
        }
    }

    /// The record's text of the symbol `name` in `path`: the one written for the code it has
    /// `now`, else the last recorded.
    pub(crate) fn text_for<'a>(
        detail: &'a Detail,
        path: &str,
        name: &str,
        now: Option<&Definition>,
    ) -> Option<(&'a SymbolRow, Option<WrittenFor>)> {
        let mut rows = (detail.symbols.iter()).filter(|row| row.path == path && row.name == name);
        let last = rows.clone().next()?;
        let code = now.map(|found| found.fingerprint.as_str());
        let of_this_code = rows.find(|row| code.is_some() && row.fingerprint.as_deref() == code);
        Some(match (of_this_code, code, &last.fingerprint) {
            (Some(row), ..) => (row, Some(WrittenFor::ThisCode)),
            (None, Some(_), Some(_)) => (last, Some(WrittenFor::OtherCode)),
            _ => (last, None),
        })
    }

    /// The `behavior` lines of a recorded contract's symbol.
    pub(crate) fn behavior(row: &SymbolRow) -> Result<Vec<String>, CodeRecordError> {
        let contract: serde_json::Value = serde_json::from_str(&row.contract_json)?;
        let lines = contract.get("behavior").and_then(|lines| lines.as_array());
        Ok(lines
            .into_iter()
            .flatten()
            .filter_map(|line| line.as_str().map(str::to_string))
            .collect())
    }
}
