//! One job: whether a result may enter the person's branch without them, by the policy they
//! wrote. Every rule that is not plainly met is a reason to wait.
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::model::{Held, Prepared};
use crate::paths::{Met, Patterns};

/// Sensitive whatever the person adds: secrets, keys and certificates, what runs in CI, and
/// what changes how Git itself behaves.
const ALWAYS: &[&str] = &[
    ".env*",
    "*.env",
    "*.pem",
    "*.key",
    "*.pfx",
    "*.p12",
    "*.p8",
    "*.crt",
    "*.cer",
    "*.der",
    "*.csr",
    "*.jks",
    "*.keystore",
    "*.ppk",
    "*.kdbx",
    "*.gpg",
    "*.asc",
    "id_rsa*",
    "id_dsa*",
    "id_ecdsa*",
    "id_ed25519*",
    ".ssh",
    ".npmrc",
    ".netrc",
    ".pypirc",
    ".git*",
    ".husky",
    ".circleci",
    ".buildkite",
    ".travis.yml",
    ".drone.yml",
    ".woodpecker*",
    "azure-pipelines*",
    "bitbucket-pipelines.yml",
    "jenkinsfile*",
];

/// The files that name what a project depends on. Any change to one may bring a dependency in.
const DEPENDENCIES: &[&str] = &[
    "cargo.toml",
    "cargo.lock",
    "package.json",
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "pnpm-workspace.yaml",
    "bun.lock*",
    "deno.json*",
    "deno.lock",
    "requirements*.txt",
    "constraints*.txt",
    "pyproject.toml",
    "poetry.lock",
    "uv.lock",
    "pipfile*",
    "setup.py",
    "setup.cfg",
    "environment.y*ml",
    "go.mod",
    "go.sum",
    "gemfile*",
    "*.gemspec",
    "composer.json",
    "composer.lock",
    "pom.xml",
    "build.gradle*",
    "settings.gradle*",
    "*.versions.toml",
    "*.csproj",
    "*.fsproj",
    "*.vbproj",
    "packages.config",
    "packages.lock.json",
    "directory.packages.props",
    "nuget.config",
    "pubspec.yaml",
    "pubspec.lock",
    "podfile*",
    "package.swift",
    "package.resolved",
    "mix.exs",
    "mix.lock",
    "vcpkg.json",
    "conanfile.*",
];

/// What the person lets apply by itself in one project. Checks that passed are not a choice
/// here: without them a result always waits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = WorkPolicy)]
pub struct Policy {
    /// The most files a result may change. Without it the policy is not complete.
    #[serde(default)]
    pub max_files: Option<u32>,
    /// The most lines, added and removed together. Without it the policy is not complete.
    #[serde(default)]
    pub max_lines: Option<u32>,
    /// Paths that always wait, beside secrets, keys, CI and Git's own files, which always do.
    #[serde(default)]
    pub sensitive: Vec<String>,
    #[serde(default)]
    pub allow_new_dependencies: bool,
}

/// The rule of a policy that keeps a result waiting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "rule", rename_all = "snake_case")]
#[schema(as = WorkPolicyRule)]
pub enum PolicyRule {
    NoPolicy,
    /// The saved policy cannot be read by this version.
    Unreadable,
    /// `missing` was never filled in.
    Incomplete {
        missing: String,
    },
    Sensitive {
        path: String,
        pattern: String,
    },
    /// The path leads outside the project.
    OutsideProject {
        path: String,
    },
    TooManyFiles {
        files: u32,
        limit: u32,
    },
    TooManyLines {
        lines: u32,
        limit: u32,
    },
    /// Git finds the file binary, so its size cannot be told in lines.
    Binary {
        path: String,
    },
    /// A file that names dependencies changes.
    Dependencies {
        path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CheckFact {
    pub name: String,
    pub passed: bool,
}

/// What is true of a result, for a policy to judge.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// Every path that changes, both names of a rename.
    pub files: Vec<String>,
    /// Lines added and removed.
    pub lines: u32,
    pub binaries: Vec<String>,
    /// The checks that ran on this very tree.
    pub checks: Vec<CheckFact>,
}

impl Facts {
    /// The facts of a prepared result, with the checks that ran on its tree.
    pub fn of(prepared: &Prepared, checks: Vec<CheckFact>) -> Self {
        let lines = |file: &crate::ChangedFile| file.added.zip(file.removed);
        Self {
            files: prepared.files.iter().map(|f| f.path.clone()).collect(),
            lines: (prepared.files.iter().filter_map(lines))
                .fold(0, |sum, (a, r)| sum.saturating_add(a).saturating_add(r)),
            binaries: (prepared.files.iter())
                .filter(|file| lines(file).is_none())
                .map(|file| file.path.clone())
                .collect(),
            checks,
        }
    }
}

/// A project's policy as it is saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(as = SavedWorkPolicy)]
pub enum SavedPolicy {
    None,
    Set { policy: Policy },
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Judgment {
    Allowed,
    Waits { reason: Held },
}

/// The two lists above, compiled once for the reads that ask path by path.
static ALWAYS_SENSITIVE: LazyLock<Option<Patterns>> = LazyLock::new(|| Patterns::listed(ALWAYS));
static NAMES_DEPENDENCIES: LazyLock<Option<Patterns>> =
    LazyLock::new(|| Patterns::listed(DEPENDENCIES));

impl Policy {
    /// Whether `path` waits whatever the person's policy says: a secret, a key, a certificate,
    /// what runs in CI, or one of Git's own files.
    pub fn always_sensitive(path: &str) -> bool {
        Self::listed(&ALWAYS_SENSITIVE, path)
    }

    /// Whether `path` is a file that names what the project depends on.
    pub fn names_dependencies(path: &str) -> bool {
        Self::listed(&NAMES_DEPENDENCIES, path)
    }

    fn listed(list: &Option<Patterns>, path: &str) -> bool {
        (list.as_ref()).is_some_and(|list| matches!(list.meet(path), Met::By(_)))
    }

    pub(crate) fn validated(mut self) -> Result<Self, String> {
        for pattern in &mut self.sensitive {
            *pattern = crate::paths::below(pattern)?;
        }
        Patterns::anywhere(&self.sensitive)?;
        Ok(self)
    }

    /// The first limit nobody wrote.
    fn missing(&self) -> Option<&'static str> {
        match (self.max_files, self.max_lines) {
            (None, _) => Some("max_files"),
            (_, None) => Some("max_lines"),
            _ => None,
        }
    }

    fn rule(&self, facts: &Facts) -> Option<PolicyRule> {
        let (Some(max_files), Some(max_lines)) = (self.max_files, self.max_lines) else {
            return Some(PolicyRule::Incomplete {
                missing: self.missing().unwrap_or_default().into(),
            });
        };
        let mut sensitive: Vec<String> = ALWAYS.iter().map(|p| p.to_string()).collect();
        sensitive.extend(self.sensitive.iter().cloned());
        let named: Vec<String> = DEPENDENCIES.iter().map(|p| p.to_string()).collect();
        let (Ok(sensitive), Ok(named)) =
            (Patterns::anywhere(&sensitive), Patterns::anywhere(&named))
        else {
            return Some(PolicyRule::Unreadable);
        };
        for path in &facts.files {
            match sensitive.meet(path) {
                Met::None => {}
                Met::By(pattern) => {
                    return Some(PolicyRule::Sensitive {
                        path: path.clone(),
                        pattern: pattern.to_string(),
                    });
                }
                Met::Outside => return Some(PolicyRule::OutsideProject { path: path.clone() }),
            }
        }
        if !self.allow_new_dependencies {
            let path = (facts.files.iter()).find(|path| named.meet(path) != Met::None);
            if let Some(path) = path {
                return Some(PolicyRule::Dependencies { path: path.clone() });
            }
        }
        if let Some(path) = facts.binaries.first() {
            return Some(PolicyRule::Binary { path: path.clone() });
        }
        let files = u32::try_from(facts.files.len()).unwrap_or(u32::MAX);
        if files > max_files {
            let limit = max_files;
            return Some(PolicyRule::TooManyFiles { files, limit });
        }
        if facts.lines > max_lines {
            let (lines, limit) = (facts.lines, max_lines);
            return Some(PolicyRule::TooManyLines { lines, limit });
        }
        None
    }
}

impl SavedPolicy {
    /// Why nothing can apply by itself under this policy, whatever the result.
    pub(crate) fn unusable(&self) -> Option<PolicyRule> {
        match self {
            Self::None => Some(PolicyRule::NoPolicy),
            Self::Unreadable => Some(PolicyRule::Unreadable),
            Self::Set { policy } => policy.missing().map(|missing| PolicyRule::Incomplete {
                missing: missing.into(),
            }),
        }
    }

    pub fn judge(&self, facts: &Facts) -> Judgment {
        let rule = match self {
            Self::Set { policy } => policy.rule(facts),
            _ => self.unusable(),
        };
        if let Some(rule) = rule {
            let reason = Held::Policy { rule };
            return Judgment::Waits { reason };
        }
        if facts.checks.is_empty() {
            let reason = Held::NoChecks;
            return Judgment::Waits { reason };
        }
        let checks: Vec<String> = (facts.checks.iter())
            .filter(|check| !check.passed)
            .map(|check| check.name.clone())
            .collect();
        if !checks.is_empty() {
            let reason = Held::ChecksNotPassed { checks };
            return Judgment::Waits { reason };
        }
        Judgment::Allowed
    }
}

#[cfg(test)]
mod tests {
    use super::{CheckFact, Facts, Judgment, Policy, PolicyRule, SavedPolicy};
    use crate::model::Held;

    fn policy() -> Policy {
        Policy {
            max_files: Some(3),
            max_lines: Some(20),
            sensitive: vec!["Billing/**".into()],
            allow_new_dependencies: false,
        }
    }

    fn facts(files: &[&str]) -> Facts {
        Facts {
            files: files.iter().map(|f| f.to_string()).collect(),
            lines: 10,
            binaries: Vec::new(),
            checks: vec![CheckFact {
                name: "tests".into(),
                passed: true,
            }],
        }
    }

    fn waits(policy: Policy, facts: &Facts) -> Held {
        match (SavedPolicy::Set { policy }).judge(facts) {
            Judgment::Waits { reason } => reason,
            Judgment::Allowed => panic!("{facts:?} was allowed"),
        }
    }

    fn rule(policy: Policy, facts: &Facts) -> PolicyRule {
        match waits(policy, facts) {
            Held::Policy { rule } => rule,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_small_checked_result_inside_every_rule_is_allowed() {
        let saved = SavedPolicy::Set { policy: policy() };
        assert_eq!(saved.judge(&facts(&["src/a.rs"])), Judgment::Allowed);
    }

    #[test]
    fn a_missing_unreadable_or_unfinished_policy_waits_and_says_which() {
        let fine = facts(&["src/a.rs"]);
        for (saved, wanted) in [
            (SavedPolicy::None, PolicyRule::NoPolicy),
            (SavedPolicy::Unreadable, PolicyRule::Unreadable),
        ] {
            let reason = Held::Policy { rule: wanted };
            assert_eq!(saved.judge(&fine), Judgment::Waits { reason });
        }
        let mut unfinished = policy();
        unfinished.max_lines = None;
        let missing = "max_lines".into();
        assert_eq!(rule(unfinished, &fine), PolicyRule::Incomplete { missing });
    }

    #[test]
    fn sensitive_paths_wait_however_they_are_spelled() {
        for path in [
            ".env",
            "server\\.ENV.local",
            "certs/Prod.PEM",
            ".github/workflows/ci.yml",
            ".gitattributes",
            "BILLING\\invoice.rs",
            "src/../billing/a.rs",
        ] {
            let found = rule(policy(), &facts(&["src/a.rs", path]));
            assert!(
                matches!(&found, PolicyRule::Sensitive { path: p, .. } if p == path),
                "{path}: {found:?}"
            );
        }
        let path = "../other/a.rs".to_string();
        let outside = rule(policy(), &facts(&[&path]));
        assert_eq!(outside, PolicyRule::OutsideProject { path });
    }

    #[test]
    fn checks_size_and_dependencies_each_keep_it_waiting() {
        let mut none = facts(&["src/a.rs"]);
        none.checks.clear();
        assert_eq!(waits(policy(), &none), Held::NoChecks);

        let mut failed = facts(&["src/a.rs"]);
        failed.checks[0].passed = false;
        let checks = vec!["tests".to_string()];
        assert_eq!(waits(policy(), &failed), Held::ChecksNotPassed { checks });

        let many = facts(&["a", "b", "c", "d"]);
        let (files, limit) = (4, 3);
        let wanted = PolicyRule::TooManyFiles { files, limit };
        assert_eq!(rule(policy(), &many), wanted);

        let mut long = facts(&["src/a.rs"]);
        long.lines = 21;
        let (lines, limit) = (21, 20);
        let wanted = PolicyRule::TooManyLines { lines, limit };
        assert_eq!(rule(policy(), &long), wanted);

        let mut binary = facts(&["logo.png"]);
        binary.binaries.push("logo.png".into());
        let path = "logo.png".to_string();
        assert_eq!(rule(policy(), &binary), PolicyRule::Binary { path });

        let brings = facts(&["web/Package.json"]);
        let path = "web/Package.json".to_string();
        assert_eq!(rule(policy(), &brings), PolicyRule::Dependencies { path });
        let mut open = policy();
        open.allow_new_dependencies = true;
        let saved = SavedPolicy::Set { policy: open };
        assert_eq!(saved.judge(&brings), Judgment::Allowed);
    }
}
