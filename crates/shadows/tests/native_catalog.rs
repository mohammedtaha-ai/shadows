use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/native.rs"]
mod native;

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
    assert_eq!(app::call(&app, "GET", &changed, None).await.0, 409);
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
