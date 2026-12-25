//! One job: what a reader is sent of its area, and what the Planner is told when the
//! readers are done.

use std::collections::BTreeMap;

use codebase::{CodeArea, Survey};
use core_intake::{IntakeArea, ReadingState};

const FILES_MAX: usize = 160;
const NAMES_MAX: usize = 8;
const USES_MAX: usize = 24;

/// Its files with what each defines, and the folders on both sides of its imports.
pub(crate) fn area(
    number: u32,
    of: usize,
    area: &CodeArea,
    defined: &BTreeMap<String, Vec<String>>,
    survey: &Survey,
) -> String {
    let own: Vec<_> = (defined.iter())
        .filter(|(path, _)| area.holds(path))
        .collect();
    let mut text = format!(
        "Your area is {number} of {of}: {} ({} files, {} KB).\n\nFiles, with what each defines:\n",
        area.title,
        own.len(),
        area.bytes.div_ceil(1024),
    );
    for (path, names) in own.iter().take(FILES_MAX) {
        let shown: Vec<&str> = names.iter().take(NAMES_MAX).map(String::as_str).collect();
        let more = names.len().saturating_sub(NAMES_MAX);
        text.push_str(path);
        if !shown.is_empty() {
            text.push_str(&format!(": {}", shown.join(", ")));
        }
        if more > 0 {
            text.push_str(&format!(" and {more} more"));
        }
        text.push('\n');
    }
    if own.len() > FILES_MAX {
        text.push_str(&format!(
            "and {} more files: code_outline lists them.\n",
            own.len() - FILES_MAX
        ));
    }
    let inside =
        |folder: &str| area.holds(&format!("{folder}/x")) || (folder.is_empty() && area.holds("x"));
    let uses: Vec<String> = (survey.uses.iter())
        .filter(|used| inside(&used.from) != inside(&used.to))
        .take(USES_MAX)
        .map(|used| {
            format!(
                "{} uses {} ({})",
                name(&used.from),
                name(&used.to),
                used.count
            )
        })
        .collect();
    if !uses.is_empty() {
        text.push_str(&format!("\nAcross its edge:\n{}\n", uses.join("\n")));
    }
    text.push_str("\nRead it and answer with area_report.");
    text
}

fn name(folder: &str) -> &str {
    if folder.is_empty() {
        "the project folder"
    } else {
        folder
    }
}

/// The Planner's message once nothing is left to read.
pub(crate) fn done(areas: &[IntakeArea]) -> String {
    let read: Vec<&IntakeArea> = areas
        .iter()
        .filter(|a| a.state == ReadingState::Read)
        .collect();
    let mut text = format!(
        "[Shadows] The project's code is read: {} of {} areas.\n",
        read.len(),
        areas.len()
    );
    for area in areas {
        match (&area.report, area.state) {
            (Some(report), ReadingState::Read) => text.push_str(&format!(
                "{}. {} ({} files): {} [{} flows, {} tables, {} screens, {} risks]\n",
                area.number,
                area.title,
                area.files,
                cut(&report.purpose, 360),
                report.flows.len(),
                report.tables.len(),
                report.screens.len(),
                report.risks.len(),
            )),
            _ => text.push_str(&format!(
                "{}. {}: not read, {}\n",
                area.number,
                area.title,
                area.reason.as_deref().unwrap_or("no reason recorded"),
            )),
        }
    }
    text.push_str(if read.is_empty() {
        "Tell the person why, and try again with intake_run when they want it."
    } else {
        "guide intake says what comes now: intake_get gives the areas whole, intake_report \
         takes your report, and the person chooses."
    });
    text
}

pub(crate) fn cut(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}
