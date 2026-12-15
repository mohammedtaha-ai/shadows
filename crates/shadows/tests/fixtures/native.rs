#![allow(dead_code)]
use super::app;
use shadows_core::{NativeProfiles, testing::fake_acp_path};

pub async fn changes(dir: &std::path::Path, mode: &str) -> app::App {
    let home = dir.join("codex");
    std::fs::create_dir_all(&home).unwrap();
    for folder in [dir, home.as_path()] {
        std::fs::write(folder.join("scenario"), format!("change-{mode}")).unwrap();
    }
    // An offline profile keeps its home, so its identity holds, and has no CLI to read.
    let codex = match mode {
        "offline" => dir.join("absent-codex"),
        _ => fake_acp_path(),
    };
    let profiles = NativeProfiles::new(fake_acp_path(), Some((codex, home)))
        .with_claude_home(dir.to_owned())
        .isolated_fixture();
    let app = app::test_app_with_native(dir, profiles).await;
    app.core.extensions().recover_native().await.unwrap();
    app
}

pub async fn review(app: &app::App, base: &str, action: &str, id: &str) -> serde_json::Value {
    let url = format!("{base}?tab=marketplace&refresh=true");
    let (_, page) = app::call(app, "GET", &url, None).await;
    let item = &page["items"][0];
    let url = format!("{base}/items/{}", item["key"].as_str().unwrap());
    let (_, detail) = app::call(app, "GET", &url, None).await;
    assert_eq!(detail["actions"], serde_json::json!([action]));
    serde_json::json!({"command_id":id,"action":action,"item_key":item["key"],
        "expected_profile":detail["profile_id"],"expected_revision":detail["item"]["revision"]})
}

pub async fn both(dir: &std::path::Path, mode: &str) -> app::App {
    let home = dir.join("codex");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("scenario"), mode).unwrap();
    std::fs::write(dir.join("scenario"), "regular").unwrap();
    // The fixture's stall outlasts 15 seconds, so a stalled Codex read times out
    // without the test waiting the production bound.
    let profiles = NativeProfiles::new(fake_acp_path(), Some((fake_acp_path(), home)))
        .with_claude_home(dir.to_owned())
        .with_codex_read_seconds(15);
    app::test_app_with_native(dir, profiles).await
}

pub async fn fixture(mode: &str) -> app::App {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("scenario"), mode).unwrap();
    let profiles = NativeProfiles::new(fake_acp_path(), None).with_claude_home(dir.to_owned());
    app::test_app_with_native(dir, profiles).await.owning(tmp)
}
