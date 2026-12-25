//! One job: whether a path meets a person's pattern, as Windows compares names.
//!
//! `KEYS\Prod.PEM`, `keys/prod.pem` and `keys/./prod.pem.` are one file there, so they are one
//! path here on every system. A path that climbs out of the folder meets no pattern honestly:
//! the caller decides what that means for its rule.
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

pub(crate) struct Patterns {
    /// Each pattern of the set with the one the person wrote.
    written: Vec<String>,
    set: GlobSet,
}

/// What a path is to a set of patterns.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Met<'a> {
    By(&'a str),
    None,
    /// The path leads outside, or names nothing.
    Outside,
}

/// `path` as one spelling: lower case, `/`, no `.` step, and each name without the ending dots,
/// spaces and `:stream` Windows ignores. None when it is not below the folder, or names nothing.
fn normal(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    if path.starts_with('/') || path.as_bytes().get(1) == Some(&b':') {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => {
                let name = part.split(':').next().unwrap_or_default();
                let name = name.trim_end_matches(['.', ' ']).to_lowercase();
                if name.is_empty() {
                    return None;
                }
                parts.push(name);
            }
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// A path below a folder, kept as the person wrote it but for its separators: relative, and
/// without a step that leaves the folder.
pub(crate) fn below(path: &str) -> Result<String, String> {
    let text = path.trim().replace('\\', "/");
    let kept: Vec<&str> = text
        .split('/')
        .filter(|part| !matches!(*part, "" | "."))
        .collect();
    if text.starts_with('/') || text.contains(':') || kept.contains(&"..") {
        return Err(format!("`{path}` is not a path inside the project"));
    }
    if kept.is_empty() {
        return Err("a path cannot be empty".into());
    }
    Ok(kept.join("/"))
}

impl Patterns {
    /// Patterns that hold wherever the name appears: `keys` is every folder of that name and
    /// all in it.
    pub(crate) fn anywhere(patterns: &[String]) -> Result<Self, String> {
        Self::build(patterns, &["", "**/"])
    }

    /// Our own list of names, each of them a pattern.
    pub(crate) fn listed(patterns: &[&str]) -> Option<Self> {
        let patterns: Vec<String> = patterns.iter().map(|p| p.to_string()).collect();
        Self::anywhere(&patterns).ok()
    }

    /// Patterns read from the folder's top, as a task's `writes` are.
    pub(crate) fn from_top(patterns: &[String]) -> Result<Self, String> {
        Self::build(patterns, &[""])
    }

    fn build(patterns: &[String], before: &[&str]) -> Result<Self, String> {
        let mut set = GlobSetBuilder::new();
        let mut written = Vec::new();
        for pattern in patterns {
            let clean = below(pattern)?.to_lowercase();
            for before in before {
                for after in ["", "/**"] {
                    let glob = GlobBuilder::new(&format!("{before}{clean}{after}"))
                        .literal_separator(true)
                        .build()
                        .map_err(|error| format!("`{pattern}` is not a pattern: {error}"))?;
                    set.add(glob);
                    written.push(pattern.clone());
                }
            }
        }
        let set = set.build().map_err(|error| error.to_string())?;
        Ok(Self { written, set })
    }

    pub(crate) fn meet(&self, path: &str) -> Met<'_> {
        let Some(path) = normal(path) else {
            return Met::Outside;
        };
        match self.set.matches(&path).first() {
            Some(at) => Met::By(&self.written[*at]),
            None => Met::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Met, Patterns, below};

    fn all(patterns: &[&str]) -> Vec<String> {
        patterns.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn one_file_has_one_answer_however_it_is_spelled() {
        let rules = Patterns::anywhere(&all(&["Config\\Prod", "*.pem"])).unwrap();
        for path in [
            "config/prod",
            "CONFIG\\PROD\\db.json",
            "site/config/prod/a/b",
            "site/./x/../Config/prod./a",
            "keys/Server.PEM",
            "keys/server.pem ",
            "keys/server.pem::$DATA",
        ] {
            assert!(matches!(rules.meet(path), Met::By(_)), "{path}");
        }
        for path in ["config/product", "config/dev/prod.txt", "pem"] {
            assert_eq!(rules.meet(path), Met::None, "{path}");
        }
        for path in [
            "../config/prod",
            "a/../../b",
            "/config",
            "C:\\x",
            "",
            ".",
            "...",
        ] {
            assert_eq!(rules.meet(path), Met::Outside, "{path}");
        }
    }

    #[test]
    fn a_pattern_from_the_top_does_not_reach_a_folder_of_the_same_name_below() {
        let rules = Patterns::from_top(&all(&["src/*.rs", "docs"])).unwrap();
        assert!(matches!(rules.meet("SRC\\a.rs"), Met::By("src/*.rs")));
        assert!(matches!(rules.meet("docs/deep/a.md"), Met::By("docs")));
        assert_eq!(rules.meet("src/deep/a.rs"), Met::None);
        assert_eq!(rules.meet("web/docs/a.md"), Met::None);
        assert_eq!(rules.meet("docs/../src/deep/a.rs"), Met::None);
    }

    #[test]
    fn a_pattern_that_leaves_the_project_is_refused() {
        for bad in ["..", "a/../../b", "/etc", "C:\\keys", "", "./"] {
            assert!(below(bad).is_err(), "{bad}");
            assert!(Patterns::from_top(&all(&[bad])).is_err(), "{bad}");
        }
        assert!(Patterns::anywhere(&all(&["keys/[a"])).is_err());
        assert_eq!(below(".\\keys\\prod\\").unwrap(), "keys/prod");
    }
}
