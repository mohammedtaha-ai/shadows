//! Extension routes return metadata and per-agent switches, never source paths.
use crate::aylul_env::tests::{request, world};
use axum::http::StatusCode;
use serde_json::{Value, json};

#[tokio::test]
async fn extension_routes_round_trip() {
    let w = world(true, true).await;
    let provider =
        serde_json::from_value(json!({"preset":"minimax","models":[{"id":"m"}]})).unwrap();
    w.core
        .providers()
        .create_provider("p".into(), provider)
        .await
        .unwrap();
    w.core
        .agents()
        .create_agent(
            "a".into(),
            shadows_core::AgentInput {
                name: "Agent".into(),
                provider: "minimax".into(),
                default_model: "m".into(),
                character_color: None,
                description: None,
                instructions: None,
                outfit: None,
                engine: None,
            },
        )
        .await
        .unwrap();
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(
        tmp.path().join("SKILL.md"),
        "---\nname: route-skill\ndescription: Test greeting\n---\nsay hi\n",
    )
    .unwrap();
    let body = json!({"command_id":"import","kind":"skill","path":tmp.path()}).to_string();
    let (status, text) = request(&w, "POST", "/api/aylul/extensions", &body).await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(!text.contains(tmp.path().to_str().unwrap()));
    let item: Value = serde_json::from_str(&text).unwrap();
    let id = item["id"].as_str().unwrap();
    let path = format!("/api/aylul/agents/agent/extensions/skill/{id}");
    let toggle = json!({"command_id":"enable","enabled":true}).to_string();
    assert_eq!(request(&w, "PUT", &path, &toggle).await.0, StatusCode::OK);
    let (status, view) = request(&w, "GET", "/api/aylul/agents/agent/extensions", "").await;
    assert_eq!(status, StatusCode::OK);
    // Bundled library skills sit beside the imported one, so find it by id.
    let view: Value = serde_json::from_str(&view).unwrap();
    let imported = view["skills"]
        .as_array()
        .unwrap()
        .iter()
        .find(|skill| skill["id"] == id)
        .unwrap();
    assert_eq!(imported["enabled"], true);
    let (status, view) = request(&w, "GET", "/api/aylul/extensions", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        serde_json::from_str::<Value>(&view).unwrap()["skills"][0]
            .get("enabled")
            .is_none()
    );
    let changed = json!({"command_id":"enable","enabled":false}).to_string();
    assert_eq!(
        request(&w, "PUT", &path, &changed).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        request(&w, "POST", "/api/aylul/extensions", r#"{"kind":"bad"}"#)
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    let del = format!("/api/aylul/extensions/skill/{id}?command_id=delete");
    for _ in 0..2 {
        assert_eq!(
            request(&w, "DELETE", &del, "").await.0,
            StatusCode::NO_CONTENT
        );
    }
    assert_eq!(
        request(
            &w,
            "PUT",
            &path,
            r#"{"command_id":"missing","enabled":true}"#
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    w.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn mcp_routes_answer_names_never_values() {
    let w = world(true, true).await;
    let body = json!({"command_id":"mcp-add","name":"github","transport":{
        "type":"http","url":"https://example.com/mcp",
        "headers":[{"name":"Authorization","value":"synthetic-route-secret"}]}})
    .to_string();
    let (status, text) = request(&w, "POST", "/api/aylul/extensions/mcp", &body).await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(text.contains("Authorization"));
    assert!(!text.contains("synthetic-route-secret"));
    let item: Value = serde_json::from_str(&text).unwrap();
    let path = format!("/api/aylul/extensions/mcp/{}", item["id"].as_str().unwrap());
    let edit = json!({"command_id":"mcp-edit","name":"github","transport":{
        "type":"http","url":"https://example.com/mcp","headers":[{"name":"Authorization"}]}})
    .to_string();
    let (status, text) = request(&w, "PUT", &path, &edit).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!text.contains("synthetic-route-secret"));
    let delete = format!("{path}?command_id=mcp-delete");
    assert_eq!(
        request(&w, "DELETE", &delete, "").await.0,
        StatusCode::NO_CONTENT
    );
    w.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn folder_import_refuses_mcp() {
    let w = world(true, true).await;
    let body = json!({"command_id":"folder","kind":"mcp","path":"/tmp"}).to_string();
    assert_eq!(
        request(&w, "POST", "/api/aylul/extensions", &body).await.0,
        StatusCode::BAD_REQUEST
    );
    w.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
