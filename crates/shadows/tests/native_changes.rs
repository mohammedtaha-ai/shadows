use serde_json::json;
use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/native.rs"]
mod native;
const BASE: &str = "/api/extensions/native/claude-code";

#[tokio::test]
async fn dropping_an_uninstall_waiter_keeps_one_claim() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("present"), "1").unwrap();
    let app = native::changes(dir, "delay").await;
    let edit = native::review(&app, BASE, "remove", "cancelled").await;
    let path = format!("{BASE}/changes");
    let waited = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::select! {
            _ = app::call(&app, "POST", &path, Some(edit.clone())) => panic!("too early"),
            _ = async {
                while !dir.join("writes").exists() {
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
            } => {}
        }
        loop {
            let result = app::call(&app, "GET", &format!("{path}/cancelled"), None).await;
            if result.1["state"] != "running" {
                break result;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(waited.1["state"], "succeeded");
    assert_eq!(waited, app::call(&app, "POST", &path, Some(edit)).await);
    assert_eq!(std::fs::read_to_string(dir.join("writes")).unwrap(), "R");
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn crash_after_spawn_never_reinstalls() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let app = native::changes(dir, "lost").await;
    let edit = native::review(&app, BASE, "install", "first").await;
    let path = format!("{BASE}/changes");
    let status = format!("{path}/first");
    assert_eq!(app::call(&app, "GET", &status, None).await.0, 404);
    let (code, receipt) = app::call(&app, "POST", &path, Some(edit.clone())).await;
    assert_eq!(code, 200, "{receipt}");
    assert_eq!(receipt["state"], "unknown");
    app::shut_down_app(app).await;
    let app = native::changes(dir, "normal").await;
    let replay = app::call(&app, "POST", &path, Some(edit.clone())).await;
    assert_eq!(replay.1, receipt);
    let mut other = edit.clone();
    other["action"] = json!("remove");
    assert_eq!(app::call(&app, "POST", &path, Some(other)).await.0, 409);
    let observe = format!("{status}/reconcile");
    let body = json!({"command_id":"read-1"});
    let result = app::call(&app, "POST", &observe, Some(body.clone())).await;
    assert_eq!(result.1["state"], "observed_present", "{result:?}");
    assert_eq!(result, app::call(&app, "POST", &observe, Some(body)).await);
    assert_eq!(std::fs::read_to_string(dir.join("writes")).unwrap(), "I");
    let remove = native::review(&app, BASE, "remove", "second").await;
    let result = app::call(&app, "POST", &path, Some(remove)).await;
    assert_eq!(result.1["state"], "succeeded", "{result:?}");
    assert_eq!(std::fs::read_to_string(dir.join("writes")).unwrap(), "IR");
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn running_claim_is_visible_and_does_not_hold_writer() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let app = native::changes(dir, "delay").await;
    let edit = native::review(&app, BASE, "install", "test").await;
    let path = format!("{BASE}/changes");
    let first = app::call(&app, "POST", &path, Some(edit.clone()));
    let check = async {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while !dir.join("writes").exists() {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
        let url = format!("/api/projects/{}/planner-instructions", app.project);
        let body = json!({"command_id":"write","body":"test"});
        assert_eq!(app::call(&app, "PUT", &url, Some(body)).await.0, 200);
        let status = format!("{path}/test");
        assert_eq!(
            app::call(&app, "GET", &status, None).await.1["state"],
            "running"
        );
        let replay = app::call(&app, "POST", &path, Some(edit.clone())).await;
        assert_eq!(replay.1["state"], "running");
        let body = json!({"command_id":"observe"});
        let check = app::call(&app, "POST", &format!("{status}/reconcile"), Some(body)).await;
        assert_eq!(check.0, 409);
    };
    let (result, _) = tokio::join!(first, check);
    assert_eq!(result.1["state"], "succeeded");
    assert_eq!(std::fs::read_to_string(dir.join("writes")).unwrap(), "I");
    app::shut_down_app(app).await;
}
