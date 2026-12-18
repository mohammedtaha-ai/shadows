//! Seeds a disposable data directory with the performance measurement's
//! synthetic conversations, then exits. `web/performance/measure.mjs` runs it
//! before it starts `shadows serve` on the same database.
//!
//! `cargo run -p shadows --example seed_performance -- <db path> <project dir>`
//!
//! The project and its threads are created through `AppCore`'s services. Their
//! entries go through the Threads service's own append, over a second handle
//! on the same database: no route appends arbitrary entries, and this example
//! writes no SQL of its own. It prints one JSON object naming what it made.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::json;
use shadows_core::testing::{NewThreadEntry, Storage};
use shadows_core::{Actor, ThreadEntryKind, ThreadId, Threads};

/// The conversation sizes the baseline measures.
const SIZES: [usize; 5] = [19, 200, 580, 1_000, 10_000];
/// The folded run of tool calls, in every conversation large enough to hold it.
const TOOL_RUN: usize = 350;
/// A one-pixel PNG.
const PIXEL: &str = concat!(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAA",
    "DUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="
);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(db), Some(dir)) = (args.next(), args.next()) else {
        anyhow::bail!("usage: seed_performance <db path> <project dir>");
    };
    let db = PathBuf::from(db);
    anyhow::ensure!(
        !db.exists(),
        "{} exists: the seed needs a fresh database",
        db.display()
    );
    let app = shadows_core::testing::app(db.clone()).await?;
    let project = app
        .projects()
        .create("perf-project".into(), "perf", "Synthetic performance", &dir)
        .await?;
    let storage = Arc::new(Storage::open(&db).await?);
    let mut threads = Vec::new();
    for size in SIZES {
        let thread = app
            .threads()
            .create(
                format!("perf-thread-{size}"),
                &project.id,
                &format!("synthetic {size}"),
                None,
                None,
            )
            .await?;
        for index in 0..size {
            append(&storage, &thread.id, size, index).await?;
        }
        threads.push(json!({"size": size, "id": thread.id}));
    }
    let live = app
        .threads()
        .create(
            "perf-thread-live".into(),
            &project.id,
            "synthetic live",
            None,
            None,
        )
        .await?;
    storage.close().await?;
    println!(
        "{}",
        json!({"project": project.id, "threads": threads, "live": live.id})
    );
    Ok(())
}

/// Entry `index` of a conversation of `size`: a markdown message, a long
/// code block and an image first, the tool run next when it fits, a pending
/// permission last, and alternating messages between.
async fn append(
    storage: &Arc<Storage>,
    thread: &ThreadId,
    size: usize,
    index: usize,
) -> anyhow::Result<()> {
    let user = Actor::user("local");
    let agent = Actor {
        kind: "Agent".into(),
        id: "synthetic".into(),
    };
    let run = if size >= TOOL_RUN + 10 {
        3..3 + TOOL_RUN
    } else {
        0..0
    };
    let (kind, author, body, card) = if index == size - 1 {
        (
            ThreadEntryKind::PermissionAsked,
            agent,
            "Run synthetic command".to_string(),
            Some(
                json!({"request_id": format!("synthetic-{index}"), "options": [
                    {"option_id": "allow", "name": "Allow", "kind": "allow_once"},
                    {"option_id": "reject", "name": "Reject", "kind": "reject_once"}
                ]}),
            ),
        )
    } else if index == 0 {
        (ThreadEntryKind::UserMessage, user, markdown(index), None)
    } else if index == 1 {
        (
            ThreadEntryKind::AgentMessage,
            agent,
            code_block(index),
            None,
        )
    } else if index == 2 {
        let body =
            format!("synthetic image {index}\n\n![synthetic](data:image/png;base64,{PIXEL})");
        (ThreadEntryKind::AgentMessage, agent, body, None)
    } else if run.contains(&index) {
        let n = index - run.start;
        let card = json!({
            "id": format!("synthetic-call-{index}"), "tool": "Read", "kind": "read",
            "status": "completed", "target": format!("synthetic-{n}.txt"), "lines": null,
            "added": null, "removed": null, "diff": null, "error": null,
            "started_at": Storage::now(), "finished_at": Storage::now()
        });
        (
            ThreadEntryKind::ToolCall,
            agent,
            format!("Read synthetic-{n}.txt"),
            Some(card),
        )
    } else if index.is_multiple_of(2) {
        (ThreadEntryKind::UserMessage, user, markdown(index), None)
    } else {
        (ThreadEntryKind::AgentMessage, agent, markdown(index), None)
    };
    Threads::append_thread_entry_for_test(
        storage,
        thread,
        NewThreadEntry {
            kind,
            author,
            body: &body,
            refs: &[],
            card: card.as_ref(),
            operation_id: None,
        },
    )
    .await?;
    Ok(())
}

fn markdown(index: usize) -> String {
    format!(
        "## synthetic heading {index}\n\nsynthetic paragraph {index} with **bold** and `code`.\n\n\
         - synthetic item one\n- synthetic item two\n\n> synthetic quote {index}"
    )
}

fn code_block(index: usize) -> String {
    let lines: String = (0..200)
        .map(|n| format!("fn synthetic_{index}_{n}(value: u64) -> u64 {{ value * {n} + 1 }}\n"))
        .collect();
    format!("synthetic code {index}\n\n```rust\n{lines}```")
}
