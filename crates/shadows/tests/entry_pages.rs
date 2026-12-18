//! Page and targeted reads share the complete conversation projection.
use serde_json::Value;
use shadows_core::testing::{NewThreadEntry, acp};
use shadows_core::{Actor, ThreadEntryKind, Threads};
#[path = "fixtures/app.rs"]
mod app;

#[tokio::test]
async fn pages_preserve_history_and_scope_ids() {
    let app = app::test_app().await;
    let base = format!("/api/threads/{}/entries", app.thread);
    for _ in 0..580 {
        Threads::append_thread_entry_for_test(
            &app.storage,
            &app.thread,
            NewThreadEntry {
                kind: ThreadEntryKind::UserMessage,
                author: Actor::user("local"),
                body: "entry",
                refs: &[],
                card: None,
                operation_id: None,
            },
        )
        .await
        .unwrap();
    }
    let all: Vec<Value> = app::get_json(&app, &base).await;
    assert_eq!(all.len(), 580);
    let page: Value = app::get_json(&app, &format!("{base}/page")).await;
    assert_eq!(page["items"].as_array().unwrap(), &all[380..]);
    assert_eq!(page["head_ordinal"], 580);
    let id = all[0]["id"].as_str().unwrap();
    let one: Value = app::get_json(&app, &format!("{base}/{id}")).await;
    assert_eq!(one, all[0]);
    for query in [
        "limit=0",
        "limit=201",
        "after=-1",
        "after=1&before=2",
        "around=9007199254740992",
        "limit=oops",
    ] {
        assert_eq!(
            app::call(&app, "GET", &format!("{base}/page?{query}"), None)
                .await
                .0,
            400,
            "{query}"
        );
    }
    let (_, other) = app::other_project(&app).await;
    for path in [
        format!("/api/threads/{other}/entries/{id}"),
        format!("{base}/page?around=999"),
        "/api/threads/missing/entries/page".into(),
    ] {
        assert_eq!(app::call(&app, "GET", &path, None).await.0, 404);
    }
    let remove = format!("/api/threads/{}?command_id=remove", app.thread);
    assert_eq!(app::call(&app, "DELETE", &remove, None).await.0, 200);
    let first: Value = app::get_json(&app, &format!("{base}/page?around=1&limit=1")).await;
    assert_eq!(first["items"][0], one);
    app::shut_down_app(app).await;
}
