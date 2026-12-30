//! Automatic landing is narrower than a person's explicit merge decision.
use crate::{BranchFile, FileChange, Runs, RunsError, git::Git, store::places::Place};

fn sensitive(file: &BranchFile) -> bool {
    let path = file.path.to_ascii_lowercase();
    matches!(file.change, FileChange::Deleted)
        || file.added.is_none()
        || file.removed.is_none()
        || path.split('/').any(|part| {
            part.starts_with(".env")
                || matches!(
                    part,
                    ".github"
                        | "composer.json"
                        | "composer.lock"
                        | "pubspec.yaml"
                        | "pubspec.lock"
                        | "go.mod"
                        | "go.sum"
                        | "go.work"
                        | "go.work.sum"
                        | "cargo.lock"
                        | "cargo.toml"
                        | "build.rs"
                        | "package.json"
                        | "package-lock.json"
                        | "pnpm-lock.yaml"
                        | "yarn.lock"
                )
                || part.ends_with(".sql")
        })
        || path
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|part| {
                matches!(
                    part,
                    "auth"
                        | "authentication"
                        | "authorization"
                        | "permissions"
                        | "secrets"
                        | "billing"
                        | "payments"
                        | "payment"
                        | "migration"
                        | "migrations"
                        | "deploy"
                )
            })
}

impl Runs {
    pub(crate) async fn check_automatic(
        &self,
        place: &Place,
        git: &Git,
        from: &str,
        tip: &str,
        ci_passed: bool,
    ) -> Result<(), RunsError> {
        let files = git
            .changed_between(from, tip)
            .await
            .map_err(RunsError::BranchRefused)?;
        if files.is_empty()
            || files.len() > 30
            || files.iter().any(sensitive)
            || files
                .iter()
                .map(|f| {
                    u64::from(f.added.unwrap_or_default())
                        + u64::from(f.removed.unwrap_or_default())
                })
                .sum::<u64>()
                > 1000
        {
            return Err(RunsError::BranchRefused(
                "Review this change before merging. It is \
                sensitive, large, destructive or could not be measured."
                    .into(),
            ));
        }
        if !ci_passed && !self.inner.store.passed_at(place, tip).await? {
            return Err(RunsError::BranchRefused(
                "No passing command check on this revision. Recheck or review and merge manually."
                    .into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_review_paths_from_ordinary_edits() {
        let mut f = BranchFile {
            path: "src/display.rs".into(),
            change: FileChange::Modified,
            added: Some(1),
            removed: Some(0),
        };
        assert!(!sensitive(&f));
        for path in [
            "a/.env.local",
            "db/migrations/v1",
            "API/Auth.ts",
            "billing/fees.rs",
            ".github/workflows/test.yml",
            "web/package.json",
            "api/composer.lock",
            "mobile/pubspec.yaml",
            "backend/go.mod",
        ] {
            f.path = path.into();
            assert!(sensitive(&f));
        }
        f.path = "src/display.rs".into();
        f.change = FileChange::Deleted;
        assert!(sensitive(&f));
        f.change = FileChange::Added;
        f.added = None;
        assert!(sensitive(&f));
    }
}
