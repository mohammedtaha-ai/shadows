//! One job: the code map's lines — what the project's files define now, by part
//! or folder, cut to a budget with what to ask for the rest.

use code_record::{CodeMap, MapFile, MapGroup};
use codebase::IndexState;

use super::budget::Budget;

/// The longest declaration one line shows, in characters.
const SIGNATURE_MAX: usize = 110;
/// The methods one type names.
const MEMBERS_MAX: usize = 8;

/// The map's text for a planning context, and what it cut.
pub(super) struct MapText {
    pub text: String,
    pub cuts: Vec<String>,
}

impl MapText {
    const HEADING: &str = "## Code map (what the project's files define now, from Shadows' index)";
    const USE: &str = "Do not open a file to learn what it holds or to find something: \
        code_where finds a name or a few words (\"report sending\"), code_outline lists a file or \
        a folder with signatures and lines. Open only the lines you must read.";
    const NONE: &str = "The project's folder holds no code yet.";
    const FILLING: &str = "Shadows is still reading the project's files; code_where and \
        code_outline answer from what is read so far.";
    const RECORDED: &str = "Every file with code is in the code record above.";

    /// `recorded`: the code record above already shows files.
    pub(super) fn of(map: &CodeMap, recorded: bool, budget: i64) -> Self {
        let mut lines = vec![Self::HEADING.to_string()];
        let filling = matches!(map.index, IndexState::Indexing { .. });
        if map.groups.is_empty() {
            lines.push(
                match (filling, recorded) {
                    (true, _) => Self::FILLING,
                    (false, true) => Self::RECORDED,
                    (false, false) => Self::NONE,
                }
                .into(),
            );
            return Self {
                text: format!("\n\n{}", lines.join("\n")),
                cuts: Vec::new(),
            };
        }
        lines.push(Self::USE.into());
        if filling {
            lines.push(Self::FILLING.into());
        }
        let mut left = budget - Budget::estimate(&lines.join("\n"));
        // The smallest groups are given their room first, and what they leave goes
        // to the rest, so one big folder never pushes the others out.
        let mut order: Vec<usize> = (0..map.groups.len()).collect();
        order.sort_by_key(|&i| (Self::whole(&map.groups[i], false).chars().count(), i));
        let mut texts = vec![String::new(); map.groups.len()];
        let mut cuts = vec![None; map.groups.len()];
        for (done, &i) in order.iter().enumerate() {
            let share = left / (order.len() - done) as i64;
            let (text, cut) = Self::group(&map.groups[i], share);
            left -= Budget::estimate(&text) + 1;
            (texts[i], cuts[i]) = (text, cut);
        }
        lines.extend(texts.into_iter().filter(|t| !t.is_empty()));
        Self {
            text: format!("\n\n{}", lines.join("\n")),
            cuts: Self::said(cuts.into_iter().flatten().collect()),
        }
    }

    /// Many cut folders are one marker: a line each would cost what the cut saved.
    fn said(cuts: Vec<(usize, String)>) -> Vec<String> {
        const NAMED: usize = 6;
        let mut said: Vec<String> = cuts
            .iter()
            .take(NAMED)
            .map(|(files, folder)| format!("{files} files under {folder} · code_outline {folder}"))
            .collect();
        if cuts.len() > NAMED {
            let files: usize = cuts[NAMED..].iter().map(|(files, _)| files).sum();
            said.push(format!(
                "{files} files in {} more folders · code_outline with a folder",
                cuts.len() - NAMED
            ));
        }
        said
    }

    /// One group within `share`: its declarations if they fit, else its names, else
    /// the names of the files that say most.
    fn group(group: &MapGroup, share: i64) -> (String, Option<(usize, String)>) {
        for signatures in [true, false] {
            let text = Self::whole(group, signatures);
            if Budget::estimate(&text) <= share {
                return (text, None);
            }
        }
        let folder = if group.folder.is_empty() {
            "."
        } else {
            &group.folder
        };
        let mut kept: Vec<&MapFile> = Vec::new();
        let mut spent = Budget::estimate(&Self::heading(group));
        for file in &group.files {
            let cost = Budget::estimate(&Self::names(file, &group.folder)) + 1;
            if spent + cost > share {
                break;
            }
            spent += cost;
            kept.push(file);
        }
        let cut = group.files.len() - kept.len();
        kept.sort_by(|a, b| a.path.cmp(&b.path));
        let mut lines = vec![Self::heading(group)];
        lines.extend(kept.into_iter().map(|f| Self::names(f, &group.folder)));
        (lines.join("\n"), Some((cut, folder.to_string())))
    }

    fn heading(group: &MapGroup) -> String {
        match &group.part_id {
            Some(id) => format!("Part {} ({id}) in {}/", group.title, group.folder),
            None if group.folder.is_empty() => "Top folder".into(),
            None => format!("{}/", group.folder),
        }
    }

    fn whole(group: &MapGroup, signatures: bool) -> String {
        let mut files: Vec<&MapFile> = group.files.iter().collect();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let mut lines = vec![Self::heading(group)];
        for file in files {
            if signatures {
                lines.push(Self::declared(file, &group.folder));
            } else {
                lines.push(Self::names(file, &group.folder));
            }
        }
        lines.join("\n")
    }

    /// A file's path inside its group's folder, which the heading names.
    fn short<'f>(file: &'f MapFile, folder: &str) -> &'f str {
        file.path
            .strip_prefix(folder)
            .map_or(file.path.as_str(), |rest| rest.trim_start_matches('/'))
    }

    /// The file, then each declaration on its own line.
    fn declared(file: &MapFile, folder: &str) -> String {
        let doc = file
            .doc
            .as_ref()
            .map(|d| format!(" — {d}"))
            .unwrap_or_default();
        let mut lines = vec![format!("  {}{doc}", Self::short(file, folder))];
        for symbol in &file.symbols {
            let shown = if symbol.kind == "route" {
                &symbol.name
            } else {
                &symbol.signature
            };
            let mut line: String = shown.chars().take(SIGNATURE_MAX).collect();
            if shown.chars().count() > SIGNATURE_MAX {
                line.push('…');
            }
            lines.push(format!("    {line}{}", Self::members(&symbol.members)));
        }
        lines.join("\n")
    }

    /// The file and its names on one line.
    fn names(file: &MapFile, folder: &str) -> String {
        const NAMES_MAX: usize = 10;
        let mut names: Vec<String> = (file.symbols.iter())
            .take(NAMES_MAX)
            .map(|s| format!("{}{}", s.name, Self::members(&s.members)))
            .collect();
        if file.symbols.len() > NAMES_MAX {
            names.push(format!("+{}", file.symbols.len() - NAMES_MAX));
        }
        format!("  {}: {}", Self::short(file, folder), names.join(", "))
    }

    fn members(members: &[String]) -> String {
        if members.is_empty() {
            return String::new();
        }
        let mut shown = members[..members.len().min(MEMBERS_MAX)].join(", ");
        if members.len() > MEMBERS_MAX {
            shown.push_str(&format!(", +{}", members.len() - MEMBERS_MAX));
        }
        format!(" {{{shown}}}")
    }
}
