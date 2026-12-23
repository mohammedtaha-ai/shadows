use serde_json::{Value, json};
use shadows_core::{
    AylulConfig, NativeCli, NativeProfiles, NativeRole, StorageError, ThreadId, Threads,
    testing::{SessionsConfig, Storage, acp, fake_acp_path},
};
use std::path::Path;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/listening.rs"]
mod listening;
#[path = "fixtures/native.rs"]
mod native;
#[path = "fixtures/plan.rs"]
mod plan;

struct PairEvidence {
    linked: Vec<String>,
    direct: Vec<String>,
    planner: Vec<String>,
}

impl PairEvidence {
    fn isolated(&self) -> bool {
        let has = |set: &[String], name: &str| set.iter().any(|t| t == name);
        has(&self.linked, "design_session_report")
            && !has(&self.linked, "design_target_suggest")
            && has(&self.direct, "design_target_suggest")
            && !has(&self.direct, "design_session_report")
            && !has(&self.planner, "mockup_save")
            && !has(&self.linked, "plan_edit")
            && !has(&self.direct, "plan_edit")
    }
}

#[tokio::test]
async fn crossed_sessions_never_share_authority() {
    for planner in [NativeCli::ClaudeCode, NativeCli::Codex] {
        for designer in [NativeCli::ClaudeCode, NativeCli::Codex] {
            let mut observed = run_pair(planner, designer).await;
            assert!(observed.isolated(), "{planner:?}/{designer:?}");
            observed.direct.push("design_session_report".into());
            assert!(!observed.isolated(), "accepted an overbroad inventory");
        }
    }
}

fn name(cli: NativeCli) -> &'static str {
    match cli {
        NativeCli::ClaudeCode => "claude-code",
        NativeCli::Codex => "codex",
    }
}

async fn roles(
    a: &app::App,
    planner: NativeCli,
    designer: NativeCli,
) -> (ThreadId, ThreadId, ThreadId) {
    let project = a.project.clone();
    let parent = Threads::create_planning_thread_for_test(
        &a.storage,
        &app::ctx("pair", "thread.create"),
        &project,
        "Pair",
        name(planner),
        None,
    )
    .await
    .unwrap()
    .id;
    a.storage
        .write_txn_as::<_, _, StorageError>(move |tx| {
            Box::pin(async move {
                let now = Storage::now();
                let offer = Threads::record_design_offer_in(tx, &parent, vec![]).await?;
                let linked =
                    Threads::create_design_child_in(tx, &project, &offer, name(designer), &now)
                        .await?;
                let direct =
                    Threads::create_designer_in(tx, &project, "Direct", name(designer), &[], &now)
                        .await?;
                assert_ne!(linked.id, direct.id);
                Ok((parent, linked.id, direct.id))
            })
        })
        .await
        .unwrap()
}

async fn inventory(
    server: &listening::Listening,
    thread: &ThreadId,
    denied: &'static str,
) -> Vec<String> {
    let client = listening::thread_client(server, thread).await;
    let tools = client.list_all_tools().await.unwrap();
    let refusal = client
        .call_tool(rmcp::model::CallToolRequestParams::new(denied))
        .await
        .unwrap_err();
    assert!(refusal.to_string().contains("tool not found"), "{refusal}");
    client.cancel().await.unwrap();
    tools.into_iter().map(|t| t.name.into_owned()).collect()
}

async fn server(root: &Path) -> listening::Listening {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let mcp = format!("{base}/mcp");
    let config = SessionsConfig {
        mcp_url: Some(mcp.clone()),
        aylul: Some(AylulConfig {
            home_root: root.join("aylul"),
            project_slug: "aylul".into(),
        }),
        ..acp::test_config()
    };
    for folder in ["claude", "codex", "project", "aylul/library"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    for cli in ["claude", "codex"] {
        std::fs::write(root.join(cli).join("scenario"), "change-pair").unwrap();
    }
    let profiles =
        NativeProfiles::new(fake_acp_path(), Some((fake_acp_path(), root.join("codex"))))
            .with_claude_home(root.join("claude"))
            .isolated_fixture();
    let app = app::assemble_profiles(
        &root.join("project"),
        config,
        &mcp,
        true,
        acp::fake_adapter(),
        profiles,
    )
    .await;
    let router = app.router.clone();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    listening::Listening { base, app }
}

async fn change(a: &app::App, base: &str, action: &str) {
    let review = native::review(a, base, action, action).await;
    let (status, receipt) = app::post(a, &format!("{base}/changes"), review).await;
    assert_eq!(status, 200, "{receipt}");
    assert_eq!(receipt["state"], "succeeded", "{receipt}");
}

async fn edit(a: &app::App, url: &str, item: &Value, enabled: bool) {
    let (_, access) = app::call(a, "GET", url, None).await;
    let request = json!({"command_id":app::fresh_command(),"expected_profile":access["profile_id"],
    "expected_revision":access["revision"],"changes":[{
      "item_key":item["key"],"item_revision":item["revision"],"role":"ui_ux","enabled":enabled
    }]});
    let (status, ack) = app::call(a, "PUT", url, Some(request)).await;
    assert_eq!(status, 200, "{ack}");
}

async fn run_pair(planner: NativeCli, designer: NativeCli) -> PairEvidence {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let server = server(dir).await;
    let a = &server.app;
    let project = &a.project;
    let service = a.core.extensions();
    let library = serde_json::to_value(service.extensions().await.unwrap()).unwrap();
    let markers = [
        dir.join("aylul/library/local.md"),
        dir.join("project/CLAUDE.md"),
    ];
    for file in &markers {
        std::fs::write(file, b"unchanged").unwrap()
    }
    let (parent, linked, direct) = roles(a, planner, designer).await;
    let entries = format!("/api/threads/{direct}/entries");
    let before = app::call(a, "GET", &entries, None).await;
    assert_eq!(before.0, 200);
    let base = format!("/api/extensions/native/{}", name(designer));
    let url = format!("/api/projects/{project}/native-access/{}", name(designer));
    change(a, &base, "install").await;
    let (_, skills) = app::call(a, "GET", &format!("{base}?tab=skills"), None).await;
    let sibling = skills["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "sibling")
        .unwrap_or_else(|| panic!("missing skill {skills}"));
    let installed = app::call(a, "GET", &format!("{base}?tab=installed"), None)
        .await
        .1;
    let item = &installed["items"][0];
    edit(a, &url, item, true).await;
    edit(a, &url, sibling, false).await;
    let opening = |role| service.native_opening(project, designer, role);
    let selected = opening(NativeRole::UiUx).await.unwrap();
    assert_eq!(selected.skills(), ["layout:layout"], "{selected:?}");
    assert_eq!(
        opening(NativeRole::Planner).await.unwrap().native_items(),
        0
    );
    assert_eq!(
        service
            .native_opening(project, planner, NativeRole::Planner)
            .await
            .unwrap()
            .native_items(),
        0
    );
    let (other, _) = app::other_project(a).await;
    assert_eq!(
        service
            .native_opening(&other, designer, NativeRole::UiUx)
            .await
            .unwrap()
            .native_items(),
        0
    );
    let result = PairEvidence {
        planner: inventory(&server, &parent, "mockup_save").await,
        linked: inventory(&server, &linked, "design_target_suggest").await,
        direct: inventory(&server, &direct, "design_session_report").await,
    };
    let folder = if designer == NativeCli::Codex {
        "codex"
    } else {
        "claude"
    };
    let path = dir
        .join(folder)
        .join("plugins/cache/personal/layout/1/skills/layout/SKILL.md");
    std::fs::write(path, "---\nname: layout\n---\nUpdated").unwrap();
    let stale = opening(NativeRole::UiUx).await.unwrap();
    assert_eq!(stale.native_items(), 0);
    assert_eq!(stale.left_out().len(), 1);
    edit(a, &url, item, false).await;
    assert!(
        opening(NativeRole::UiUx)
            .await
            .unwrap()
            .left_out()
            .is_empty()
    );
    change(a, &base, "remove").await;
    assert_eq!(app::call(a, "GET", &entries, None).await, before);
    assert_eq!(
        serde_json::to_value(service.extensions().await.unwrap()).unwrap(),
        library
    );
    for file in markers {
        assert_eq!(std::fs::read(file).unwrap(), b"unchanged")
    }
    app::shut_down_app(server.app).await;
    result
}

#[tokio::test]
async fn a_designer_keeps_its_cli_unless_the_person_holds_it() {
    let tmp = tempfile::tempdir().unwrap();
    let a = server(tmp.path()).await.app;
    let (_, _, thread) = roles(&a, NativeCli::ClaudeCode, NativeCli::ClaudeCode).await;
    let options = || async {
        let done =
            app::start_and_finish_on(&a, thread.as_str(), "report", app::default_settings()).await;
        assert_eq!(done.status_kind, "Completed", "{done:?}");
        let body = app::last_agent_entry_on(&a, thread.as_str()).await.body;
        serde_json::from_str::<Value>(&body).unwrap()["options"].clone()
    };
    let full = options().await;
    for held in ["tools", "settingSources", "skills", "strictMcpConfig"] {
        assert!(full.get(held).is_none_or(Value::is_null), "{held}: {full}");
    }
    let url = format!("/api/projects/{}/agent-tools", a.project);
    let body = json!({"command_id":"hold","tools":"focused"});
    assert_eq!(app::call(&a, "PUT", &url, Some(body)).await.0, 200);
    a.sessions.terminate(&thread).await.unwrap();
    let focused = options().await;
    assert_eq!(focused["tools"], json!(["Read", "Grep", "Glob", "Skill"]));
    assert_eq!(focused["settingSources"], json!([]));
    assert_eq!(focused["strictMcpConfig"], true);
    app::shut_down_app(a).await;
}
