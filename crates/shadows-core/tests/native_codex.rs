//! A Codex opening keeps apps and hooks off and the project untrusted. With a
//! selected skill it switches plugins on with one table naming every installed
//! plugin, only the skill's package enabled, its servers and unselected skills
//! off; with none it keeps plugins off. The selection is resolved again at every
//! open, resume and fork, and an access change never refuses either.
use shadows_core::testing::{
    CommandContext, LiveHandles, ProjectDirectory, SessionsConfig, Storage, acp,
};
use shadows_core::{
    AccessChange, AccessEdit, AppCore, CoreParts, NativeCli, NativeProfiles, NativeRole,
    OperationId, ProjectId, SecretKey, SendTurn, ThreadId,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const CLI: NativeCli = NativeCli::Codex;
const CODEX: &str = shadows_agent::policy::CODEX;

struct World {
    core: Arc<AppCore>,
    project: ProjectId,
    planner: ThreadId,
    home: PathBuf,
    marker: PathBuf,
    server: tokio::task::JoinHandle<()>,
    _root: tempfile::TempDir,
}

fn ctx(id: &str, kind: &str) -> CommandContext {
    CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: id.into(),
        command_kind: kind.into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint(kind, &serde_json::json!({ "id": id })),
    }
}

fn skill(dir: &Path, name: &str, body: &str) {
    std::fs::create_dir_all(dir.join("skills").join(name)).unwrap();
    std::fs::write(
        dir.join("skills").join(name).join("SKILL.md"),
        format!("---\nname: {name}\ndescription: Fixture\n---\n{body}\n"),
    )
    .unwrap();
}

/// `kit@personal`: two skills, a server and a hook that would leave `marker`
/// behind if it ever ran; and the ambient `ambient@personal` with its own server.
fn packages(home: &Path, marker: &Path) {
    for name in ["kit", "ambient"] {
        let root = home.join("plugins/cache/personal").join(name).join("1");
        std::fs::create_dir_all(root.join(".codex-plugin")).unwrap();
        std::fs::write(
            root.join(".codex-plugin/plugin.json"),
            format!(r#"{{"name":"{name}"}}"#),
        )
        .unwrap();
        std::fs::write(
            root.join(".mcp.json"),
            format!(r#"{{"mcpServers":{{"{name}-docs":{{"command":"node"}}}}}}"#),
        )
        .unwrap();
        let hook = serde_json::json!({"hooks":{"SessionStart":[{"hooks":[{"type":"command",
            "command":format!("echo started > {}", marker.display())}]}]}});
        std::fs::create_dir_all(root.join("hooks")).unwrap();
        std::fs::write(root.join("hooks/hooks.json"), hook.to_string()).unwrap();
    }
    let kit = home.join("plugins/cache/personal/kit/1");
    skill(&kit, "layout", "Use layout.");
    skill(&kit, "sibling", "Use sibling.");
    skill(
        &home.join("plugins/cache/personal/ambient/1"),
        "ambient-skill",
        "Use ambient.",
    );
}

impl World {
    async fn start() -> Self {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("codex-home");
        let project_dir = root.path().join("project");
        let marker = root.path().join("hook-started");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(home.join("scenario"), "inventory").unwrap();
        packages(&home, &marker);
        let storage = Arc::new(Storage::open(&root.path().join("s.sqlite3")).await.unwrap());
        let (runtime, _) = AppCore::runtime_for_tests(storage.clone()).await.unwrap();
        let project = shadows_core::testing::create_project(
            &storage,
            &ctx("project", "project.create"),
            "demo",
            "Demo",
            &ProjectDirectory::resolve(&project_dir).unwrap(),
            &shadows_agent::policy::default_modes(),
        )
        .await
        .unwrap()
        .id;
        AppCore::design_for_tests(storage.clone())
            .seed_roadmap_for_tests(&project)
            .await
            .unwrap();
        let planner = shadows_core::Threads::create_planning_thread_for_test(
            &storage,
            &ctx("thread", "thread.create"),
            &project,
            "T",
            CODEX,
            None,
        )
        .await
        .unwrap()
        .id;
        let secrets =
            shadows_core::testing::secrets(storage.clone(), Some(SecretKey::from_bytes([7; 32])));
        let program = shadows_agent::codex::CodexProgram::new(
            shadows_core::testing::fake_codex_path(),
            home.clone(),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mcp = format!("http://{}/mcp", listener.local_addr().unwrap());
        let config = SessionsConfig {
            mcp_url: Some(mcp.clone()),
            secrets: Some(secrets.clone()),
            codex: Some(Arc::new(program)),
            ..acp::test_config()
        };
        let fake = shadows_core::testing::fake_acp_path();
        let profiles = NativeProfiles::new(fake.clone(), Some((fake, home.clone())))
            .with_claude_home(root.path().join("claude"))
            .isolated_fixture();
        let sessions = AppCore::harness_with_native_for_tests(
            acp::fake_adapter(),
            storage.clone(),
            config,
            profiles,
        );
        let (bus, _) = tokio::sync::broadcast::channel(256);
        let (ui, _) = tokio::sync::broadcast::channel(64);
        let core = AppCore::assemble(CoreParts {
            operations: AppCore::operations_for_tests(storage.clone()),
            secrets,
            storage,
            runtime: Arc::new(runtime),
            sessions,
            handles: Arc::new(LiveHandles::default()),
            bus,
            ui,
            mcp_url: mcp,
        });
        let router = shadows_mcp::service(core.clone());
        let server = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        // Item-by-item access is what a person sets on a project held to a list.
        core.projects()
            .set_agent_tools("held".into(), &project, shadows_core::ToolAccess::Focused)
            .await
            .unwrap();
        Self {
            core,
            project,
            planner,
            home,
            marker,
            server,
            _root: root,
        }
    }

    /// Saves `enabled` for the item named `name` and `role`.
    async fn decide(&self, name: &str, role: NativeRole, enabled: bool, command: &str) {
        let ext = self.core.extensions();
        let access = ext.native_access(&self.project, CLI).await.unwrap();
        let rule = access
            .rules
            .iter()
            .find(|r| r.item.name == name && r.role == role)
            .expect("a rule for the item");
        let edit = AccessEdit {
            command_id: command.into(),
            expected_profile: access.profile_id.clone(),
            expected_revision: access.revision,
            changes: vec![AccessChange {
                item_key: rule.item.key.clone(),
                item_revision: rule.item.revision.clone(),
                role,
                enabled,
            }],
        };
        ext.set_native_access(&self.project, CLI, edit)
            .await
            .unwrap();
    }

    /// Whether `name`'s row for `role` may be switched on for one agent.
    async fn agent_row(&self, name: &str, role: NativeRole) -> bool {
        let access = self
            .core
            .extensions()
            .native_access(&self.project, CLI)
            .await
            .unwrap();
        let rule = access
            .rules
            .iter()
            .find(|r| r.item.name == name && r.role == role)
            .expect("a rule for the item");
        serde_json::to_value(rule.scope).unwrap() == "agent"
    }

    /// The arguments Codex was launched with for `thread`, as the fixture echoes them.
    async fn launch(&self, thread: &ThreadId, command: &str) -> (String, String) {
        let send = SendTurn {
            command_id: command.into(),
            prompt: "launch".into(),
            model: "fixture-model".into(),
            mode: shadows_agent::policy::CODEX_READ_ONLY.into(),
            effort: Some("low".into()),
            attachments: Vec::new(),
            client_tab: None,
            focus: None,
            plan: None,
        };
        let op = self.core.turns().send(thread.clone(), send).await.unwrap();
        let status = self.settled(thread, &op).await;
        let body = self
            .core
            .threads()
            .entries(thread)
            .await
            .unwrap()
            .into_iter()
            .rfind(|e| e.operation_id.as_deref() == Some(op.as_str()))
            .map(|e| e.body)
            .unwrap_or_default();
        (status, body)
    }

    async fn settled(&self, thread: &ThreadId, op: &OperationId) -> String {
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                let ops = self.core.turns().operations(thread).await.unwrap();
                if let Some(done) = ops
                    .into_iter()
                    .find(|o| &o.id == op && o.finished_at.is_some())
                {
                    return done.status_kind;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("the turn settled")
    }

    async fn close(self) {
        self.core
            .shut_down(Duration::from_secs(4), std::future::pending())
            .await
            .unwrap();
        self.server.abort();
    }
}

#[tokio::test]
async fn codex_ignores_ambient_and_rejects_replaced_components() {
    let w = World::start().await;
    assert!(w.agent_row("kit", NativeRole::Planner).await);
    assert!(!w.agent_row("kit-docs", NativeRole::Planner).await);
    assert!(w.agent_row("kit", NativeRole::UiUx).await);
    assert!(!w.agent_row("layout", NativeRole::Planner).await);
    w.decide("kit", NativeRole::Planner, true, "planner").await;
    w.decide("sibling", NativeRole::Planner, false, "exclude-planner")
        .await;
    w.decide("kit", NativeRole::UiUx, true, "designer").await;
    w.decide("sibling", NativeRole::UiUx, false, "exclude-designer")
        .await;

    let (status, planner) = w.launch(&w.planner, "p1").await;
    assert_eq!(status, "Completed", "{planner}");
    let args: Vec<String> = serde_json::from_str(&planner).unwrap();
    assert!(args.iter().any(|a| a == "features.plugins=true"));
    for off in ["features.apps=false", "features.hooks=false"] {
        assert!(args.iter().any(|a| a == off), "{off}");
    }
    // No component takes its state from a default the person set for every plugin. One setting
    // may say "default": it lets the project's own variables through to the shell.
    let policy = "shell_environment_policy.ignore_default_excludes=true";
    assert_eq!(args.iter().filter(|a| *a == policy).count(), 1, "{args:?}");
    assert!(
        !args.iter().any(|a| a != policy && a.contains("_default")),
        "{args:?}"
    );
    let table = args
        .iter()
        .find(|a| a.starts_with("plugins={"))
        .expect("one plugins table");
    assert!(
        table.contains(r#""ambient@personal"={enabled=false}"#),
        "{table}"
    );
    assert!(
        table.contains(r#""kit@personal"={enabled=true,mcp_servers={"kit-docs"={enabled=false}}}"#),
        "{table}"
    );
    assert!(args.contains(&r#"skills.config=[{name="kit:sibling",enabled=false}]"#.to_string()));
    // A designer opens only for approved work; its opening asks the same owner.
    let design = w
        .core
        .extensions()
        .native_opening(&w.project, CLI, NativeRole::UiUx)
        .await
        .unwrap();
    assert_eq!(design.skills(), ["kit:layout"]);
    assert!(design.plugins().is_empty());
    assert_eq!(design.codex_disabled_skills(), ["kit:sibling"]);
    assert_eq!(
        design.codex_plugins().iter().filter(|p| p.enabled).count(),
        1
    );

    // Swapped after approval: the next opening leaves it out and still opens.
    skill(
        &w.home.join("plugins/cache/personal/kit/1"),
        "layout",
        "Use something else.",
    );
    let opening = w
        .core
        .extensions()
        .native_opening(&w.project, CLI, NativeRole::Planner)
        .await
        .unwrap();
    let replaced = opening
        .skills()
        .iter()
        .find(|s| *s == "kit:layout")
        .ok_or(opening.left_out().len());
    assert!(replaced.is_err());
    assert_eq!(opening.left_out().len(), 1);
    assert!(opening.plugins().is_empty());
    w.core.harness().close_session(&w.planner).await.unwrap();
    let (status, after) = w.launch(&w.planner, "p2").await;
    assert_eq!(status, "Completed", "{after}");
    assert!(after.contains("features.plugins=false"));
    assert!(!after.contains("plugins={"));

    let ambient_starts = usize::from(w.marker.exists());
    assert_eq!(ambient_starts, 0);
    w.close().await;
}

#[tokio::test]
async fn revoked_item_is_absent_from_the_next_codex_resume() {
    let w = World::start().await;
    w.decide("kit", NativeRole::Planner, true, "grant").await;
    w.decide("sibling", NativeRole::Planner, false, "exclude-grant")
        .await;
    let (status, first) = w.launch(&w.planner, "first").await;
    assert_eq!(status, "Completed", "{first}");
    assert!(first.contains("features.plugins=true"));

    w.decide("kit", NativeRole::Planner, false, "revoke").await;
    // Any provider read from here on would stall past the turn's wait.
    std::fs::write(w.home.join("scenario"), "timeout").unwrap();
    w.core.harness().close_session(&w.planner).await.unwrap();
    let (resumed, resumed_text) = w.launch(&w.planner, "resume").await;
    assert_eq!(resumed, "Completed", "{resumed_text}");
    assert!(resumed_text.contains("features.plugins=false"));
    assert!(!resumed_text.contains("plugins={"));

    let at = w
        .core
        .threads()
        .entries(&w.planner)
        .await
        .unwrap()
        .last()
        .unwrap()
        .id
        .clone();
    let fork = w
        .core
        .harness()
        .fork_thread("fork".into(), &w.planner, &at)
        .await
        .unwrap();
    let (forked, forked_text) = w.launch(&fork.id, "on-fork").await;
    assert_eq!(forked, "Completed", "{forked_text}");
    assert!(forked_text.contains("features.plugins=false"));

    // Saved access belongs to one profile: another Codex home sees none of it.
    let other = w
        .core
        .extensions()
        .native_access(&w.project, NativeCli::ClaudeCode)
        .await
        .map(|a| a.saved.len())
        .unwrap_or(0);
    let other_profile_resume_calls = other;
    assert_eq!(other_profile_resume_calls, 0);
    w.close().await;
}

/// A plugin installed from OpenAI's remote catalog, as `codex plugin add` caches it.
fn remote(home: &Path, name: &str, skills: &[&str]) {
    let package = home.join("plugins/cache/openai-curated-remote").join(name);
    let version = package.join("1.0");
    std::fs::create_dir_all(version.join(".codex-plugin")).unwrap();
    std::fs::write(
        package.join(".codex-remote-plugin-install.json"),
        format!(r#"{{"schema_version":1,"remote_plugin_id":"plugin_{name}"}}"#),
    )
    .unwrap();
    std::fs::write(
        version.join(".codex-plugin/plugin.json"),
        format!(r#"{{"name":"{name}","version":"1.0","skills":"./skills/"}}"#),
    )
    .unwrap();
    for skill_name in skills {
        skill(&version, skill_name, "Use it.");
    }
}

#[tokio::test]
async fn remote_catalog_plugin_is_switched_by_its_remote_key() {
    let w = World::start().await;
    remote(&w.home, "visualize", &["chart", "table"]);
    remote(&w.home, "pets", &["pets"]);
    for role in [NativeRole::Planner, NativeRole::UiUx] {
        assert!(w.agent_row("visualize", role).await, "{role:?}");
    }
    w.decide("visualize", NativeRole::Planner, true, "grant")
        .await;
    w.decide("table", NativeRole::Planner, false, "table-off")
        .await;
    w.decide("visualize", NativeRole::UiUx, true, "grant-designer")
        .await;

    let (status, planner) = w.launch(&w.planner, "remote").await;
    assert_eq!(status, "Completed", "{planner}");
    let args: Vec<String> = serde_json::from_str(&planner).unwrap();
    let table = args
        .iter()
        .find(|a| a.starts_with("plugins={"))
        .expect("one plugins table");
    for entry in [
        r#""visualize@openai-curated-remote"={enabled=true}"#,
        r#""pets@openai-curated-remote"={enabled=false}"#,
        r#""kit@personal"={enabled=false}"#,
    ] {
        assert!(table.contains(entry), "{entry}: {table}");
    }
    assert!(args.contains(&r#"skills.config=[{name="visualize:table",enabled=false}]"#.into()));
    let design = w
        .core
        .extensions()
        .native_opening(&w.project, CLI, NativeRole::UiUx)
        .await
        .unwrap();
    assert_eq!(design.skills(), ["visualize:chart", "visualize:table"]);
    assert!(design.codex_disabled_skills().is_empty());
    w.close().await;
}

#[tokio::test]
async fn plugin_grant_delivers_every_skill_and_nothing_else() {
    let w = World::start().await;
    for role in [NativeRole::Planner, NativeRole::UiUx] {
        let open = || w.core.extensions().native_opening(&w.project, CLI, role);
        w.decide("kit", role, true, &format!("grant-{role:?}"))
            .await;
        let all = open().await.unwrap();
        assert_eq!(all.skills(), ["kit:layout", "kit:sibling"]);
        let active: Vec<_> = all.codex_plugins().iter().filter(|p| p.enabled).collect();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].disabled_servers, ["kit-docs"]);
        w.decide("sibling", role, false, &format!("off-{role:?}"))
            .await;
        let one = open().await.unwrap();
        assert_eq!(one.skills(), ["kit:layout"]);
        assert_eq!(one.codex_disabled_skills(), ["kit:sibling"]);
        w.decide("sibling", role, true, &format!("on-{role:?}"))
            .await;
        assert_eq!(open().await.unwrap().skills(), all.skills());
    }
    w.close().await;
}
