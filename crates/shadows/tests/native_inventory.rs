use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/native.rs"]
mod native;

#[tokio::test]
async fn component_identity_and_unknown_inventory() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let app = native::both(root, "regular").await;
    std::fs::write(root.join("scenario"), "inventory").unwrap();
    for market in ["a", "b"] {
        let package = root.join("plugins/cache").join(market).join("kit/1");
        let skill = package.join("skills/layout");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(
            skill.join("SKILL.md"),
            "---\nname: layout\ndescription: Test\n---\n",
        )
        .unwrap();
        let plugin = package.join(".claude-plugin");
        std::fs::create_dir_all(&plugin).unwrap();
        // The installed row's own description comes from its manifest.
        std::fs::write(
            plugin.join("plugin.json"),
            r#"{"name":"kit","version":"1","description":"Kit tools"}"#,
        )
        .unwrap();
        let mcp =
            serde_json::json!({"mcpServers":{"help":{"command":"CANARY","env":{"KEY":"CANARY"}}}});
        std::fs::write(package.join(".mcp.json"), mcp.to_string()).unwrap();
    }
    let base = "/api/extensions/native/claude-code";
    let get = async |suffix: &str| app::call(&app, "GET", &format!("{base}{suffix}"), None).await;
    let (_, page) = get("?tab=skills").await;
    let skills = page["items"].as_array().unwrap();
    assert_eq!(skills.len(), 2);
    assert_ne!(skills[0]["key"], skills[1]["key"]);
    assert_ne!(skills[0]["parent_key"], skills[1]["parent_key"]);
    let parent = skills[0]["parent_key"].as_str().unwrap();
    let (code, detail) = get(&format!("/items/{parent}")).await;
    assert_eq!(code, 200);
    assert_eq!(detail["item"]["key"], parent);
    assert_eq!(detail["item"]["description"], "Kit tools");
    assert_eq!(detail["components"].as_array().unwrap().len(), 2);
    assert!(!detail.to_string().contains("CANARY"));
    assert_eq!(
        get("?tab=mcp").await.1["items"].as_array().unwrap().len(),
        2
    );
    let (_, installed) = get("?tab=installed").await;
    let rows = installed["items"].as_array().unwrap();
    let kit = rows.iter().find(|i| i["name"] == "kit").unwrap();
    assert_eq!(kit["description"], "Kit tools");
    let missing = installed["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "missing")
        .unwrap()["key"]
        .as_str()
        .unwrap();
    let (_, ambiguous) = get(&format!("/items/{missing}")).await;
    assert_eq!(ambiguous["inventory"], "unknown");
    assert_eq!(ambiguous["actions"], serde_json::json!([]));
    assert_eq!(get("/items/not-a-key").await.0, 422);
    let other = format!("/api/extensions/native/codex/items/{parent}");
    assert_eq!(app::call(&app, "GET", &other, None).await.0, 404);
    let file = root.join("plugins/cache/a/kit/1/.claude-plugin/plugin.json");
    std::fs::write(&file, r#"{"name":"kit","skills":"../outside"}"#).unwrap();
    let file = root.join("plugins/cache/b/kit/1/.mcp.json");
    std::fs::write(&file, r#"{"mcpServers":{"help":{},"HELP":{}}}"#).unwrap();
    let (_, page) = get("?tab=skills&refresh=true").await;
    assert_eq!(page["items"], serde_json::json!([]));
    let (_, detail) = get(&format!("/items/{parent}")).await;
    assert_eq!(detail["inventory"], "unknown");
    assert!(!detail.to_string().contains("CANARY"));
    assert!(!root.join("component-started").exists());
    app::shut_down_app(app).await;
}
