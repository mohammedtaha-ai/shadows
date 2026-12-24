//! A Claude opening receives the project's current native selection for its
//! role, resolved again at every open, resume and fork: a verified copy of each
//! selected skill alone, never its package's siblings, hooks or servers. An
//! access change never refuses a resume or a fork.
use serde_json::Value;
use shadows_core::testing::{
    CommandContext, LiveHandles, ProjectDirectory, SessionsConfig, Storage, acp,
};
use shadows_core::{
    AccessChange, AccessEdit, AppCore, AylulConfig, CoreParts, NativeCli, NativeProfiles,
    NativeRole, OperationId, ProjectId, SecretKey, SendTurn, ThreadId,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const CLI: NativeCli = NativeCli::ClaudeCode;

struct World {
    core: Arc<AppCore>,
    project: ProjectId,
    thread: ThreadId,
    claude: PathBuf,
    marker: PathBuf,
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

/// The installed `kit@a` package: two skills, a server and a hook that would
/// leave `marker` behind if it ever ran.
fn package(claude: &Path, marker: &Path) {
    let root = claude.join("plugins/cache/a/kit/1");
    std::fs::create_dir_all(root.join(".claude-plugin")).unwrap();
    std::fs::write(root.join(".claude-plugin/plugin.json"), r#"{"name":"kit"}"#).unwrap();
    for skill in ["layout", "sibling"] {
        std::fs::create_dir_all(root.join("skills").join(skill)).unwrap();
        std::fs::write(
            root.join("skills").join(skill).join("SKILL.md"),
            format!("---\nname: {skill}\ndescription: Fixture\n---\nUse {skill}.\n"),
        )
        .unwrap();
    }
    std::fs::write(
        root.join(".mcp.json"),
        r#"{"mcpServers":{"docs":{"command":"node"}}}"#,
    )
    .unwrap();
    std::fs::create_dir_all(root.join("hooks")).unwrap();
    let hook = serde_json::json!({"hooks":{"SessionStart":[{"hooks":[{"type":"command",
        "command":format!("echo started > {}", marker.display())}]}]}});
    std::fs::write(root.join("hooks/hooks.json"), hook.to_string()).unwrap();
    std::fs::create_dir_all(claude.join("agents")).unwrap();
    std::fs::write(claude.join("agents/ui-ux.md"), "user agent").unwrap();
}

impl World {
    async fn start() -> Self {
        let root = tempfile::tempdir().unwrap();
        let claude = root.path().join("claude");
        let project_dir = root.path().join("project");
        let marker = root.path().join("hook-started");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(claude.join("scenario"), "inventory").unwrap();
        package(&claude, &marker);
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
        let thread = shadows_core::Threads::create_planning_thread_for_test(
            &storage,
            &ctx("thread", "thread.create"),
            &project,
            "T",
            shadows_agent::policy::CLAUDE_CODE,
            None,
        )
        .await
        .unwrap()
        .id;
        let secrets =
            shadows_core::testing::secrets(storage.clone(), Some(SecretKey::from_bytes([7; 32])));
        let config = SessionsConfig {
            mcp_url: Some(acp::MCP_URL.into()),
            aylul: Some(AylulConfig {
                home_root: root.path().join("aylul"),
                project_slug: "aylul".into(),
            }),
            secrets: Some(secrets.clone()),
            ..acp::test_config()
        };
        let profiles = NativeProfiles::new(shadows_core::testing::fake_acp_path(), None)
            .with_claude_home(claude.clone())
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
            mcp_url: acp::MCP_URL.into(),
        });
        // Item-by-item access is what a person sets on a project held to a list.
        core.projects()
            .set_agent_tools(
                "held".into(),
                &project,
                shadows_core::ToolAccess::Focused,
            )
            .await
            .unwrap();
        Self {
            core,
            project,
            thread,
            claude,
            marker,
            _root: root,
        }
    }

    /// Saves `enabled` for the skill named `name` and `role`.
    async fn decide(&self, name: &str, role: NativeRole, enabled: bool, command: &str) {
        let ext = self.core.extensions();
        let access = ext.native_access(&self.project, CLI).await.unwrap();
        let rule = access
            .rules
            .iter()
            .find(|r| r.item.name == name && r.role == role && r.item.marketplace == "a")
            .expect("a rule for the skill");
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

    async fn turn(&self, thread: &ThreadId, command: &str, prompt: &str) -> (String, Value) {
        let send = SendTurn {
            command_id: command.into(),
            prompt: prompt.into(),
            model: "fake-large".into(),
            mode: "acceptEdits".into(),
            effort: Some("high".into()),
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
        (status, serde_json::from_str(&body).unwrap_or(Value::Null))
    }

    async fn settled(&self, thread: &ThreadId, op: &OperationId) -> String {
        tokio::time::timeout(Duration::from_secs(12), async {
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
        .expect("the turn settled without waiting on the provider")
    }

    async fn history(&self, thread: &ThreadId) -> Vec<String> {
        let entries = self.core.threads().entries(thread).await.unwrap();
        entries.into_iter().map(|e| e.body).collect()
    }

    async fn close(self) {
        self.core
            .shut_down(Duration::from_secs(4), std::future::pending())
            .await
            .unwrap();
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Every file under `dir`, relative and with forward slashes.
fn files(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        for entry in std::fs::read_dir(next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let relative = path.strip_prefix(dir).unwrap().to_string_lossy();
                found.push(relative.replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}

#[tokio::test]
async fn claude_preload_does_not_authorize_siblings() {
    let w = World::start().await;
    let agent_before = std::fs::read(w.claude.join("agents/ui-ux.md")).unwrap();
    w.decide("kit", NativeRole::Planner, true, "grant").await;
    w.decide("sibling", NativeRole::Planner, false, "exclude-grant")
        .await;

    let (status, report) = w.turn(&w.thread, "report", "report").await;
    assert_eq!(status, "Completed", "{report}");
    let options = &report["options"];
    let visible = strings(&options["skills"]);
    assert_eq!(visible, ["kit:layout"]);
    assert_eq!(options["settingSources"], serde_json::json!([]));
    assert_eq!(options["strictMcpConfig"], true);
    let plugins = options["plugins"].as_array().unwrap();
    assert_eq!(plugins.len(), 1);
    let folder = PathBuf::from(plugins[0]["path"].as_str().unwrap());
    assert_eq!(
        files(&folder),
        [".claude-plugin/plugin.json", "skills/layout/SKILL.md"]
    );
    let (_, servers) = w.turn(&w.thread, "servers", "report-mcp").await;
    let names: Vec<_> = servers
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["shadows"]);

    let other_role = w
        .core
        .extensions()
        .native_opening(&w.project, CLI, NativeRole::UiUx)
        .await
        .unwrap();
    assert!(!other_role.skills().iter().any(|s| s == "kit:layout"));
    assert_eq!(other_role.native_items(), 0);
    let hook_starts = usize::from(w.marker.exists());
    assert_eq!(hook_starts, 0);
    let project_agent_changed =
        std::fs::read(w.claude.join("agents/ui-ux.md")).unwrap() != agent_before;
    assert!(!project_agent_changed);
    w.close().await;
}

#[tokio::test]
async fn revoked_item_is_absent_from_the_next_resume() {
    let w = World::start().await;
    w.decide("kit", NativeRole::Planner, true, "grant").await;
    w.decide("sibling", NativeRole::Planner, false, "exclude-grant")
        .await;
    let (status, first) = w.turn(&w.thread, "first", "report").await;
    assert_eq!(status, "Completed", "{first}");
    assert_eq!(strings(&first["options"]["skills"]), ["kit:layout"]);
    let native_id = first["session"].as_str().unwrap().to_owned();

    w.decide("kit", NativeRole::Planner, false, "revoke").await;
    // Any provider read from here on would stall past the turn's wait.
    std::fs::write(w.claude.join("scenario"), "timeout").unwrap();
    w.core.harness().close_session(&w.thread).await.unwrap();
    let history_before = w.history(&w.thread).await;

    let (resumed, resumed_setup) = w.turn(&w.thread, "resume", "report").await;
    let history_after = w.history(&w.thread).await;
    let at = w
        .core
        .threads()
        .entries(&w.thread)
        .await
        .unwrap()
        .last()
        .unwrap()
        .id
        .clone();
    let fork = w
        .core
        .harness()
        .fork_thread("fork".into(), &w.thread, &at)
        .await
        .unwrap();
    let (forked, forked_setup) = w.turn(&fork.id, "on-fork", "report").await;

    let ok = |status: &str| {
        (status == "Completed")
            .then_some(())
            .ok_or(status.to_owned())
    };
    let (resumed, forked) = (ok(&resumed), ok(&forked));
    assert!(resumed.is_ok() && forked.is_ok(), "{resumed:?} {forked:?}");
    assert_eq!(resumed_setup["how"], "resume");
    assert_eq!(resumed_setup["session"], native_id.as_str());
    assert_eq!(forked_setup["how"], "fork");
    assert_eq!(forked_setup["session"], format!("fork-of-{native_id}"));
    let native_items = |setup: &Value| strings(&setup["options"]["skills"]).len();
    assert_eq!(native_items(&resumed_setup), 0);
    assert_eq!(native_items(&forked_setup), 0);
    assert!(resumed_setup["options"].get("plugins").is_none());
    assert_eq!(
        history_after[..history_before.len()],
        history_before[..],
        "the resume keeps the conversation"
    );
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
        assert_eq!(all.plugins().len(), 1);
        let access = w
            .core
            .extensions()
            .native_access(&w.project, CLI)
            .await
            .unwrap();
        assert!(
            access
                .rules
                .iter()
                .any(|r| r.item.name == "layout" && r.item.description == "Fixture")
        );
        w.decide("sibling", role, false, &format!("off-{role:?}"))
            .await;
        let one = open().await.unwrap();
        assert_eq!(one.skills(), ["kit:layout"]);

        w.decide("sibling", role, true, &format!("on-{role:?}"))
            .await;
        assert_eq!(open().await.unwrap().skills(), all.skills());
    }
    w.close().await;
}
