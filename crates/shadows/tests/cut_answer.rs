//! A daemon that is killed while its agents answer: what they had said is there after the next
//! start, once, and an answer that never ended says so.

use std::time::Duration;

use serde_json::{Value, json};
use shadows_core::testing::Storage;

use crate::app::default_settings;
use crate::serve::{Served, serve};

struct Client(reqwest::Client);

impl Client {
    async fn post(&self, daemon: &Served, path: &str, body: Value) -> Value {
        let request = self.0.post(format!("{}{path}", daemon.base)).json(&body);
        let answer = request.send().await.unwrap().error_for_status().unwrap();
        answer.json().await.unwrap()
    }

    async fn get(&self, daemon: &Served, path: &str) -> Vec<Value> {
        let request = self.0.get(format!("{}{path}", daemon.base));
        let answer = request.send().await.unwrap().error_for_status().unwrap();
        answer.json().await.unwrap()
    }

    /// Every message its agent has in `thread`: the words, and whether it says that it was cut.
    async fn said(&self, daemon: &Served, thread: &str) -> Vec<(String, bool)> {
        let entries = self
            .get(daemon, &format!("/api/threads/{thread}/entries"))
            .await;
        let said = entries
            .iter()
            .filter(|entry| entry["kind"] == "AgentMessage");
        said.map(|entry| {
            let words = entry["body"].as_str().unwrap().to_string();
            (words, entry["card"]["cut_at"].is_string())
        })
        .collect()
    }
}

/// How many answers that no entry holds yet the database keeps.
async fn kept(storage: &Storage) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM unfinished_words")
        .fetch_one(storage.reader())
        .await
        .unwrap_or_default()
}

async fn until(what: &str, mut done: impl AsyncFnMut() -> bool) {
    for _ in 0..300 {
        if done().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never: {what}");
}

#[tokio::test]
async fn an_answer_cut_by_a_kill_stands_once_and_says_that_it_was_cut() {
    let tmp = tempfile::tempdir().unwrap();
    let (db, folder) = (tmp.path().join("s.sqlite3"), tmp.path().join("project"));
    std::fs::create_dir(&folder).unwrap();
    let adapter = shadows_core::testing::fake_acp_path();
    let start = || serve(&db, adapter.to_str().unwrap());
    let client = Client(reqwest::Client::new());

    let daemon = start();
    let project = json!({ "command_id": "p", "slug": "demo", "name": "Demo", "directory": folder });
    let project = client.post(&daemon, "/api/projects", project).await;
    let threads = format!("/api/projects/{}/threads", project["id"].as_str().unwrap());
    let begin = async |name: &str, prompt: &str| {
        let thread = json!({ "command_id": format!("t-{name}"), "title": name });
        let thread = client.post(&daemon, &threads, thread).await;
        let thread = thread["id"].as_str().unwrap().to_string();
        let mut turn = default_settings();
        turn["command_id"] = json!(name);
        turn["prompt"] = json!(prompt);
        let path = format!("/api/threads/{thread}/turns");
        client.post(&daemon, &path, turn).await;
        thread
    };
    let cut = begin("cut", "half-answer").await;
    let whole = begin("whole", "wait-for-release").await;
    let storage = Storage::open(&db).await.unwrap();
    // No word follows the last ones, so nothing but the time makes them kept.
    until("both answers were kept", async || kept(&storage).await == 2).await;
    std::fs::write(folder.join("release"), "").unwrap();
    let spoken = vec![("waiting".to_string(), false)];
    until("the whole answer landed", async || {
        client.said(&daemon, &whole).await == spoken
    })
    .await;
    assert_eq!(
        kept(&storage).await,
        1,
        "an answer that landed is kept there alone"
    );
    drop(daemon);

    let answer = vec![
        ("Read first.".to_string(), false),
        ("Half of an answer".to_string(), true),
    ];
    for _start in 0..2 {
        let daemon = start();
        assert_eq!(client.said(&daemon, &cut).await, answer);
        assert_eq!(client.said(&daemon, &whole).await, spoken);
    }
    storage.close().await.unwrap();
}
