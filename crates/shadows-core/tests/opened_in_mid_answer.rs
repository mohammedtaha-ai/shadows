//! Conversations that are opened while their agent writes: a second tab, or a page that reloads.

use std::{sync::Arc, time::Duration};

use shadows_core::testing::{LiveHandles, Storage, acp};
use shadows_core::{AppCore, CoreParts, Delivery, SendTurn, Subscription};

/// What a reader that joined at some moment read of the answer.
#[derive(Default)]
struct Read {
    /// The first words it was given.
    joined: String,
    /// Each message whose entry it was told of, by ordinal, with the words it had read by then.
    messages: Vec<(i64, String)>,
}

/// Reads as a page does: words belong to the entry that is announced after them.
async fn read(mut stream: Subscription) -> Read {
    let (mut read, mut words, mut live) = (Read::default(), String::new(), false);
    loop {
        match stream.next().await.expect("the stream goes on") {
            Delivery::CaughtUp { .. } => live = true,
            Delivery::Delta { text, .. } => {
                assert!(live, "words came before the entries that they follow");
                if read.joined.is_empty() {
                    read.joined = text.clone();
                }
                words.push_str(&text);
            }
            Delivery::Durable(event) if live && event.kind == "ThreadEntryAppended" => {
                let entry: serde_json::Value = serde_json::from_str(&event.payload_json).unwrap();
                if entry["kind"] == "AgentMessage" {
                    let ordinal = entry["ordinal"].as_i64().unwrap();
                    read.messages.push((ordinal, std::mem::take(&mut words)));
                }
            }
            Delivery::TurnEnd { .. } => break,
            Delivery::Lagged => panic!("the reader fell behind"),
            _ => {}
        }
    }
    assert_eq!(words, "", "words without an entry");
    read
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_opens_it_in_mid_answer_reads_each_word_once_from_the_first() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&directory.path().join("s.db")).await.unwrap());
    let core = AppCore::assemble(CoreParts {
        operations: AppCore::operations_for_tests(storage.clone()),
        secrets: shadows_core::testing::secrets(storage.clone(), None),
        runtime: Arc::new(AppCore::runtime_for_tests(storage.clone()).await.unwrap().0),
        sessions: acp::fake_sessions(storage.clone()),
        handles: Arc::new(LiveHandles::default()),
        bus: tokio::sync::broadcast::channel(4096).0,
        ui: tokio::sync::broadcast::channel(32).0,
        mcp_url: acp::MCP_URL.into(),
        storage,
    });
    let folder = directory.path().join("project");
    std::fs::create_dir(&folder).unwrap();
    let folder = folder.to_str().unwrap();
    let projects = core.project_lifecycle();
    let project = projects.create("p".into(), "demo", "Demo", folder).await;
    let project = project.unwrap().id;
    let threads = core.threads();
    let thread = threads.create("t".into(), &project, "T", None, None).await;
    let thread = thread.unwrap().id;
    let message = SendTurn {
        command_id: "c".into(),
        prompt: "long-answer".into(),
        attachments: vec![],
        model: "fake-large".into(),
        mode: "acceptEdits".into(),
        effort: Some("high".into()),
        focus: None,
        plan: None,
        client_tab: None,
    };

    let open = || tokio::spawn(read(core.events().subscribe(thread.clone(), 0)));
    let first = open();
    let turn = core.turns().send(thread.clone(), message).await.unwrap();
    let mut later = Vec::new();
    while !first.is_finished() {
        let running = core.turns().live_activity(&thread).await;
        if running.is_some_and(|activity| activity.op == turn) {
            later.push(open());
        }
        tokio::time::sleep(Duration::from_millis(3)).await;
    }
    assert_eq!(first.await.unwrap().messages.len(), 4);

    let entries = threads.entries(&thread).await.unwrap();
    let mut in_mid_message = 0;
    for reader in later {
        // One that came as the turn ended waits for an ending that it did not hear.
        let Ok(read) = tokio::time::timeout(Duration::from_secs(2), reader).await else {
            continue;
        };
        let read = read.unwrap();
        in_mid_message += usize::from(read.joined.contains("word 2 "));
        for (ordinal, words) in &read.messages {
            let entry = entries.iter().find(|entry| entry.ordinal == *ordinal);
            let body = &entry.expect("the entry it was told of").body;
            // The entry is the whole message: what it was given before is its beginning, and the
            // words that it had not come to yet are not told after it.
            assert!(body.starts_with(words.as_str()), "{words}");
        }
    }
    assert!(in_mid_message > 5, "{in_mid_message} joined in mid-message");
    core.shut_down(Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
