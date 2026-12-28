//! One job: opening the session of an executor, built as the Planner's is —
//! compiled-in instructions, selected tools and the harness's executor mode.
use std::sync::LazyLock;

use super::Harness;
use super::sessions::{OpenError, OpenSession};
use core_grants::{GrantKind, TaskScope};
use core_threads::ThreadId;
use shadows_agent::policy;

/// The executor's one file, compiled in: front matter naming its built-in
/// tools, then its instructions. A project does not change it.
const FILE: &str = include_str!("executor.md");

/// `FILE` read once: its tools and its instructions.
static EXECUTOR: LazyLock<(Vec<&'static str>, &'static str)> =
    LazyLock::new(|| parse(FILE).expect("executor.md has front matter naming its tools"));

const CLAUDE_TOOLS: &str = include_str!("executor_tools_claude.md");
const CODEX_TOOLS: &str = include_str!("executor_tools_codex.md");

/// The reader's instructions, compiled in.
const READER: &str = include_str!("reader.md");
/// What a reader of a project works with: nothing that writes or runs.
const READER_TOOLS: [&str; 3] = ["Read", "Grep", "Glob"];
/// Never opened by a reader, wherever it stands; Grep and Glob keep to it too.
const SECRET_FILES: [&str; 8] = [
    ".env",
    ".env.*",
    "*.pem",
    "*.key",
    "*.p12",
    "*.pfx",
    "id_rsa",
    "id_ed25519",
];

/// What an unattended session is opened for. It works in its project's folder, as every
/// session of the project does.
#[derive(Clone)]
pub(crate) enum ExecutorSession {
    /// An executor, and the task its grant reads.
    Task(TaskScope),
    /// A reader of one area while a project is taken in.
    Reader,
}

impl ExecutorSession {
    pub(crate) fn reads(&self) -> bool {
        matches!(self, Self::Reader)
    }

    pub(crate) fn grant(&self) -> GrantKind {
        match self {
            Self::Task(_) => GrantKind::Executor,
            Self::Reader => GrantKind::Reader,
        }
    }

    /// The body of `executor.md` or `reader.md`, trimmed.
    pub(crate) fn instructions(&self, harness: &str) -> String {
        if self.reads() {
            return READER.trim().to_string();
        }
        let tools = if harness == policy::CODEX {
            CODEX_TOOLS
        } else {
            CLAUDE_TOOLS
        };
        EXECUTOR.1.replace("{executor_tools}", tools.trim())
    }

    /// The built-in tools `executor.md`'s front matter names, in its order, or a reader's.
    pub(crate) fn tools(&self, harness: &str) -> Option<Vec<String>> {
        let tools: &[&str] = if self.reads() {
            &READER_TOOLS
        } else {
            &EXECUTOR.0
        };
        (harness == policy::CLAUDE_CODE)
            .then(|| tools.iter().map(|tool| tool.to_string()).collect())
    }

    pub(crate) fn denied(&self, harness: &str) -> Vec<String> {
        if !self.reads() || harness != policy::CLAUDE_CODE {
            return vec![];
        }
        (SECRET_FILES.iter().map(|name| format!("Read(**/{name})"))).collect()
    }
}

/// Splits a file opened by a `---` line into the comma list of its front
/// matter's `tools:` and the body after the closing `---` line.
fn parse(text: &str) -> Option<(Vec<&str>, &str)> {
    let (opening, rest) = text.split_once('\n')?;
    if opening.trim() != "---" {
        return None;
    }
    let (front, after) = rest.split_once("\n---")?;
    let (closing, body) = after.split_once('\n')?;
    if !closing.trim().is_empty() {
        return None;
    }
    let tools = front
        .lines()
        .find_map(|line| line.trim().strip_prefix("tools:"))?;
    let tools: Vec<&str> = tools
        .split(',')
        .map(str::trim)
        .filter(|tool| !tool.is_empty())
        .collect();
    (!tools.is_empty()).then_some((tools, body.trim()))
}

impl Harness {
    /// The attempt cannot write any more: forgets the thread's executor setup,
    /// so it cannot open again, and closes the session, which revokes its grant.
    pub async fn release_executor(&self, thread: &ThreadId) -> std::io::Result<()> {
        self.sessions.setups.clear_executor(thread);
        self.sessions.terminate(thread).await
    }

    /// Opens the executor session of `thread` in its project's folder: only
    /// its tools and its task's grant, on the requested model and effort.
    pub async fn open_executor(
        &self,
        thread: &ThreadId,
        grant: TaskScope,
        model: String,
        effort: Option<String>,
    ) -> Result<OpenSession, OpenError> {
        self.open_unattended(thread, ExecutorSession::Task(grant), model, effort)
            .await
    }

    /// Opens a reader's session of `thread`: tools that only look, and its report.
    /// `release_executor` ends it.
    pub async fn open_reader(
        &self,
        thread: &ThreadId,
        model: String,
        effort: Option<String>,
    ) -> Result<OpenSession, OpenError> {
        self.open_unattended(thread, ExecutorSession::Reader, model, effort)
            .await
    }

    async fn open_unattended(
        &self,
        thread: &ThreadId,
        session: ExecutorSession,
        model: String,
        effort: Option<String>,
    ) -> Result<OpenSession, OpenError> {
        let mut read = self
            .sessions
            .storage
            .reader()
            .begin()
            .await
            .map_err(core_db::StorageError::from)?;
        let context = core_threads::Threads::turn_context_in(&mut read, thread).await?;
        drop(read);
        let mode = match session {
            ExecutorSession::Task(_) => policy::executor_mode(&context.harness),
            ExecutorSession::Reader => policy::reader_mode(&context.harness),
        };
        let mode = mode
            .ok_or_else(|| OpenError::Start(format!("{} is not an executor", context.harness)))?;
        self.sessions.setups.expect_executor(thread, session);
        let opened = if context.harness == policy::CLAUDE_CODE {
            self.sessions.open_on(thread, &model, false).await?
        } else {
            self.sessions.open(thread).await?
        };
        let refused = |what: &str, error: String| OpenError::Start(format!("{what}: {error}"));
        let offered = self
            .sessions
            .offered(thread)
            .await
            .ok_or_else(|| OpenError::Start("the harness session closed".into()))?;
        if !offered.offers_model(&model) {
            return Err(refused("model", format!("{model} is not offered")));
        }
        let offered = if offered.current.model == model {
            offered
        } else {
            let id = offered.ids.model.clone();
            self.sessions
                .set_option(thread, &opened, &id, &model)
                .await
                .map_err(|error| refused("model", error.to_string()))?
        };
        let offered = match effort {
            Some(effort) if !offered.offers_effort(&effort) => {
                return Err(refused("effort", format!("{effort} is not offered")));
            }
            Some(effort) if offered.current.effort.as_deref() != Some(&effort) => {
                let id = offered
                    .ids
                    .effort
                    .as_deref()
                    .ok_or_else(|| refused("effort", format!("{effort} is not offered")))?;
                self.sessions
                    .set_option(thread, &opened, id, &effort)
                    .await
                    .map_err(|error| refused("effort", error.to_string()))?
            }
            _ => offered,
        };
        self.sessions
            .set_mode(thread, &opened, offered, mode)
            .await
            .map_err(|error| refused("mode", error.to_string()))?;
        Ok(opened)
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn each_harness_gets_its_tools_section() {
        use super::ExecutorSession;

        let session = ExecutorSession::Task(core_grants::TaskScope {
            workflow: "w".into(),
            version: 1,
            task: 1,
        });
        let claude = session.instructions("claude-code");
        let codex = session.instructions("codex");
        for instructions in [&claude, &codex] {
            assert!(instructions.starts_with("[Shadows] You are an executor."));
        }
        assert!(codex.contains("apply_patch"));
        assert!(!claude.contains("apply_patch"));
    }

    /// A break here lets a reader write, or open the person's secrets.
    #[test]
    fn a_reader_only_looks_and_opens_no_secret() {
        let reader = super::ExecutorSession::Reader;
        assert_eq!(
            reader.tools("claude-code").unwrap(),
            ["Read", "Grep", "Glob"]
        );
        assert!(
            reader
                .denied("claude-code")
                .contains(&"Read(**/.env)".into())
        );
        assert_eq!(
            shadows_agent::policy::reader_mode("codex"),
            Some("read-only")
        );
    }

    #[test]
    fn a_file_without_front_matter_or_tools_does_not_parse() {
        assert!(parse("[Shadows] no front matter\n").is_none());
        assert!(parse("---\nmodel: x\n---\nbody\n").is_none());
        assert!(parse("---\ntools: Read\nbody without a closing line\n").is_none());
    }
}
