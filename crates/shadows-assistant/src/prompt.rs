//! One job: what the model is told before the conversation: who it is, and its skills.
use std::path::{Path, PathBuf};

const SYSTEM: &str = include_str!("../assets/system.md");

/// One skill of the agent's folder: `skills/<name>/SKILL.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Skill {
    pub(crate) name: String,
    pub(crate) about: String,
    pub(crate) file: PathBuf,
}

/// Fixed for a session, so what the provider caches of it stays good.
pub(crate) fn system(home: &Path, append: Option<&str>, skills: &[Skill]) -> String {
    let mut text = SYSTEM.trim_end().to_owned();
    if let Ok(own) = std::fs::read_to_string(home.join("CLAUDE.md"))
        && !own.trim().is_empty()
    {
        text.push_str("\n\n## Who you are, in the person's words\n\n");
        text.push_str(own.trim());
    }
    if !skills.is_empty() {
        text.push_str(
            "\n\n## Your skills\n\nRead a skill with the `skill` tool before work it covers.\n",
        );
        for skill in skills {
            text.push_str(&format!("\n- {}: {}", skill.name, skill.about));
        }
    }
    if let Some(append) = append.filter(|text| !text.trim().is_empty()) {
        text.push_str("\n\n");
        text.push_str(append.trim());
    }
    text
}

/// The time goes with each message and not in the system text, which must not change.
pub(crate) fn now() -> String {
    jiff::Zoned::now()
        .strftime("[Shadows] It is now %A %Y-%m-%d %H:%M (%Z).")
        .to_string()
}

pub(crate) fn skills(home: &Path) -> Vec<Skill> {
    let mut found: Vec<Skill> = std::fs::read_dir(home.join("skills"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|folder| {
            let file = folder.path().join("SKILL.md");
            let text = std::fs::read_to_string(&file).ok()?;
            Some(Skill {
                name: folder.file_name().to_string_lossy().into_owned(),
                about: description(&text),
                file,
            })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// The `description` of a skill's front matter, folded lines joined.
fn description(text: &str) -> String {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") {
        return String::new();
    }
    let mut about: Option<String> = None;
    for line in lines.take_while(|line| line.trim() != "---") {
        match (&mut about, line.strip_prefix("description:")) {
            (None, Some(rest)) => {
                let rest = rest.trim().trim_matches(['"', '\'']);
                let folded = matches!(rest, ">" | ">-" | "|" | "|-");
                about = Some(if folded { String::new() } else { rest.into() });
            }
            (Some(held), None) if line.starts_with([' ', '\t']) => {
                if !held.is_empty() {
                    held.push(' ');
                }
                held.push_str(line.trim());
            }
            (Some(_), _) => break,
            _ => {}
        }
    }
    about.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skill_is_known_by_its_front_matter() {
        assert_eq!(
            description("---\nname: a\ndescription: >\n  One\n  two\nx: y\n---\n"),
            "One two"
        );
        assert_eq!(
            description("---\ndescription: \"Plain\"\n---\nBody"),
            "Plain"
        );
        assert_eq!(description("# No front matter"), "");
    }
}
