use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/native.rs"]
mod native;
const BASE: &str = "/api/extensions/native/codex";

#[tokio::test]
async fn switched_profile_rejects_reviewed_install() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let first = native::changes(a.path(), "normal").await;
    let second = native::changes(b.path(), "normal").await;
    let edit = native::review(&first, BASE, "install", "install").await;
    let path = format!("{BASE}/changes");
    let stale = app::call(&second, "POST", &path, Some(edit.clone())).await;
    assert_eq!(stale.0, 409);
    assert!(!b.path().join("codex/writes").exists());
    let mut other = edit.clone();
    other["command_id"] = serde_json::json!("second");
    let (one, two) = tokio::join!(
        app::call(&first, "POST", &path, Some(edit.clone())),
        app::call(&first, "POST", &path, Some(other))
    );
    let (good, bad) = if one.0 == 200 { (one, two) } else { (two, one) };
    assert_eq!(good.1["state"], "succeeded", "{good:?}");
    assert!(matches!(bad.0, 409 | 422));
    let skills = format!("{BASE}?tab=skills");
    let (_, page) = app::call(&first, "GET", &skills, None).await;
    let skill = page["items"][0]["key"].as_str().unwrap();
    let skill_detail = format!("{BASE}/items/{skill}");
    assert_eq!(app::call(&first, "GET", &skill_detail, None).await.0, 200);
    let remove = native::review(&first, BASE, "remove", "remove").await;
    let res = app::call(&first, "POST", &path, Some(remove.clone())).await;
    assert_eq!(res.1["state"], "succeeded");
    assert_eq!(app::call(&first, "POST", &path, Some(remove)).await, res);
    assert_eq!(app::call(&first, "GET", &skill_detail, None).await.0, 404);
    assert_eq!(
        std::fs::read_to_string(a.path().join("codex/writes")).unwrap(),
        "IR"
    );
    assert!(!a.path().join("writes").exists());
    assert!(!a.path().join("library").exists());
    app::shut_down_app(first).await;
    app::shut_down_app(second).await;
}

#[tokio::test]
async fn missing_codex_success_is_not_a_confirmed_install() {
    unsure_codex_change("lost").await;
}

#[tokio::test]
async fn mismatched_codex_success_is_not_a_confirmed_install() {
    unsure_codex_change("malformed").await;
}

async fn unsure_codex_change(mode: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let app = native::changes(tmp.path(), mode).await;
    let edit = native::review(&app, BASE, "install", "lost").await;
    let path = format!("{BASE}/changes");
    let receipt = app::call(&app, "POST", &path, Some(edit.clone())).await;
    assert_eq!(receipt.1["state"], "unknown");
    assert_eq!(app::call(&app, "POST", &path, Some(edit)).await, receipt);
    let remove = native::review(&app, BASE, "remove", "remove").await;
    assert_eq!(app::call(&app, "POST", &path, Some(remove)).await.0, 409);
    assert_eq!(
        std::fs::read_to_string(tmp.path().join("codex/writes")).unwrap(),
        "I"
    );
    app::shut_down_app(app).await;
}
