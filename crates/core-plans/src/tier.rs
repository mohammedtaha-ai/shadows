//! One job: how much could go wrong with a task, read from the paths it works on.
//!
//! The same rule reads the paths a plan names and the paths a finished work changed, so the two
//! answers can be compared. Nothing an agent writes lowers it.
use std::collections::BTreeSet;

use crate::changed_line::ChangedLine;
use crate::model::PlanContent;
use crate::task_contract::{ContractRules, ContractSource, ContractTarget, FileAction};
use core_workspaces::Policy;
use shadows_index::Language;

/// How much could go wrong, the least first.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    /// Only text people read: documents and message catalogues.
    Words,
    Ordinary,
    /// Other work stands on it: dependencies, an API's description, an output other tasks use.
    Shared,
    /// A mistake costs more than a repair: stored data, who may do what, money, secrets.
    Guarded,
}

/// Why a task stands in its tier.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum TierRule {
    OnlyWords,
    /// Secrets, keys, certificates, what runs in CI, and Git's own files.
    Sensitive,
    /// What an agent in this project reads or runs by itself.
    AgentInstructions,
    StoredData,
    /// Signing in and permissions.
    Access,
    Money,
    Dependencies,
    ApiContract,
    /// It may write anywhere in the project.
    WholeProject,
    /// Another task of the plan uses an output of it.
    UsedByTask,
    /// The plan asked for more care than its paths mean.
    Asked,
    /// The file is gone.
    Removed,
}

/// One reason, with the path or the task it is about.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct TierReason {
    pub rule: TierRule,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub task: Option<u32>,
}

/// The tier of one task of a plan version.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct TaskTier {
    pub task: u32,
    /// The one that holds: the person's choice while it stands, else `computed`.
    pub tier: Tier,
    /// What the task's paths mean, or the plan's own raise above it.
    pub computed: Tier,
    /// The person's own choice. A lower one stops holding when `computed` rises above what they
    /// saw, and is still named here.
    #[schema(required)]
    pub chosen: Option<Tier>,
    /// Why `computed` is not lower; empty for an ordinary task.
    pub reasons: Vec<TierReason>,
}

/// What the person chose for a task, and what was computed when they did.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TierChoice {
    /// None gives the task back to what is computed.
    pub(crate) tier: Option<Tier>,
    pub(crate) seen: Tier,
}

impl Tier {
    /// The paths named under one rule; the rest add nothing a person needs.
    const SHOWN: usize = 5;

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Words => "words",
            Self::Ordinary => "ordinary",
            Self::Shared => "shared",
            Self::Guarded => "guarded",
        }
    }

    /// The tier of work on `paths`, and why it is not lower. No path at all is ordinary.
    pub fn of_paths<'a>(paths: impl IntoIterator<Item = &'a str>) -> (Self, Vec<TierReason>) {
        let paths: BTreeSet<&str> = paths.into_iter().collect();
        let judged: Vec<(Self, Option<TierRule>, &str)> = (paths.into_iter())
            .map(|path| {
                let (tier, rule) = PathNames::of(path).judge();
                (tier, rule, path)
            })
            .collect();
        let tier = (judged.iter().map(|(tier, ..)| *tier).max()).unwrap_or(Self::Ordinary);
        let mut reasons: Vec<TierReason> = Vec::new();
        for (_, rule, path) in judged.iter().filter(|(of, ..)| *of == tier) {
            let Some(rule) = *rule else { continue };
            if reasons.iter().filter(|r| r.rule == rule).count() < Self::SHOWN {
                let path = Some(path.to_string());
                let task = None;
                reasons.push(TierReason { rule, path, task });
            }
        }
        (tier, reasons)
    }
}

impl TaskTier {
    /// Every task's, in the plan's order, before anything a person chose.
    pub fn of_plan(content: &PlanContent) -> Vec<Self> {
        (content.tasks.keys())
            .filter_map(|number| Self::planned(content, *number))
            .collect()
    }

    /// Lays the person's choice over what was computed. Once `computed` stands higher than they
    /// saw, a lower choice is about another task than the one they judged.
    pub(crate) fn choose(&mut self, choice: TierChoice) {
        self.chosen = choice.tier;
        self.tier = match choice.tier {
            None => self.computed,
            Some(tier) if self.computed <= choice.seen => tier,
            Some(tier) => tier.max(self.computed),
        };
    }

    /// The tier of task `number` of `content` by what the plan says of it.
    pub(crate) fn planned(content: &PlanContent, number: u32) -> Option<Self> {
        let task = content.tasks.get(&number)?;
        let worked = (task.contract.iter().flat_map(|c| &c.files))
            .filter(|file| file.action != FileAction::Read)
            .map(|file| file.path.as_str());
        let (mut tier, mut reasons) =
            Tier::of_paths(task.writes.iter().map(String::as_str).chain(worked));
        let mut raise = |to: Tier, found: Vec<TierReason>| {
            if found.is_empty() || to < tier {
                return;
            }
            if to > tier {
                (tier, reasons) = (to, Vec::new());
            }
            reasons.extend(found);
        };
        let outputs: Vec<ContractSource> = (task.contract.iter().flat_map(|c| &c.produces))
            .map(|output| ContractSource::Task {
                target: ContractTarget::Local { task: number },
                output: output.id.clone(),
            })
            .collect();
        let users: BTreeSet<u32> = (ContractRules::consumers(content, number, &outputs).iter())
            .map(|user| user.task)
            .collect();
        let used = (users.into_iter().take(Tier::SHOWN)).map(|task| TierReason {
            rule: TierRule::UsedByTask,
            path: None,
            task: Some(task),
        });
        raise(Tier::Shared, used.collect());
        if let Some(asked) = task.contract.as_ref().and_then(|c| c.tier)
            && asked > tier
        {
            let (rule, path, task) = (TierRule::Asked, None, None);
            (tier, reasons) = (asked, vec![TierReason { rule, path, task }]);
        }
        Some(Self {
            task: number,
            tier,
            computed: tier,
            chosen: None,
            reasons,
        })
    }
}

/// One file of a finished change, as it is weighed.
#[derive(Debug, Clone, Copy)]
pub struct ChangedFile<'a> {
    pub path: &'a str,
    /// The file is gone.
    pub gone: bool,
    /// The lines added and taken away; none when only the name is known.
    pub lines: Option<&'a str>,
}

impl Tier {
    /// The tier of a finished change: what the paths mean, raised by what became of each file.
    /// Never less than `of_paths` says of the same paths. A reason names the path and never the
    /// line, which may be the secret itself.
    pub fn of_change<'a>(
        files: impl IntoIterator<Item = ChangedFile<'a>>,
    ) -> (Self, Vec<TierReason>) {
        let files: Vec<ChangedFile<'a>> = files.into_iter().collect();
        let (mut tier, mut reasons) = Self::of_paths(files.iter().map(|file| file.path));
        for file in &files {
            for (to, rule) in file.raises() {
                if to < tier {
                    continue;
                }
                if to > tier {
                    (tier, reasons) = (to, Vec::new());
                }
                let (path, task) = (Some(file.path.to_string()), None);
                let reason = TierReason { rule, path, task };
                let named = reasons.iter().filter(|r| r.rule == rule).count();
                if named < Self::SHOWN && !reasons.contains(&reason) {
                    reasons.push(reason);
                }
            }
        }
        (tier, reasons)
    }
}

impl ChangedFile<'_> {
    /// What became of the file that its name does not say.
    fn raises(&self) -> Vec<(Tier, TierRule)> {
        let mut found = Vec::new();
        let is_test = Language::test_path(self.path);
        if self.gone {
            // What a test watched over is watched by nobody now.
            let tier = match is_test {
                true => Tier::Guarded,
                false => Tier::Ordinary,
            };
            found.push((tier, TierRule::Removed));
        }
        let (_, by_name) = PathNames::of(self.path).judge();
        // A test only talks of rights and money: it gives nobody any.
        let is_code =
            !is_test && !matches!(by_name, Some(TierRule::OnlyWords | TierRule::Dependencies));
        for line in self.lines.unwrap_or_default().lines() {
            if ChangedLine::holds_secret(line) {
                found.push((Tier::Guarded, TierRule::Sensitive));
            }
            if is_code && let Some(rule) = ChangedLine::touches(line) {
                found.push((Tier::Guarded, rule));
            }
        }
        found
    }
}

/// One path or pattern, as its names are compared: lower case, by folder and by word.
pub(crate) struct PathNames<'a> {
    path: &'a str,
    folders: Vec<String>,
    file: String,
    extension: String,
    words: BTreeSet<String>,
}

impl<'a> PathNames<'a> {
    fn of(path: &'a str) -> Self {
        let mut parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let mut words = BTreeSet::new();
        for part in &parts {
            let found = Self::words_in(part);
            // `sign_in` and `api-key` are one name each, whatever stands between their words.
            words.extend(found.windows(2).map(|pair| pair.concat()));
            words.extend(found);
        }
        let file = parts.pop().unwrap_or_default().to_lowercase();
        let extension = file.rsplit_once('.').map(|(_, end)| end.to_string());
        Self {
            path,
            folders: parts.iter().map(|part| part.to_lowercase()).collect(),
            extension: extension.unwrap_or_default(),
            file,
            words,
        }
    }

    /// `AuthService.test` as `auth`, `service`, `test`.
    pub(crate) fn words_in(part: &str) -> Vec<String> {
        let mut words: Vec<String> = Vec::new();
        let (mut word, mut before) = (String::new(), None::<char>);
        let mut letters = part.chars().peekable();
        while let Some(letter) = letters.next() {
            let joins = letter.is_alphanumeric();
            // `JWTCheck` is two words too: the last capital of a row begins the next one.
            let next_is_small = letters.peek().is_some_and(|next| next.is_lowercase());
            let begins =
                letter.is_uppercase() && before.is_some_and(|b| !b.is_uppercase() || next_is_small);
            if (!joins || begins) && !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            if joins {
                word.extend(letter.to_lowercase());
            }
            before = Some(letter);
        }
        words.extend((!word.is_empty()).then_some(word));
        words
    }

    fn folder(&self, names: &[&str]) -> bool {
        (self.folders.iter()).any(|folder| names.contains(&folder.as_str()))
    }

    fn says(&self, words: &[&str]) -> bool {
        words.iter().any(|word| self.words.contains(*word))
    }

    fn judge(&self) -> (Tier, Option<TierRule>) {
        use TierRule::*;
        let guarded = |rule| (Tier::Guarded, Some(rule));
        let shared = |rule| (Tier::Shared, Some(rule));
        if Policy::always_sensitive(self.path) {
            return guarded(Sensitive);
        }
        if self.instructs_agents() {
            return guarded(AgentInstructions);
        }
        if Policy::names_dependencies(self.path) {
            return shared(Dependencies);
        }
        // Before the rules that go by a name: a page about signing in is a page.
        if self.only_words() {
            return (Tier::Words, Some(OnlyWords));
        }
        if self.stores_data() {
            return guarded(StoredData);
        }
        if self.says(ACCESS) {
            return guarded(Access);
        }
        if self.says(MONEY) {
            return guarded(Money);
        }
        if self.describes_an_api() {
            return shared(ApiContract);
        }
        if self
            .path
            .split('/')
            .next()
            .is_none_or(|top| top.contains('*'))
        {
            return shared(WholeProject);
        }
        (Tier::Ordinary, None)
    }

    fn instructs_agents(&self) -> bool {
        matches!(
            self.file.as_str(),
            "claude.md"
                | "claude.local.md"
                | "agents.md"
                | "gemini.md"
                | "skill.md"
                | "copilot-instructions.md"
                | ".mcp.json"
                | ".cursorrules"
                | ".windsurfrules"
        ) || self.folder(AGENT_FOLDERS)
            || AGENT_FOLDERS.contains(&self.file.as_str())
    }

    fn only_words(&self) -> bool {
        let catalogue = matches!(
            self.extension.as_str(),
            "po" | "pot" | "ftl" | "arb" | "xliff" | "xlf" | "strings" | "stringsdict"
        );
        let in_catalogues = matches!(
            self.extension.as_str(),
            "json" | "yaml" | "yml" | "toml" | "properties" | "resx"
        ) && self.folder(&[
            "locales",
            "locale",
            "i18n",
            "l10n",
            "lang",
            "translations",
            "messages",
        ]);
        let document = matches!(
            self.extension.as_str(),
            "md" | "mdx" | "markdown" | "txt" | "rst" | "adoc"
        );
        document || catalogue || in_catalogues
    }

    fn stores_data(&self) -> bool {
        const MOVES: &[&str] = &["migrations", "migration", "migrate", "alembic", "flyway"];
        let database = self.folder(&["db", "database"]);
        self.folder(MOVES)
            || MOVES.contains(&self.file.as_str())
            || self.extension == "sql"
            || matches!(self.file.as_str(), "schema.prisma" | "schema.rb")
            || database && (self.folder(&["schema"]) || self.file == "schema")
    }

    fn describes_an_api(&self) -> bool {
        matches!(
            self.extension.as_str(),
            "proto" | "graphqls" | "avsc" | "thrift" | "wsdl"
        ) || self.file == "schema.graphql"
            || ["openapi", "swagger", "asyncapi"]
                .iter()
                .any(|name| self.file.starts_with(name))
    }
}

const AGENT_FOLDERS: &[&str] = &[".claude", ".codex", ".cursor", ".agents"];

pub(crate) const ACCESS: &[&str] = &[
    "auth",
    "authn",
    "authz",
    "authentication",
    "authorization",
    "authorize",
    "oauth",
    "oauth2",
    "sso",
    "saml",
    "jwt",
    "login",
    "signin",
    "permission",
    "permissions",
    "password",
    "passwords",
    "credential",
    "credentials",
    "apikey",
    "apikeys",
    "rbac",
    "acl",
    "crypto",
    "encryption",
    "security",
];

pub(crate) const MONEY: &[&str] = &[
    "payment", "payments", "billing", "invoice", "invoices", "payout", "payouts", "refund",
    "refunds",
];

#[cfg(test)]
mod tests {
    use super::{TaskTier, Tier, TierChoice, TierReason, TierRule};
    use crate::model::PlanContent;
    use serde_json::json;

    fn of(path: &str) -> (Tier, Option<TierRule>) {
        let (tier, reasons) = Tier::of_paths([path]);
        (tier, reasons.first().map(|reason| reason.rule))
    }

    #[test]
    fn a_path_says_how_much_could_go_wrong() {
        use Tier::*;
        use TierRule::*;
        for (path, tier, rule) in [
            ("docs/guide.md", Words, Some(OnlyWords)),
            ("docs/security.md", Words, Some(OnlyWords)),
            ("web/locales/ar/login.json", Words, Some(OnlyWords)),
            ("web/index.html", Ordinary, None),
            ("src/**", Ordinary, None),
            // Names that only resemble a guarded one.
            ("src/author.rs", Ordinary, None),
            ("src/design/tokens.ts", Ordinary, None),
            ("src/session_list.ts", Ordinary, None),
            ("requirements.txt", Shared, Some(Dependencies)),
            ("web/package.json", Shared, Some(Dependencies)),
            ("api/openapi.json", Shared, Some(ApiContract)),
            ("**", Shared, Some(WholeProject)),
            ("**/*.rs", Shared, Some(WholeProject)),
            ("db/migrations/**", Guarded, Some(StoredData)),
            ("db/schema/orders.js", Guarded, Some(StoredData)),
            ("src/AuthService.php", Guarded, Some(Access)),
            ("src/JWTCheck.java", Guarded, Some(Access)),
            ("src/sign_in/form.tsx", Guarded, Some(Access)),
            ("src/billing/total.ts", Guarded, Some(Money)),
            (".env.production", Guarded, Some(Sensitive)),
            (".github/workflows/ci.yml", Guarded, Some(Sensitive)),
            ("CLAUDE.md", Guarded, Some(AgentInstructions)),
            (".claude/settings.json", Guarded, Some(AgentInstructions)),
        ] {
            assert_eq!(of(path), (tier, rule), "{path}");
        }
    }

    #[test]
    fn the_heaviest_path_decides_and_names_itself() {
        let (tier, reasons) = Tier::of_paths(["README.md", "src/a.rs", "db/migrations/2.sql"]);
        let path = Some("db/migrations/2.sql".to_string());
        let (rule, task) = (TierRule::StoredData, None);
        assert_eq!(tier, Tier::Guarded);
        assert_eq!(reasons, [TierReason { rule, path, task }]);
        assert_eq!(Tier::of_paths(["README.md", "src/a.rs"]).0, Tier::Ordinary);
        assert_eq!(Tier::of_paths([]).0, Tier::Ordinary);
    }

    fn plan(tasks: serde_json::Value) -> PlanContent {
        let plan = json!({"title": "Orders", "goal": "Take orders", "links": [], "tasks": tasks});
        serde_json::from_value(plan).unwrap()
    }

    fn task(number: u32, writes: &str, contract: serde_json::Value) -> serde_json::Value {
        json!({"number": number, "title": "t", "goal": "g", "reads": [], "writes": [writes],
            "acceptance": [], "contract": contract})
    }

    #[test]
    fn an_agent_raises_a_tier_and_never_lowers_one() {
        let asked = |writes: &str, tier: &str| {
            let plan = plan(json!({"1": task(1, writes, json!({"tier": tier}))}));
            TaskTier::planned(&plan, 1).unwrap()
        };
        let raised = asked("src/a.rs", "guarded");
        assert_eq!(raised.tier, Tier::Guarded);
        assert_eq!(raised.reasons[0].rule, TierRule::Asked);
        let kept = asked("db/migrations/2.sql", "words");
        assert_eq!(kept.tier, Tier::Guarded);
        assert_eq!(kept.reasons[0].rule, TierRule::StoredData);
    }

    #[test]
    fn a_persons_lower_choice_ends_when_the_danger_rises_above_what_they_saw() {
        use Tier::*;
        let holds = |computed: Tier, chosen: Option<Tier>, seen: Tier| {
            let mut tier = TaskTier {
                task: 1,
                tier: computed,
                computed,
                chosen: None,
                reasons: Vec::new(),
            };
            let choice = TierChoice { tier: chosen, seen };
            tier.choose(choice);
            assert_eq!((tier.chosen, tier.computed), (chosen, computed));
            tier.tier
        };
        assert_eq!(holds(Shared, Some(Ordinary), Shared), Ordinary);
        assert_eq!(holds(Ordinary, Some(Words), Shared), Words);
        assert_eq!(holds(Guarded, Some(Ordinary), Shared), Guarded);
        assert_eq!(holds(Shared, Some(Guarded), Ordinary), Guarded);
        assert_eq!(holds(Shared, None, Shared), Shared);
    }

    #[test]
    fn a_task_whose_output_another_task_uses_is_shared() {
        let maker = json!({"files": [{"path": "src/a.rs", "action": "create", "purpose": "p"}],
            "produces": [{"id": "o1", "artifact": "src/a.rs"}, {"id": "o2", "artifact": "src/a.rs"}]});
        let user = json!({"uses": [{"purpose": "p", "source":
            {"kind": "task", "target": {"kind": "local", "task": 1}, "output": "o1"}}]});
        let plan = plan(json!({"1": task(1, "src/a.rs", maker), "2": task(2, "src/b.rs", user)}));
        let maker = TaskTier::planned(&plan, 1).unwrap();
        assert_eq!(maker.tier, Tier::Shared);
        assert_eq!(maker.reasons[0].task, Some(2));
        assert_eq!(TaskTier::planned(&plan, 2).unwrap().tier, Tier::Ordinary);
    }
}

#[cfg(test)]
mod change_tests {
    use super::{ChangedFile, Tier, TierRule};

    fn changed<'a>(path: &'a str, lines: &'a str) -> ChangedFile<'a> {
        let (gone, lines) = (false, Some(lines));
        ChangedFile { path, gone, lines }
    }

    #[test]
    fn what_a_change_does_raises_an_ordinary_name() {
        use Tier::*;
        use TierRule::*;
        let check = "if (!user.hasPermission('orders.write')) return forbidden()";
        let secret = format!("API_KEY={}", "a1b2c3d4".repeat(5));
        let orders = "src/orders.ts";
        for (path, lines, tier, rule) in [
            (orders, check, Guarded, Some(Access)),
            (
                orders,
                "db.run('DROP TABLE orders')",
                Guarded,
                Some(StoredData),
            ),
            (orders, "const total = refund(order)", Guarded, Some(Money)),
            (orders, &secret, Guarded, Some(Sensitive)),
            (orders, "const total = price * count", Ordinary, None),
            // The same words where they decide nothing: in a test, or where a person reads them.
            ("test/orders.test.ts", check, Ordinary, None),
            ("test/orders.test.ts", &secret, Guarded, Some(Sensitive)),
            ("README.md", check, Words, Some(OnlyWords)),
            ("README.md", "DROP TABLE orders;", Words, Some(OnlyWords)),
            ("README.md", &secret, Guarded, Some(Sensitive)),
            (
                "requirements.txt",
                "oauthlib==3.2.2",
                Shared,
                Some(Dependencies),
            ),
        ] {
            let (found, reasons) = Tier::of_change([changed(path, lines)]);
            assert_eq!(found, tier, "{path}: {lines}");
            assert_eq!(reasons.first().map(|r| r.rule), rule, "{path}: {lines}");
            let said = serde_json::to_string(&reasons).unwrap();
            assert!(!said.contains("a1b2"), "the secret is in a reason: {said}");
        }
    }

    #[test]
    fn a_deleted_file_weighs_what_it_takes_away() {
        use TierRule::*;
        for (path, tier, rule) in [
            ("src/list.ts", Tier::Ordinary, Removed),
            ("docs/guide.md", Tier::Ordinary, Removed),
            ("test/orders.test.ts", Tier::Guarded, Removed),
            ("db/migrations/2.sql", Tier::Guarded, StoredData),
            ("src/auth/check.ts", Tier::Guarded, Access),
        ] {
            let (gone, lines) = (true, None);
            let (found, reasons) = Tier::of_change([ChangedFile { path, gone, lines }]);
            assert_eq!((found, reasons[0].rule), (tier, rule), "{path}");
        }
    }

    #[test]
    fn a_change_never_weighs_less_than_its_paths() {
        let all = [
            "README.md",
            "src/a.rs",
            "web/package.json",
            "api/openapi.json",
            "db/migrations/2.sql",
            "src/billing/total.ts",
            ".env",
        ];
        for path in all {
            let (by_path, reasons) = Tier::of_paths([path]);
            for lines in [None, Some(""), Some("let a = 1;")] {
                let gone = false;
                let file = ChangedFile { path, gone, lines };
                let weighed = Tier::of_change([file]);
                assert_eq!(weighed, (by_path, reasons.clone()), "{path}");
                assert!(Tier::of_change([ChangedFile { gone: true, ..file }]).0 >= by_path);
            }
        }
        let every = all.map(|path| changed(path, "let a = 1;"));
        assert_eq!(Tier::of_change(every), Tier::of_paths(all));
    }
}
