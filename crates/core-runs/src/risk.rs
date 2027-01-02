//! Automatic landing is narrower than a person's explicit merge decision.
use crate::{
    BranchFile, FileChange, Runs, RunsError, finish::Step, git::Git, store::places::Place,
};

/// A folder or a file that decides what is installed, built or run, by its name in lower case.
fn decides_the_build(part: &str) -> bool {
    matches!(
        part,
        ".github"
            | ".gitlab-ci.yml"
            | "dockerfile"
            // JavaScript
            | "package.json"
            | "package-lock.json"
            | "npm-shrinkwrap.json"
            | "pnpm-lock.yaml"
            | "pnpm-workspace.yaml"
            | "yarn.lock"
            | "bun.lock"
            | "bun.lockb"
            | "deno.json"
            | "deno.lock"
            | ".npmrc"
            // Rust
            | ".cargo"
            | "cargo.toml"
            | "cargo.lock"
            | "build.rs"
            | "rust-toolchain"
            | "rust-toolchain.toml"
            // PHP, Dart and Go
            | "composer.json"
            | "composer.lock"
            | "pubspec.yaml"
            | "pubspec.lock"
            | "go.mod"
            | "go.sum"
            | "go.work"
            | "go.work.sum"
            // Python
            | "pyproject.toml"
            | "uv.lock"
            | "poetry.lock"
            | "pdm.lock"
            | "pipfile"
            | "pipfile.lock"
            | "setup.py"
            | "setup.cfg"
            // Ruby
            | "gemfile"
            | "gemfile.lock"
            // JVM
            | "pom.xml"
            | "build.gradle"
            | "build.gradle.kts"
            | "settings.gradle"
            | "settings.gradle.kts"
            | "gradle.properties"
            | "gradle.lockfile"
            | "libs.versions.toml"
            | "gradle-wrapper.properties"
            // .NET and Apple
            | "packages.lock.json"
            | "nuget.config"
            | "podfile"
            | "podfile.lock"
            | "package.swift"
            | "package.resolved"
    ) || part.starts_with(".env")
        || part.starts_with("dockerfile.")
        || [".sql", ".csproj", ".dockerfile"]
            .iter()
            .any(|end| part.ends_with(end))
        || part.starts_with("requirements") && part.ends_with(".txt")
        || (part.starts_with("compose.") || part.starts_with("docker-compose"))
            && (part.ends_with(".yml") || part.ends_with(".yaml"))
}

/// Whether `path` decides what is installed, how all is built, or the shape of the database.
pub(crate) fn decides_all(path: &str) -> bool {
    (path.to_ascii_lowercase().split('/')).any(decides_the_build)
        || (words(path).iter()).any(|word| matches!(word.as_str(), "migration" | "migrations"))
}

/// The words of a path as it is written, in lower case: `APIAuth2Service` is `api`, `auth` and
/// `service`.
fn words(path: &str) -> Vec<String> {
    let letters: Vec<char> = path.chars().collect();
    let mut words = vec![String::new()];
    for (at, &letter) in letters.iter().enumerate() {
        if !letter.is_alphabetic() {
            words.push(String::new());
            continue;
        }
        let before = at.checked_sub(1).map(|at| letters[at]);
        let after = letters.get(at + 1);
        if letter.is_uppercase()
            && before.is_some_and(|before| {
                before.is_lowercase()
                    || before.is_uppercase() && after.is_some_and(|after| after.is_lowercase())
            })
        {
            words.push(String::new());
        }
        if let Some(word) = words.last_mut() {
            word.extend(letter.to_lowercase());
        }
    }
    words
}

fn sensitive(file: &BranchFile) -> bool {
    matches!(file.change, FileChange::Deleted)
        || file.added.is_none()
        || file.removed.is_none()
        || (file.path.to_ascii_lowercase().split('/')).any(decides_the_build)
        || words(&file.path).iter().any(|word| {
            matches!(
                word.as_str(),
                "auth"
                    | "authenticate"
                    | "authentication"
                    | "authorize"
                    | "authorization"
                    | "oauth"
                    | "permission"
                    | "permissions"
                    | "secret"
                    | "secrets"
                    | "credential"
                    | "credentials"
                    | "password"
                    | "passwords"
                    | "billing"
                    | "payment"
                    | "payments"
                    | "migration"
                    | "migrations"
                    | "deploy"
                    | "deployment"
            )
        })
}

impl Runs {
    /// Exercise the same automatic merge decision as a green pull request without a remote.
    #[cfg(feature = "test-support")]
    pub async fn automatic_after_ci_for_test(
        &self,
        attempt: &crate::AttemptId,
    ) -> Result<bool, RunsError> {
        let place = self
            .inner
            .store
            .place_of(attempt)
            .await?
            .ok_or(RunsError::NotFound)?;
        let git = Git::at(&self.folder(&place.project()).await?);
        let head = git.commit(&place.tip()).await.ok_or(RunsError::NotGit)?;
        Ok(matches!(
            self.check_automatic(&place, &git, &place.base_sha, &head, true)
                .await?,
            Step::Ready
        ))
    }

    pub(crate) async fn check_automatic(
        &self,
        place: &Place,
        git: &Git,
        from: &str,
        tip: &str,
        ci_passed: bool,
    ) -> Result<Step, RunsError> {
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
        if self.inner.store.deferred_at(place, tip).await? {
            if self.recheck_branch(place, tip).await? {
                return Ok(Step::Waits);
            }
            return Err(RunsError::BranchRefused(
                "Deferred checks have not passed on this revision. Recheck before merging.".into(),
            ));
        }
        if !ci_passed && !self.inner.store.passed_at(place, tip).await? {
            return Err(RunsError::BranchRefused(
                "No passing command check on this revision. Recheck or review and merge manually."
                    .into(),
            ));
        }
        Ok(Step::Ready)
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
            "app/Http/Controllers/AuthController.php",
            "src/PaymentService.ts",
            "src/APIAuth.kt",
            "src/OAuth2Service.java",
            "lib/userPermissions.dart",
            "backend/requirements-dev.txt",
            "Dockerfile",
            "docker-compose.prod.yml",
            "Gemfile.lock",
        ] {
            f.path = path.into();
            assert!(sensitive(&f), "{path}");
        }
        for path in [
            "src/author.rs",
            "src/AuthorCard.tsx",
            "src/authoring/Page.tsx",
            "src/tokens.css",
            "docs/requirements.md",
        ] {
            f.path = path.into();
            assert!(!sensitive(&f), "{path}");
        }
        f.path = "src/display.rs".into();
        f.change = FileChange::Deleted;
        assert!(sensitive(&f));
        f.change = FileChange::Added;
        f.added = None;
        assert!(sensitive(&f));
    }
}
