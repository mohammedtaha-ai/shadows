//! Match a project-relative file against a task's declared write patterns.

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

/// A task's compiled write patterns. `*` stops at `/`, `**` crosses it.
pub struct WritePaths(GlobSet);

impl WritePaths {
    pub fn new(patterns: &[String]) -> Result<Self, String> {
        let mut set = GlobSetBuilder::new();
        for pattern in patterns {
            // `./src/**` names what `src/**` does; the files matched never start with `./`.
            let spelled = pattern.replace('\\', "/");
            let glob = GlobBuilder::new(spelled.trim_start_matches("./"))
                .literal_separator(true)
                .build()
                .map_err(|error| format!("{pattern}: {error}"))?;
            set.add(glob);
        }
        set.build().map(Self).map_err(|error| error.to_string())
    }

    pub fn admits(&self, path: &str) -> bool {
        self.0.is_match(path.replace('\\', "/"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_from_the_project_folder_admits_its_own_files() {
        let paths = WritePaths::new(&["./src/**".into()]).unwrap();
        assert!(paths.admits("src/main.rs"));
        assert!(!paths.admits("docs/main.rs"));
    }
}
