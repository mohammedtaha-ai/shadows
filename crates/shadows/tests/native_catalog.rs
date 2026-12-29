use crate::app;
use crate::native;

#[tokio::test]
async fn stalled_codex_does_not_hide_installed_or_claude() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let app = native::both(dir, "stall").await;
    let market = "/api/extensions/native/codex?tab=marketplace";
    let fast = async {
        let installed = "/api/extensions/native/codex?tab=installed";
        let (one, two) = tokio::join!(
            app::call(&app, "GET", installed, None),
            app::call(&app, "GET", installed, None)
        );
        assert_eq!(one, two);
        assert_eq!(one.1["items"].as_array().unwrap().len(), 1);
        assert!(one.1["items"][0]["version"].is_null());
        let claude = "/api/extensions/native/claude-code?tab=marketplace";
        assert_eq!(
            app::call(&app, "GET", claude, None).await.1["status"],
            "ready"
        );
        let url = format!("/api/projects/{}/planner-instructions", app.project);
        let body = serde_json::json!({"body":"test","command_id":"save"});
        assert_eq!(app::call(&app, "PUT", &url, Some(body)).await.0, 200);
    };
    let (result, fast) = tokio::join!(
        app::call(&app, "GET", market, None),
        tokio::time::timeout(std::time::Duration::from_secs(10), fast)
    );
    fast.unwrap();
    assert_eq!(result.1["status"], "timeout");
    assert_eq!(
        std::fs::read_to_string(dir.join("codex/installed")).unwrap(),
        "1"
    );
    assert!(!dir.join("codex/finished").exists());
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn failed_refresh_keeps_snapshot_visibly_stale() {
    let tmp = tempfile::tempdir().unwrap();
    let app = native::both(tmp.path(), "regular").await;
    let url = "/api/extensions/native/codex?tab=marketplace";
    let first = app::call(&app, "GET", url, None).await.1;
    assert_eq!(first["status"], "ready");
    assert_eq!(first["items"][0]["name"], "layout");
    let mode = tmp.path().join("codex/scenario");
    for (input, status) in [
        ("unknown", "unsupported"),
        ("invalid", "invalid_output"),
        ("logout", "setup_required"),
    ] {
        std::fs::write(&mode, input).unwrap();
        let page = app::call(&app, "GET", &format!("{url}&refresh=true"), None)
            .await
            .1;
        assert_eq!(page["status"], status);
        assert_eq!(page["items"], first["items"]);
        assert_eq!(page["stale"], true);
        assert_eq!(app::call(&app, "GET", url, None).await.1["stale"], true);
    }
    app::shut_down_app(app).await;
    let app = native::fixture("regular").await;
    assert_eq!(
        app::call(&app, "GET", url, None).await.1["status"],
        "unavailable"
    );
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn invalid_or_stalled_children_never_return_an_inventory() {
    let mut checks = tokio::task::JoinSet::new();
    for mode in ["utf8", "overflow", "flood", "timeout"] {
        checks.spawn(async move {
            let app = native::fixture(mode).await;
            let url = "/api/extensions/native/claude-code?tab=marketplace";
            let (code, body) = app::call(&app, "GET", url, None).await;
            assert_eq!(code, 200);
            let status = if mode == "timeout" {
                "timeout"
            } else {
                "invalid_output"
            };
            assert_eq!(body["status"], status, "{mode}");
            assert_eq!(body["items"], serde_json::json!([]));
            app::shut_down_app(app).await;
        });
    }
    while let Some(result) = checks.join_next().await {
        result.unwrap();
    }
}

#[tokio::test]
async fn claude_catalog_is_scoped_and_paged() {
    let app = native::fixture("regular").await;
    let url = "/api/extensions/native/claude-code?tab=marketplace";
    let (status, first) = app::call(&app, "GET", url, None).await;
    assert_eq!(status, 200, "{first}");
    assert_eq!(first["items"].as_array().unwrap().len(), 40);
    assert_ne!(first["items"][0]["key"], first["items"][1]["key"]);
    let body = first.to_string();
    assert!(!body.contains("CANARY") && !body.contains("installPath"));
    let next = format!("{url}&cursor={}", first["next"].as_str().unwrap());
    let (_, second) = app::call(&app, "GET", &next, None).await;
    assert_eq!(second["items"].as_array().unwrap().len(), 1);
    assert!(second["next"].is_null());
    let installed = "/api/extensions/native/claude-code?tab=installed";
    let (_, page) = app::call(&app, "GET", installed, None).await;
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert_eq!(page["items"][0]["installed"], true);
    assert!(!page.to_string().contains("CANARY"));
    let changed = format!("{next}&q=other");
    let (status, moved) = app::call(&app, "GET", &changed, None).await;
    assert_eq!(
        (status, &moved["code"]),
        (409, &serde_json::json!("INVALID_CURSOR"))
    );
    for query in ["limit=0", "limit=101", "limit=bad", "other=1"] {
        let bad = format!("{url}&{query}");
        assert_eq!(app::call(&app, "GET", &bad, None).await.0, 422);
    }
    let search = format!("{url}&q=ITEM40");
    assert_eq!(
        app::call(&app, "GET", &search, None).await.1["items"][0]["name"],
        "item40"
    );
    let refresh = format!("{url}&refresh=true");
    assert_eq!(app::call(&app, "GET", &refresh, None).await.0, 200);
    assert_eq!(app::call(&app, "GET", &next, None).await.0, 409);
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn catalog_groups_by_publisher_and_orders_by_installs() {
    let app = native::fixture("sections").await;
    let url = "/api/extensions/native/claude-code?tab=marketplace";
    let (status, whole) = app::call(&app, "GET", url, None).await;
    assert_eq!(status, 200, "{whole}");
    assert_eq!(
        whole["marketplaces"],
        serde_json::json!([
            {"name":"claude-plugins-official","source":"official","available":3,"installed":1},
            {"name":"anthropic-plugin-directory","source":"directory","available":2,"installed":0},
            {"name":"my-themes","source":"local","available":1,"installed":1}
        ])
    );
    let official = format!("{url}&marketplace=claude-plugins-official&order=installs&limit=2");
    let (_, first) = app::call(&app, "GET", &official, None).await;
    let names = |page: &serde_json::Value| -> Vec<String> {
        let items = page["items"].as_array().unwrap();
        items
            .iter()
            .map(|i| i["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names(&first), ["beta", "alpha"]);
    assert_eq!(first["items"][0]["install_count"], 900);
    assert_eq!(first["marketplaces"], whole["marketplaces"]);
    let cursor = first["next"].as_str().unwrap();
    let (_, second) = app::call(&app, "GET", &format!("{official}&cursor={cursor}"), None).await;
    assert_eq!(names(&second), ["gamma"]);
    assert!(second["items"][0]["install_count"].is_null());
    let by_name = format!("{url}&marketplace=claude-plugins-official&limit=2&cursor={cursor}");
    assert_eq!(app::call(&app, "GET", &by_name, None).await.0, 409);
    let other = format!("{url}&marketplace=my-themes&order=installs&limit=2&cursor={cursor}");
    assert_eq!(app::call(&app, "GET", &other, None).await.0, 409);
    let directory = format!("{url}&marketplace=anthropic-plugin-directory");
    let (_, page) = app::call(&app, "GET", &directory, None).await;
    assert_eq!(names(&page), ["loose", "palette"]);
    assert!(page["items"][0]["publisher"].is_null());
    assert_eq!(page["items"][1]["publisher"], "asia-dev-team");
    // Claude Code's own plugins stay installed items, never a marketplace.
    let installed = "/api/extensions/native/claude-code?tab=installed";
    let (_, page) = app::call(&app, "GET", installed, None).await;
    assert!(names(&page).contains(&"cc-plugin-review".to_owned()));
    assert!(!page["marketplaces"].to_string().contains("builtin"));
    // ...and no project grants them per role: the access list leaves them out.
    let access = format!("/api/projects/{}/native-access/claude-code", app.project);
    let (status, access) = app::call(&app, "GET", &access, None).await;
    assert_eq!(status, 200, "{access}");
    let rules = access["rules"].as_array().unwrap();
    assert!(!rules.is_empty(), "{access}");
    assert!(rules.iter().all(|r| r["item"]["marketplace"] != "builtin"));
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn search_orders_by_relevance_then_the_chosen_order() {
    let app = native::fixture("search").await;
    let url = "/api/extensions/native/claude-code?tab=marketplace";
    let names = async |suffix: &str| -> Vec<String> {
        let (status, page) = app::call(&app, "GET", &format!("{url}{suffix}"), None).await;
        assert_eq!(status, 200, "{page}");
        let items = page["items"].as_array().unwrap();
        items
            .iter()
            .map(|i| format!("{}@{}", i["name"].as_str().unwrap(), i["marketplace"]))
            .collect()
    };
    let (official, directory) = (
        "\"claude-plugins-official\"",
        "\"anthropic-plugin-directory\"",
    );
    let relevant = [
        format!("github@{official}"),
        format!("github@{directory}"),
        format!("github-tools@{official}"),
        format!("agent-github@{official}"),
        format!("aardvark@{official}"),
    ];
    assert_eq!(names("&q=GitHub").await, relevant);
    assert_eq!(names("&q=github&order=installs").await, relevant);
    assert_eq!(names("&q=github&limit=2").await, relevant[..2]);
    let mut whole: Vec<_> = [
        "aardvark",
        "agent-github",
        "github",
        "github-tools",
        "unrelated",
    ]
    .map(|name| format!("{name}@{official}"))
    .to_vec();
    whole.push(format!("github@{directory}"));
    assert_eq!(names("").await, whole);
    app::shut_down_app(app).await;
}
