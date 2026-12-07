//! Match a project-relative file against a task's declared write patterns.

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

/// A task's compiled write patterns. `*` stops at `/`, `**` crosses it.
pub struct WritePaths(GlobSet);

impl WritePaths {
    pub fn new(patterns: &[String]) -> Result<Self, String> {
        let mut set = GlobSetBuilder::new();
        for pattern in patterns {
            let glob = GlobBuilder::new(&pattern.replace('\\', "/"))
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
