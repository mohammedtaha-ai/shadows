//! One job: the application's composition root — `AppCore`,
//! built once and shared as `Arc<AppCore>`.
//!
//! Not a global: no `static`, no `OnceLock`, no service locator. The binary
//! builds it with `start`; tests build it with `assemble` (`testing`, under
//! `test-support`) from the `Arc`s they keep. A caller reaches a service
//! through its accessor, `core.plans()`.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use shadows_agent::claude::ClaudeAdapter;
use shadows_process::{ProcessSpec, spawn};

use crate::error::CoreError;
use code_record::CodeRecord;
use codebase::{Codebase, CodebaseConfig};
use core_agents::Agents;
use core_db::Storage;
use core_design::Design;
use core_events::Events;
use core_extensions::{Extensions, NativeProfiles};
use core_grants::Grants;
use core_harness::{AylulOwners, Harness, SessionsConfig};
use core_instructions::Instructions;
use core_messages::{Messages, MessagesWorker};
use core_operations::Operations;
use core_person::PersonSettings;
use core_plans::Plans;
use core_plans::UiSignal;
use core_project_lifecycle::ProjectLifecycle;
use core_projects::Projects;
use core_providers::Providers;
use core_runs::Runs;
use core_runtime::Runtime;
use core_runtime::StopKind;
use core_secrets::{KeySource, SecretKey, Secrets};
use core_speech::SpeechService;
use core_standards::Standards;
use core_threads::Threads;
use core_turns::{Bus, LiveHandles, Turns};
use core_usage::Usage;
use core_workspaces::Workspaces;
use project_environment::Environment;
use project_state::ProjectState;

/// What `AppCore` is assembled from. Tests build it so the fixture keeps its
/// own handles on the same `Arc`s; production builds it in `start`. Its fields
/// are public by design: it is the one way in, and only construction uses it.
/// Outside the crate it is named only under `test-support`: its
/// fields are the internals no adapter reaches.
pub struct CoreParts {
    pub secrets: Arc<Secrets>,
    pub storage: Arc<Storage>,
    pub operations: Operations,
    pub runtime: Arc<Runtime>,
    pub sessions: Arc<Harness>,
    pub handles: Arc<LiveHandles>,
    pub bus: Bus,
    /// What `plan_show` signals the tab that sent the turn: live
    /// only, never stored.
    pub ui: tokio::sync::broadcast::Sender<UiSignal>,
    /// `http://<bound address>/mcp`: what a grant's `claude mcp add` names.
    /// Test-only: `assemble` builds its `Grants` over it, while `start`
    /// builds the one `Grants` itself, before the sessions.
    #[cfg(feature = "test-support")]
    pub mcp_url: String,
}

/// The application: every service, built once.
///
/// `core-db` owns the shared `Storage` foundation and its transaction lifetime;
/// its contract is `crates/core-db/contract.yaml`. Services share this one handle.
///
/// Start here for Core ownership; each source names its owning crate.
/// The contract describes that owner's current methods, rules and tests.
///
/// | Service | One job | Source | Contract |
/// |---|---|---|---|
#[doc = " | `Secrets` | \
         encrypted environment configuration | \
         `crates/core-secrets/src` | \
         `crates/core-secrets/contract.yaml` |"]
#[doc = " | `Providers` | \
         AYLUL provider configuration | \
         `crates/core-providers/src` | \
         `crates/core-providers/contract.yaml` |"]
#[doc = " | `SpeechService` | \
         the person's voice in and replies spoken aloud | \
         `crates/core-speech/src` | \
         `crates/core-speech/contract.yaml` |"]
#[doc = " | `Agents` | \
         permanent AYLUL agent identities | \
         `crates/core-agents/src` | \
         `crates/core-agents/contract.yaml` |"]
#[doc = " | `Extensions` | \
         the shared extension library | \
         `crates/core-extensions/src` | \
         `crates/core-extensions/contract.yaml` |"]
#[doc = " | `Usage` | \
         measured AYLUL usage | \
         `crates/core-usage/src` | \
         `crates/core-usage/contract.yaml` |"]
#[doc = " | `PersonSettings` | \
         the local person record | \
         `crates/core-person/src` | \
         `crates/core-person/contract.yaml` |"]
#[doc = " | `Standards` | \
         project standards versions | \
         `crates/core-standards/src` | \
         `crates/core-standards/contract.yaml` |"]
#[doc = " | `Design` | \
         project design revisions | \
         `crates/core-design/src` | \
         `crates/core-design/contract.yaml` |"]
#[doc = " | `Plans` | \
         plan version lifecycle | \
         `crates/core-plans/src` | \
         `crates/core-plans/contract.yaml` |"]
#[doc = " | `Grants` | \
         grant authorization | \
         `crates/core-grants/src` | \
         `crates/core-grants/contract.yaml` |"]
#[doc = " | `Operations` | \
         durable operation lifecycle | \
         `crates/core-operations/src` | \
         `crates/core-operations/contract.yaml` |"]
#[doc = " | `Turns` | \
         turn execution lifecycle | \
         `crates/core-turns/src` | \
         `crates/core-turns/contract.yaml` |"]
#[doc = " | `Harness` | \
         thread harness sessions | \
         `crates/core-harness/src` | \
         `crates/core-harness/contract.yaml` |"]
#[doc = " | `Projects` | \
         project directory registration | \
         `crates/core-projects/src` | \
         `crates/core-projects/contract.yaml` |"]
#[doc = " | `ProjectLifecycle` | \
         cross-owner project lifecycle | \
         `crates/core-project-lifecycle/src` | \
         `crates/core-project-lifecycle/contract.yaml` |"]
#[doc = " | `Threads` | \
         planning thread lifecycle | \
         `crates/core-threads/src` | \
         `crates/core-threads/contract.yaml` |"]
#[doc = " | `Instructions` | \
         versioned Planner instructions | \
         `crates/core-instructions/src` | \
         `crates/core-instructions/contract.yaml` |"]
#[doc = " | `Events` | \
         thread or project event subscriptions | \
         `crates/core-events/src` | \
         `crates/core-events/contract.yaml` |"]
#[doc = " | `Messages` | \
         agent group conversations | \
         `crates/core-messages/src` | \
         `crates/core-messages/contract.yaml` |"]
#[doc = " | `Codebase` | \
         a project's code on disk | \
         `crates/codebase/src` | \
         `crates/codebase/contract.yaml` |"]
#[doc = " | `CodeRecord` | \
         whether the code holds what a contract promised | \
         `crates/code-record/src` | \
         `crates/code-record/contract.yaml` |"]
#[doc = " | `Runs` | \
         executor attempts at plan tasks | \
         `crates/core-runs/src` | \
         `crates/core-runs/contract.yaml` |"]
#[doc = " | `Workspaces` | \
         each work's own folder and branch | \
         `crates/core-workspaces/src` | \
         `crates/core-workspaces/contract.yaml` |"]
#[doc = " | `ProjectState` | \
         the project's state as Shadows knows it | \
         `crates/project-state/src` | \
         `crates/project-state/contract.yaml` |"]
#[doc = " | `Environment` | \
         what a project needs to run and its running commands | \
         `crates/project-environment/src` | \
         `crates/project-environment/contract.yaml` |"]
#[doc = " | `Runtime` | \
         runtime instance lifecycle | \
         `crates/core-runtime/src` | \
         `crates/core-runtime/contract.yaml` |"]
///
/// Every owner except `Runtime` has a typed accessor on `AppCore`. `Runtime` is
/// internal: `start` builds it before assembly, then `Turns` holds the shared
/// instance for execution and shutdown. There is no `AppCore::runtime` accessor.
/// `start` builds the AYLUL configuration owners (`AylulOwners`) and `Grants`
/// once. `Harness` receives those owners and holds them one way (deleting an
/// agent is Harness's, since it closes live adapters). Turns shares that Harness,
/// and the stored Grants is the one that revoked thread grants at
/// startup. No service receives `AppCore`.
/// `Threads` owns a private store; transaction-local callers use `Threads::*_in`
/// over the shared connection; Turns composes removal with grants and live cleanup.
pub struct AppCore {
    storage: Arc<Storage>,
    secrets: Arc<Secrets>,
    providers: Arc<Providers>,
    speech: Arc<SpeechService>,
    agents: Arc<Agents>,
    extensions: Arc<Extensions>,
    usage: Usage,
    person: PersonSettings,
    design: Design,
    plans: Plans,
    grants: Grants,
    operations: Operations,
    turns: Turns,
    runs: Runs,
    workspaces: Workspaces,
    harness: Arc<Harness>,
    projects: Projects,
    project_lifecycle: ProjectLifecycle,
    threads: Arc<Threads>,
    instructions: Instructions,
    standards: Standards,
    events: Arc<Events>,
    messages: Arc<Messages>,
    messages_worker: std::sync::OnceLock<MessagesWorker>,
    code: Codebase,
    code_record: CodeRecord,
    project_state: ProjectState,
    environment: Environment,
}

impl AppCore {
    fn build_aylul_owners(
        storage: Arc<Storage>,
        secrets: Arc<Secrets>,
        home_root: Option<PathBuf>,
        projects: Projects,
        profiles: NativeProfiles,
    ) -> AylulOwners {
        let providers = Providers::new(storage.clone(), secrets.clone());
        let environment = Environment::new(storage.clone(), projects.clone(), secrets.clone());
        let agents = Agents::new(
            storage.clone(),
            providers.clone(),
            secrets.clone(),
            projects,
            home_root.clone(),
        );
        AylulOwners {
            providers,
            extensions: Extensions::with_native(
                storage.clone(),
                secrets,
                agents.clone(),
                home_root,
                profiles,
            ),
            agents,
            person: PersonSettings::new(storage),
            environment,
        }
    }
}

/// What `start` needs from the binary's `Config`: the database path, node,
/// adapter and harness paths. `Config` stays in the binary, which owns argument
/// parsing, and builds this.
pub struct StartConfig {
    pub secret_key: KeySource,
    pub db_path: PathBuf,
    pub node_path: PathBuf,
    pub adapter_path: PathBuf,
    pub harness_path: PathBuf,
    pub codex_path: Option<PathBuf>,
    pub codex_home: Option<PathBuf>,
    /// AYLUL's profile; `None` leaves AYLUL absent.
    pub aylul: Option<core_harness::AylulConfig>,
}

impl AppCore {
    /// Shares the core's `storage`, so the grant events an opening and a
    /// close append raise the committed signal Events watches.
    /// Test callers only, over configuration owners of its own; `start` uses
    /// `with_owners`.
    #[cfg(feature = "test-support")]
    pub fn harness_for_tests(
        adapter: Arc<ClaudeAdapter>,
        storage: Arc<Storage>,
        config: SessionsConfig,
    ) -> Arc<Harness> {
        Self::harness_with_native_for_tests(adapter, storage, config, NativeProfiles::default())
    }

    #[cfg(feature = "test-support")]
    pub fn harness_with_native_for_tests(
        adapter: Arc<ClaudeAdapter>,
        storage: Arc<Storage>,
        config: SessionsConfig,
        profiles: NativeProfiles,
    ) -> Arc<Harness> {
        let secrets = config
            .secrets
            .clone()
            .unwrap_or_else(|| crate::Secrets::new(storage.clone(), None));
        let owners = Self::build_aylul_owners(
            storage.clone(),
            secrets,
            config.aylul.as_ref().map(|c| c.home_root.clone()),
            crate::testing::projects(storage.clone()),
            profiles,
        );
        let instructions = core_instructions::Instructions::new(storage.clone());
        let grants = crate::app::AppCore::grants_for_tests(
            storage.clone(),
            config.mcp_url.clone().unwrap_or_default(),
        );
        Harness::with_owners(
            adapter,
            storage.clone(),
            config,
            owners,
            instructions,
            grants,
            Operations::new(storage.clone()),
            Projects::new(storage),
        )
    }
}

impl AppCore {
    /// Opens storage, starts the runtime (recovery), revokes every thread
    /// grant, reads the harness versions, and builds the sessions on
    /// `mcp_url`. The caller binds first: `mcp_url` names the bound address,
    /// and a daemon that cannot bind must not run recovery.
    pub async fn start(config: &StartConfig, mcp_url: String) -> anyhow::Result<Arc<AppCore>> {
        let codex = match (&config.codex_path, &config.codex_home) {
            (Some(path), Some(home)) => Some(Arc::new(shadows_agent::codex::CodexProgram::new(
                path.clone(),
                home.clone(),
            ))),
            (None, None) => None,
            _ => anyhow::bail!("Codex executable and dedicated home are configured together"),
        };
        let key = match &config.secret_key {
            KeySource::Given(key) => key.clone(),
            KeySource::Os => SecretKey::load_or_create()
                .map_err(|error| {
                    tracing::warn!(%error, "secrets.master_key_unavailable");
                })
                .ok(),
        };
        let storage = Arc::new(Storage::open(&config.db_path).await?);
        let secrets = Secrets::new(storage.clone(), key);
        // Recover durable work before grants, sessions or callers can accept new turns.
        let runtime = Runtime::start(storage.clone()).await?;
        let operations = Operations::new(storage.clone());
        let unfinished = Turns::recover(&storage, runtime.instance_id()).await?;
        let runtime = Arc::new(runtime);
        // A Planner's grant lives as long as its adapter, and every
        // adapter of an earlier daemon is gone. Before anything is served.
        // The one `Grants`: it revokes here, before the sessions exist, and
        // then belongs to the core.
        let grants = Grants::new(storage.clone(), mcp_url.clone());
        let revoked = grants.revoke_thread_grants().await?;
        tracing::info!(revoked, "recovery.thread_grants_revoked");

        let version = harness_version(&config.harness_path).await;
        let adapter_version = adapter_version(&config.adapter_path);
        tracing::info!(adapter_version, claude_version = %version, "harness.versions");
        // Every Planner session opens with the `/mcp` of the address actually
        // bound, which differs from the configured one on port 0.
        let projects = Projects::new(storage.clone());
        if let Some(aylul) = &config.aylul {
            let project = projects
                .ensure_assistant(&aylul.project_slug, "AYLUL", &aylul.home_root)
                .await?;
            anyhow::ensure!(
                project.assistant,
                "aylul project slug is already used by a regular project"
            );
        }
        let owners = Self::build_aylul_owners(
            storage.clone(),
            secrets.clone(),
            config.aylul.as_ref().map(|c| c.home_root.clone()),
            projects.clone(),
            NativeProfiles::new(
                config.harness_path.clone(),
                config.codex_path.clone().zip(config.codex_home.clone()),
            ),
        );
        for slug in owners.agents.import_home_instructions().await? {
            tracing::warn!(slug, "agent.instructions_import_skipped");
        }
        owners.extensions.recover_native().await?;
        owners.extensions.import_bundled().await?;
        let instructions = Instructions::new(storage.clone());
        let standards = Standards::new(storage.clone(), projects.clone());
        standards.start().await?;
        let sessions = Harness::with_owners(
            Arc::new(ClaudeAdapter::new(
                config.node_path.clone(),
                config.adapter_path.clone(),
                config.harness_path.clone(),
                adapter_version.to_string(),
                version.clone(),
            )),
            storage.clone(),
            SessionsConfig {
                secrets: Some(secrets.clone()),
                catalog_root: config
                    .db_path
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .into(),
                mcp_url: Some(mcp_url.clone()),
                aylul: config.aylul.clone(),
                codex,
                works: Some(Self::works_dir(&Self::data_dir(&config.db_path))),
                ..SessionsConfig::default()
            },
            owners.clone(),
            instructions.clone(),
            grants.clone(),
            operations.clone(),
            projects.clone(),
        );
        let (bus, _) = tokio::sync::broadcast::channel(4096);
        let data_dir = Self::data_dir(&config.db_path);
        let core = Self::assemble_services(
            CoreParts {
                secrets,
                storage,
                operations,
                runtime,
                sessions,
                handles: Arc::new(LiveHandles::default()),
                bus,
                ui: tokio::sync::broadcast::channel(256).0,
                #[cfg(feature = "test-support")]
                mcp_url,
            },
            owners,
            grants,
            instructions,
            standards,
            projects,
            data_dir,
        );
        core.turns.end_old_questions().await?;
        core.recover_workspaces().await;
        core.runs.keep_interrupted(&unfinished.interrupted).await?;
        core.turns.settle_interrupted(&unfinished.interrupted).await;
        // No attempt survives its daemon: settle them before anything is served.
        let recovered = core.runs.recover().await?;
        tracing::info!(interrupted = recovered.interrupted, "recovery.runs_settled");
        // The active set is chosen and the workers spawned; `serve`
        // waits for no scan. The index never stops the daemon.
        if let Err(error) = core.code.start(CodebaseConfig::default()).await {
            tracing::warn!(error = %error, "code.start_failed");
        }
        // A command that does not start is the person's to see on its page, never a reason
        // for the daemon not to.
        if let Err(error) = core.environment.start().await {
            tracing::warn!(%error, "environment.start_failed");
        }
        if config.aylul.is_some() {
            core.start_messages();
        }
        Ok(core)
    }

    /// The application over parts already built. Tests reach it as
    /// `AppCore::assemble` (`testing`); `start` assembles its own.
    #[cfg(feature = "test-support")]
    pub(crate) fn from_parts(parts: CoreParts) -> Arc<AppCore> {
        let owners = parts.sessions.aylul_owners();
        let grants = Grants::new(parts.storage.clone(), parts.mcp_url.clone());
        let instructions = Instructions::new(parts.storage.clone());
        let projects = Projects::new(parts.storage.clone());
        let standards = Standards::new(parts.storage.clone(), projects.clone());
        let data_dir = Self::fixture_data_dir(&parts.storage);
        Self::assemble_services(
            parts,
            owners,
            grants,
            instructions,
            standards,
            projects,
            data_dir,
        )
    }

    /// Settles every folder and branch an earlier daemon left half made, before a run or a
    /// person looks at one. What cannot be settled is on its work's row and never stops the
    /// daemon: the next start, or the next command there, tries again.
    async fn recover_workspaces(&self) {
        match self.workspaces.recover().await {
            Ok(found) => {
                let (finished, taken_back) = (found.finished.len(), found.taken_back.len());
                tracing::info!(finished, taken_back, "recovery.workspaces_settled");
                for (workspace, error) in found.failed {
                    tracing::warn!(%workspace, %error, "recovery.workspace_left");
                }
            }
            Err(error) => tracing::warn!(%error, "recovery.workspaces_failed"),
        }
    }

    fn data_dir(db_path: &Path) -> PathBuf {
        db_path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    }

    /// The folder every work is in, as the works and the sessions that write there know it.
    fn works_dir(data_dir: &Path) -> PathBuf {
        data_dir.join("works")
    }

    #[cfg(feature = "test-support")]
    fn fixture_data_dir(storage: &Storage) -> PathBuf {
        Self::data_dir(storage.reader().connect_options().get_filename())
    }

    /// The services over parts and the owners built before assembly.
    fn assemble_services(
        parts: CoreParts,
        owners: AylulOwners,
        grants: Grants,
        instructions: Instructions,
        standards: Standards,
        projects: Projects,
        data_dir: PathBuf,
    ) -> Arc<AppCore> {
        let CoreParts {
            secrets,
            storage,
            operations,
            runtime,
            sessions,
            handles,
            bus,
            ui,
            // `mcp_url`, under `test-support`: `grants` was built over it.
            ..
        } = parts;
        let code = Codebase::new(storage.clone(), projects.clone());
        let harness = sessions.clone();
        let threads = Arc::new(Threads::new(storage.clone(), projects.clone()));
        let AylulOwners {
            providers,
            agents,
            extensions,
            person,
            environment,
        } = owners;
        let workspaces = Workspaces::new(
            storage.clone(),
            projects.clone(),
            code.clone(),
            Self::works_dir(&data_dir),
        );
        let design = Design::new(
            storage.clone(),
            operations.clone(),
            secrets.clone(),
            data_dir,
        );
        let plans = Plans::new(
            storage.clone(),
            operations.clone(),
            design.clone(),
            code.clone(),
        );
        let code_record = CodeRecord::new(storage.clone(), code.clone(), design.clone());
        let turns = Turns::new(
            storage.clone(),
            operations.clone(),
            runtime,
            sessions,
            handles,
            bus,
            code.clone(),
            instructions.clone(),
            standards.clone(),
            projects.clone(),
            plans.clone(),
            design.clone(),
            code_record.clone(),
            ui.clone(),
            workspaces.clone(),
        );
        let runs = Runs::new(
            storage.clone(),
            plans.clone(),
            harness.clone(),
            turns.clone(),
            operations.clone(),
            projects.clone(),
            threads.clone(),
            code.clone(),
            code_record.clone(),
            environment.clone(),
            secrets.clone(),
            workspaces.clone(),
        );
        let messages = Messages::new(storage.clone(), agents.clone(), person.clone());
        let events = Arc::new(Events::new(
            storage.clone(),
            harness.clone(),
            projects.clone(),
            turns.clone(),
            ui,
            runs.clone(),
            environment.clone(),
        ));
        let project_state = ProjectState::new(
            storage.clone(),
            events.clone(),
            design.clone(),
            plans.clone(),
            runs.clone(),
            code.clone(),
            code_record.clone(),
            projects.clone(),
            threads.clone(),
            operations.clone(),
            turns.clone(),
            harness.clone(),
            messages.clone(),
            agents.clone(),
            workspaces.clone(),
            secrets.clone(),
        );
        let project_lifecycle = ProjectLifecycle::new(
            storage.clone(),
            projects.clone(),
            code.clone(),
            environment.clone(),
        );
        Arc::new(AppCore {
            speech: SpeechService::new(storage.clone(), secrets.clone()),
            providers,
            agents,
            extensions,
            usage: Usage::new(storage.clone()),
            storage,
            person,
            secrets,
            design,
            plans,
            grants,
            turns,
            runs,
            workspaces,
            operations,
            harness,
            projects,
            project_lifecycle,
            threads,
            instructions,
            standards,
            events,
            messages,
            messages_worker: std::sync::OnceLock::new(),
            code,
            code_record,
            project_state,
            environment,
        })
    }

    pub fn plans(&self) -> &Plans {
        &self.plans
    }

    pub fn providers(&self) -> &Providers {
        &self.providers
    }

    pub fn speech(&self) -> &SpeechService {
        &self.speech
    }

    pub fn agents(&self) -> &Agents {
        &self.agents
    }

    pub fn extensions(&self) -> &Extensions {
        &self.extensions
    }

    pub fn usage(&self) -> &Usage {
        &self.usage
    }

    pub fn person(&self) -> &PersonSettings {
        &self.person
    }

    pub fn secrets(&self) -> &Secrets {
        &self.secrets
    }

    #[cfg(feature = "test-support")]
    pub fn standards_for_tests(storage: Arc<Storage>) -> Standards {
        let projects = Projects::new(storage.clone());
        Standards::new(storage, projects)
    }

    pub fn standards(&self) -> &Standards {
        &self.standards
    }

    pub fn design(&self) -> &Design {
        &self.design
    }

    pub fn grants(&self) -> &Grants {
        &self.grants
    }

    pub fn operations(&self) -> &Operations {
        &self.operations
    }

    pub fn turns(&self) -> &Turns {
        &self.turns
    }

    pub fn runs(&self) -> &Runs {
        &self.runs
    }

    pub fn workspaces(&self) -> &Workspaces {
        &self.workspaces
    }

    pub fn harness(&self) -> &Harness {
        &self.harness
    }

    pub fn project_lifecycle(&self) -> &ProjectLifecycle {
        &self.project_lifecycle
    }

    pub fn projects(&self) -> &Projects {
        &self.projects
    }

    pub fn threads(&self) -> &Threads {
        &self.threads
    }

    pub fn instructions(&self) -> &Instructions {
        &self.instructions
    }

    pub fn events(&self) -> &Arc<Events> {
        &self.events
    }

    pub fn messages(&self) -> &Messages {
        &self.messages
    }

    fn start_messages(&self) {
        self.messages_worker.get_or_init(|| {
            self.messages.listen(
                self.turns.clone(),
                self.threads.clone(),
                self.events.clone(),
            )
        });
    }

    #[cfg(feature = "test-support")]
    pub fn start_messages_for_test(&self) {
        self.start_messages();
    }

    pub fn codebase(&self) -> &Codebase {
        &self.code
    }

    pub fn code_record(&self) -> &CodeRecord {
        &self.code_record
    }

    pub fn project_state(&self) -> &ProjectState {
        &self.project_state
    }

    pub fn environment(&self) -> &Environment {
        &self.environment
    }

    /// Stops Codebase's watchers and workers after their current file, then asks
    /// Turns to stop every running turn and close every adapter, and Environment
    /// to end every command. The binary
    /// owns the signals and transport. After Turns stops successfully, storage
    /// closes last, including when the binary exits through `shadows serve`.
    pub async fn shut_down(
        &self,
        bound: Duration,
        second_signal: impl Future<Output = ()>,
    ) -> Result<StopKind, CoreError> {
        if let Some(worker) = self.messages_worker.get() {
            worker.request_stop();
        }
        self.code.shut_down().await;
        // Together, so a slow command costs the turns none of their time.
        let (stopped, ()) = tokio::join!(
            self.turns.shut_down(bound, second_signal),
            self.environment.shut_down()
        );
        if let Some(worker) = self.messages_worker.get() {
            worker.finish().await;
        }
        let stopped = stopped?;
        self.storage.close().await?;
        Ok(stopped)
    }
}

/// Read the harness's self-reported version and record it. The
/// measured stream contract belongs to one installation at one version.
///
/// It goes through `process::spawn` rather than `tokio::process` directly:
/// CLAUDE.md makes `shadows-process` the sole owner of that API, and a version probe
/// is no less a child process than a turn is. An unreadable version is not a
/// startup failure — the daemon still serves, and records that it does not
/// know.
async fn harness_version(path: &Path) -> String {
    let Ok(cwd) = std::env::current_dir() else {
        return "unknown".to_string();
    };
    let mut handle = match spawn(ProcessSpec {
        executable: path.to_path_buf(),
        args: vec!["--version".to_string()],
        cwd,
        env: Vec::new(),
        capture_stdout: true,
        pipe_stdin: false,
    }) {
        Ok(h) => h,
        Err(_) => return "unknown".to_string(),
    };
    let lines = handle.take_stdout_lines();
    // Bounded: this runs before the daemon serves, so an executable that never
    // answers `--version` would otherwise hold startup forever. On expiry the
    // handle is dropped here, and its kill-on-drop ends the probe's tree.
    let probe = async {
        let first = match lines {
            Some(mut lines) => lines.next_line().await.ok().flatten(),
            None => None,
        };
        let _ = handle.wait().await;
        first
    };
    match tokio::time::timeout(VERSION_BOUND, probe).await {
        Ok(Some(line)) if !line.trim().is_empty() => line.trim().to_string(),
        Ok(_) => "unknown".to_string(),
        Err(_) => {
            tracing::warn!(
                executable = %path.display(),
                "harness.version_timeout: `--version` did not answer; recorded as unknown"
            );
            "unknown".to_string()
        }
    }
}

/// How long startup waits for the harness to state its version.
const VERSION_BOUND: Duration = Duration::from_secs(5);

/// Reads the installed ACP adapter's package version from its entry point's
/// package root. A missing or malformed package is recorded as unknown so the
/// daemon can still start and report the configuration problem at runtime.
pub fn adapter_version(adapter_entry: &Path) -> String {
    let Some(package_json) = adapter_entry
        .parent()
        .and_then(Path::parent)
        .map(|root| root.join("package.json"))
    else {
        return "unknown".to_string();
    };
    std::fs::read(package_json)
        .ok()
        .and_then(|contents| serde_json::from_slice::<serde_json::Value>(&contents).ok())
        .and_then(|package| package.get("version")?.as_str().map(str::to_string))
        .unwrap_or_else(|| "unknown".to_string())
}

#[cfg(feature = "test-support")]
impl AppCore {
    pub fn grants_for_tests(storage: Arc<Storage>, mcp_url: String) -> Grants {
        Grants::new(storage, mcp_url)
    }
}

#[cfg(feature = "test-support")]
impl AppCore {
    pub fn operations_for_tests(storage: Arc<Storage>) -> Operations {
        Operations::new(storage)
    }
    pub async fn runtime_for_tests(
        storage: Arc<Storage>,
    ) -> Result<(Runtime, core_operations::ReconcileReport), crate::StorageError> {
        let runtime = Runtime::start(storage.clone())
            .await
            .map_err(|error| match error {
                core_runtime::RuntimeError::Storage(error) => error,
            })?;
        let report = Turns::recover(&storage, runtime.instance_id()).await?;
        Ok((runtime, report))
    }
}

#[cfg(feature = "test-support")]
impl AppCore {
    pub fn plans_for_tests(storage: Arc<Storage>) -> Plans {
        let operations = Operations::new(storage.clone());
        let design = Self::design_for_tests(storage.clone());
        let code = Codebase::new(storage.clone(), Projects::new(storage.clone()));
        Plans::new(storage, operations, design, code)
    }
}

#[cfg(feature = "test-support")]
impl AppCore {
    pub fn design_for_tests(storage: Arc<Storage>) -> Design {
        let operations = Operations::new(storage.clone());
        let data_dir = Self::fixture_data_dir(&storage);
        let secrets = Secrets::new(storage.clone(), None);
        Design::new(storage, operations, secrets, data_dir)
    }
}

#[cfg(feature = "test-support")]
impl AppCore {
    pub fn secrets_for_tests(storage: Arc<Storage>, key: Option<SecretKey>) -> Arc<Secrets> {
        Secrets::new(storage, key)
    }
}

#[cfg(feature = "test-support")]
impl AppCore {
    /// Builds the project service for fixtures that retain the database handle.
    pub fn projects_for_tests(storage: Arc<Storage>) -> Projects {
        Projects::new(storage)
    }
}

#[cfg(test)]
mod startup_tests {
    use super::*;

    fn config(root: &Path, aylul: bool) -> StartConfig {
        StartConfig {
            secret_key: KeySource::Given(None),
            db_path: root.join("startup.db"),
            node_path: root.join("absent-node"),
            adapter_path: root.join("absent-adapter"),
            harness_path: root.join("absent-harness"),
            codex_path: None,
            codex_home: None,
            aylul: aylul.then(|| core_harness::AylulConfig {
                home_root: root.to_owned(),
                project_slug: "aylul".into(),
            }),
        }
    }

    #[tokio::test]
    async fn startup_ensures_assistant_project() {
        let root = tempfile::tempdir().unwrap();
        let core = AppCore::start(&config(root.path(), true), String::new())
            .await
            .unwrap();
        let project = core.projects().by_slug("aylul").await.unwrap().unwrap();
        assert!(project.assistant);
        let again = core
            .projects()
            .ensure_assistant("aylul", "AYLUL", root.path())
            .await
            .unwrap();
        assert_eq!(project.id, again.id);
        core.storage.close().await.unwrap();
    }

    /// A daemon that died while it made a work's folder, then a start without the repository's
    /// drive, then one with it.
    #[tokio::test]
    async fn a_start_settles_a_half_made_workspace_or_says_why_it_cannot() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let repository = root.path().join("repo");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&repository).unwrap();
        let git = |args: &[&str]| {
            let git = std::process::Command::new("git")
                .args(["-c", "user.name=Test", "-c", "user.email=test@test.invalid"])
                .args(args)
                .current_dir(&repository)
                .output()
                .unwrap();
            assert!(git.status.success(), "{git:?}");
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["commit", "-q", "--allow-empty", "-m", "first"]);

        let start = || async {
            let core = AppCore::start(&config(&data, false), String::new()).await;
            core.unwrap()
        };
        let core = start().await;
        let folder = repository.to_str().unwrap();
        let project = core.projects().create("p".into(), "repo", "Repo", folder);
        let project = project.await.unwrap().id;
        let thread_id = "one".to_string();
        let owner = core_workspaces::WorkOwner::Thread { thread_id };
        let work = core.workspaces().open(&project, &owner, &[]).await.unwrap();
        let work = work.workspace;
        assert!(Path::new(&work.folder).starts_with(data.join("works")));
        let died = core.storage.write_txn(|conn| {
            Box::pin(async move {
                let died = "UPDATE workspace SET state = 'opening'";
                sqlx::query(died).execute(conn).await?;
                Ok(())
            })
        });
        died.await.unwrap();
        core.storage.close().await.unwrap();
        drop(core);

        let away = root.path().join("away");
        std::fs::rename(&repository, &away).unwrap();
        let core = start().await;
        let left = core.workspaces().get(&work.id).await.unwrap();
        assert_eq!(left.state, core_workspaces::WorkspaceState::Opening);
        assert!(matches!(
            left.reason,
            Some(core_workspaces::Held::Failed { .. })
        ));
        core.storage.close().await.unwrap();
        drop(core);

        std::fs::rename(&away, &repository).unwrap();
        let core = start().await;
        assert!(core.workspaces().list(&project).await.unwrap().is_empty());
        assert!(!Path::new(&work.folder).exists());
        core.storage.close().await.unwrap();
    }

    /// `main` is a secret of one project, and an ordinary word of what the person accepted and
    /// wrote in another.
    #[tokio::test]
    async fn a_start_rewrites_nothing_the_person_accepted() {
        let root = tempfile::tempdir().unwrap();
        let mut config = config(root.path(), false);
        config.secret_key = KeySource::Given(Some(SecretKey::from_bytes([7; 32])));
        let core = AppCore::start(&config, String::new()).await.unwrap();
        let folder = root.path().to_str().unwrap();
        let project = core.projects().create("p".into(), "one", "One", folder);
        let project = project.await.unwrap().id;
        let grants = core.grants();
        let outside = grants.issue_external("g".into(), None, vec![project.clone()]);
        let outside = outside.await.unwrap().connection.id;
        let grant = grants.external_project(&outside, &project).await.unwrap();
        let decision = core_design::DecisionInput {
            id: None,
            expected_version: None,
            title: "The domain".into(),
            decision: "the domain stays pure".into(),
            rationale: "main".into(),
            source: String::new(),
        };
        let design = core.design();
        let proposed = design.propose_decision(&grant, "d".into(), decision);
        let id = proposed.await.unwrap().id;
        let accepted = design.accept_decision("a".into(), &project, &id, 1);
        accepted.await.unwrap();
        let said = core.storage.write_txn(|conn| {
            Box::pin(async move {
                let said = "INSERT INTO run_lesson_words (task_id, project_id, words, said_at)
                            VALUES ('t', 'one', 'Build on main.', '2026-01-01T00:00:00Z')";
                sqlx::query(said).execute(conn).await?;
                Ok(())
            })
        });
        said.await.unwrap();
        let scope = Secrets::project_scope("another");
        let set = (core.secrets()).set_env("s".into(), &scope, "BRANCH", "main");
        set.await.unwrap();
        core.storage.close().await.unwrap();
        drop(core);

        let core = AppCore::start(&config, String::new()).await.unwrap();
        // Long enough for what a start leaves running behind it.
        for _ in 0..20 {
            let kept: (String, String, String) = sqlx::query_as(
                "SELECT decision, rationale, words FROM design_decisions, run_lesson_words",
            )
            .fetch_one(core.storage.reader())
            .await
            .unwrap();
            let kept = (&*kept.0, &*kept.1, &*kept.2);
            assert_eq!(kept, ("the domain stays pure", "main", "Build on main."));
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        core.storage.close().await.unwrap();
    }

    #[tokio::test]
    async fn startup_refuses_regular_project_at_assistant_slug() {
        let root = tempfile::tempdir().unwrap();
        let core = AppCore::start(&config(root.path(), false), String::new())
            .await
            .unwrap();
        core.projects()
            .create(
                "startup-test".into(),
                "aylul",
                "Regular",
                root.path().to_str().unwrap(),
            )
            .await
            .unwrap();
        core.storage.close().await.unwrap();
        drop(core);
        let error = AppCore::start(&config(root.path(), true), String::new())
            .await
            .err()
            .expect("regular project must be refused");
        assert_eq!(
            error.to_string(),
            "aylul project slug is already used by a regular project"
        );
    }
}
