//! Thread ordering, entry allocation and rollback through the owner boundary.
use core_db::{Actor, CommandContext, Storage};
use core_projects::{ProjectDirectory, Projects};
use core_threads::{EntryRef, NewThreadEntry, ThreadEntryKind, Threads};

/// Any directory that exists: these tests are about threads, not about where
/// a turn runs.
fn dir() -> ProjectDirectory {
    ProjectDirectory::resolve(&std::env::temp_dir()).unwrap()
}

fn ctx(command_id: &str, params: &serde_json::Value) -> CommandContext {
    ctx_kind(command_id, "project.create", params)
}

fn ctx_kind(command_id: &str, kind: &str, params: &serde_json::Value) -> CommandContext {
    CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: command_id.into(),
        command_kind: kind.into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint(kind, params),
    }
}

#[tokio::test]
async fn bounded_entry_windows_have_exact_edges() {
    use core_threads::EntryWindow;
    let tmp = tempfile::tempdir().unwrap();
    let storage = std::sync::Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let params = serde_json::json!({ "slug": "demo", "name": "Demo" });
    let project = Projects::new(storage.clone())
        .create_for_test(
            &ctx("cmd-p", &params),
            "demo",
            "Demo",
            &dir(),
            &shadows_agent::policy::default_modes(),
        )
        .await
        .unwrap();
    let thread = Threads::create_planning_thread_for_test(
        &storage,
        &ctx_kind("cmd-t", "thread.create", &params),
        &project.id,
        "T",
        "claude-code",
        None,
    )
    .await
    .unwrap();

    let owner = Threads::new(storage.clone(), Projects::new(storage.clone()));
    let empty = owner
        .entry_page(&thread.id, EntryWindow::default())
        .await
        .unwrap();
    assert!(
        empty.items.is_empty()
            && !empty.has_older
            && !empty.has_newer
            && empty.head_ordinal.is_none()
    );
    for i in 0..580 {
        Threads::append_thread_entry_for_test(
            &storage,
            &thread.id,
            NewThreadEntry {
                kind: if i < 350 {
                    ThreadEntryKind::ToolCall
                } else {
                    ThreadEntryKind::UserMessage
                },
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
    let mut before = None;
    for (n, older) in [(200, true), (200, true), (180, false)] {
        let page = owner
            .entry_page(
                &thread.id,
                EntryWindow {
                    before,
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(page.items.len(), n);
        assert_eq!(page.has_newer, before.is_some());
        assert_eq!(page.has_older, older);
        assert_eq!(page.head_ordinal, Some(580));
        before = Some(page.items[0].ordinal);
    }
    let mut after = 0;
    loop {
        let page = owner
            .entry_page(
                &thread.id,
                EntryWindow {
                    after: Some(after),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        for entry in page.items {
            after += 1;
            assert_eq!(entry.ordinal, after);
        }
        if !page.has_newer {
            break;
        }
    }
    assert_eq!(after, 580);
    for (cursor, n) in [(379, 200), (579, 1), (580, 0)] {
        let page = owner
            .entry_page(
                &thread.id,
                EntryWindow {
                    after: Some(cursor),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(page.items.len(), n);
        assert!(page.has_older);
    }
    for limit in [1, 2, 200] {
        for ordinal in [1, 310, 580] {
            let page = owner
                .entry_page(
                    &thread.id,
                    EntryWindow {
                        around: Some(ordinal),
                        limit: Some(limit),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
            assert_eq!(page.items.len(), usize::from(limit));
            assert!(page.items.iter().any(|item| item.ordinal == ordinal));
            assert!(page.items.windows(2).all(|w| w[0].ordinal < w[1].ordinal));
        }
    }
    for invalid in [
        EntryWindow {
            before: Some(1),
            after: Some(1),
            ..Default::default()
        },
        EntryWindow {
            after: Some(-1),
            ..Default::default()
        },
        EntryWindow {
            around: Some(581),
            ..Default::default()
        },
        EntryWindow {
            limit: Some(0),
            ..Default::default()
        },
        EntryWindow {
            limit: Some(201),
            ..Default::default()
        },
    ] {
        assert!(owner.entry_page(&thread.id, invalid).await.is_err());
    }

    // A page carries exactly what the whole array carries for the same rows.
    let all = owner.entries(&thread.id).await.unwrap();
    let latest = owner
        .entry_page(&thread.id, EntryWindow::default())
        .await
        .unwrap();
    let ids = |rows: &[core_threads::ThreadEntry]| {
        rows.iter()
            .map(|e| e.id.as_str().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&latest.items), ids(&all[380..]));
    let one = owner.projected_entry(&thread.id, &all[0].id).await.unwrap();
    assert_eq!(one.id, all[0].id);
    assert_eq!(one.ordinal, 1);

    let other = Threads::create_planning_thread_for_test(
        &storage,
        &ctx_kind("cmd-t2", "thread.create", &params),
        &project.id,
        "Other",
        "claude-code",
        None,
    )
    .await
    .unwrap();
    // An id of another thread, an unknown thread and a gone target are all missing.
    assert!(owner.projected_entry(&other.id, &all[0].id).await.is_err());
    let missing: core_threads::ThreadId = serde_json::from_value("missing".into()).unwrap();
    assert!(
        owner
            .entry_page(&missing, EntryWindow::default())
            .await
            .is_err()
    );
    let empty_after = owner
        .entry_page(
            &other.id,
            EntryWindow {
                after: Some(0),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(empty_after.items.is_empty() && !empty_after.has_older && !empty_after.has_newer);
    let gone = EntryWindow {
        around: Some(1),
        ..Default::default()
    };
    assert!(owner.entry_page(&other.id, gone).await.is_err());

    // Both keyset directions over the projection view walk the
    // (thread_id, ordinal) index with no sort.
    for sql in [
        "EXPLAIN QUERY PLAN SELECT id, card_json FROM thread_entry_projected
           WHERE thread_id = ? AND ordinal < ? ORDER BY ordinal DESC LIMIT ?",
        "EXPLAIN QUERY PLAN SELECT id, card_json FROM thread_entry_projected
           WHERE thread_id = ? AND ordinal > ? ORDER BY ordinal LIMIT ?",
    ] {
        let plan: Vec<(i64, i64, i64, String)> = sqlx::query_as(sql)
            .bind(thread.id.as_str())
            .bind(300)
            .bind(200)
            .fetch_all(storage.reader())
            .await
            .unwrap();
        let text = plan
            .iter()
            .map(|r| r.3.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        assert!(
            text.contains("INDEX") && !text.contains("TEMP B-TREE"),
            "{text}"
        );
    }

    // A resolved design target's status reaches its card through every read.
    let card = serde_json::json!({ "screen": "home" });
    let suggestion = Threads::append_thread_entry_for_test(
        &storage,
        &thread.id,
        NewThreadEntry {
            kind: ThreadEntryKind::DesignTargetSuggestion,
            author: Actor::user("local"),
            body: "suggested",
            refs: &[],
            card: Some(&card),
            operation_id: None,
        },
    )
    .await
    .unwrap();
    let (resolved_thread, resolved_entry) = (thread.id.clone(), suggestion.id.as_str().to_owned());
    storage
        .write_txn(move |tx| {
            Box::pin(async move {
                Threads::resolve_suggestion_in(
                    tx,
                    &resolved_thread,
                    &resolved_entry,
                    "confirmed",
                    &Storage::now(),
                )
                .await
            })
        })
        .await
        .unwrap();
    let status = |entry: &core_threads::ThreadEntry| {
        assert_eq!(entry.id, suggestion.id);
        let card = entry.card.as_ref().expect("a suggestion keeps its card");
        assert_eq!(card["screen"], "home");
        card["status"].as_str().map(str::to_owned)
    };
    let page = owner
        .entry_page(&thread.id, EntryWindow::default())
        .await
        .unwrap();
    let whole = owner.entries(&thread.id).await.unwrap();
    let one = owner
        .projected_entry(&thread.id, &suggestion.id)
        .await
        .unwrap();
    for entry in [page.items.last().unwrap(), whole.last().unwrap(), &one] {
        assert_eq!(status(entry).as_deref(), Some("confirmed"));
    }
}

/// Ordinals are allocated by UPDATE ... RETURNING in the same
/// transaction, never MAX(ordinal)+1. Under concurrency the result must be a
/// contiguous, gapless, duplicate-free run.
#[tokio::test]
async fn concurrent_entry_appends_allocate_contiguous_unique_ordinals() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = std::sync::Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let params = serde_json::json!({ "slug": "demo", "name": "Demo" });
    let project = Projects::new(storage.clone())
        .create_for_test(
            &ctx("cmd-p", &params),
            "demo",
            "Demo",
            &dir(),
            &shadows_agent::policy::default_modes(),
        )
        .await
        .unwrap();
    let thread = Threads::create_planning_thread_for_test(
        &storage,
        &ctx_kind("cmd-t", "thread.create", &params),
        &project.id,
        "T",
        "claude-code",
        None,
    )
    .await
    .unwrap();

    let mut handles = Vec::new();
    for w in 0..8 {
        let storage = storage.clone();
        let thread_id = thread.id.clone();
        handles.push(tokio::spawn(async move {
            for i in 0..25 {
                Threads::append_thread_entry_for_test(
                    &storage,
                    &thread_id,
                    NewThreadEntry {
                        kind: ThreadEntryKind::UserMessage,
                        author: Actor::user("local"),
                        body: &format!("w{w}-i{i}"),
                        refs: &[],
                        card: None,
                        operation_id: None,
                    },
                )
                .await
                .unwrap();
            }
        }));
    }
    for h in handles {
        h.await.unwrap();
    }

    let ordinals: Vec<i64> =
        sqlx::query_scalar("SELECT ordinal FROM thread_entry WHERE thread_id = ? ORDER BY ordinal")
            .bind(thread.id.as_str())
            .fetch_all(storage.reader())
            .await
            .unwrap();

    assert_eq!(ordinals.len(), 200);
    assert_eq!(
        ordinals,
        (1..=200).collect::<Vec<i64>>(),
        "ordinals must be contiguous and unique"
    );

    let next: i64 =
        sqlx::query_scalar("SELECT next_entry_ordinal FROM planning_thread WHERE id = ?")
            .bind(thread.id.as_str())
            .fetch_one(storage.reader())
            .await
            .unwrap();
    assert_eq!(next, 201);

    storage.close().await.unwrap();
}

/// Entries are read back in ordinal order, never in insertion order.
/// Cross-cutting rule 4.
#[tokio::test]
async fn entries_are_read_in_ordinal_order() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = std::sync::Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let params = serde_json::json!({ "slug": "demo", "name": "Demo" });
    let project = Projects::new(storage.clone())
        .create_for_test(
            &ctx("cmd-p", &params),
            "demo",
            "Demo",
            &dir(),
            &shadows_agent::policy::default_modes(),
        )
        .await
        .unwrap();
    let thread = Threads::create_planning_thread_for_test(
        &storage,
        &ctx_kind("cmd-t", "thread.create", &params),
        &project.id,
        "T",
        "claude-code",
        None,
    )
    .await
    .unwrap();

    for body in ["first", "second", "third"] {
        Threads::append_thread_entry_for_test(
            &storage,
            &thread.id,
            NewThreadEntry {
                kind: ThreadEntryKind::UserMessage,
                author: Actor::user("local"),
                body,
                refs: &[],
                card: None,
                operation_id: None,
            },
        )
        .await
        .unwrap();
    }
    let entries = Threads::list_thread_entries_for_test(&storage, &thread.id)
        .await
        .unwrap();
    assert_eq!(
        entries.iter().map(|e| e.body.as_str()).collect::<Vec<_>>(),
        vec!["first", "second", "third"]
    );
    assert_eq!(
        entries.iter().map(|e| e.ordinal).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );

    storage.close().await.unwrap();
}

/// References are part of ThreadEntry domain truth, not
/// an SQLite-only column that disappears when an entry is loaded again.
#[tokio::test]
async fn entry_refs_round_trip_through_storage() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = std::sync::Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let params = serde_json::json!({ "slug": "demo", "name": "Demo" });
    let project = Projects::new(storage.clone())
        .create_for_test(
            &ctx("cmd-p", &params),
            "demo",
            "Demo",
            &dir(),
            &shadows_agent::policy::default_modes(),
        )
        .await
        .unwrap();
    let thread = Threads::create_planning_thread_for_test(
        &storage,
        &ctx_kind("cmd-t", "thread.create", &params),
        &project.id,
        "T",
        "claude-code",
        None,
    )
    .await
    .unwrap();
    let refs = vec![
        EntryRef::Decision("decision-1".into()),
        EntryRef::Operation("operation-1".into()),
    ];

    let appended = Threads::append_thread_entry_for_test(
        &storage,
        &thread.id,
        NewThreadEntry {
            kind: ThreadEntryKind::UserMessage,
            author: Actor::user("local"),
            body: "hello",
            refs: &refs,
            card: None,
            operation_id: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(appended.refs, refs);

    let listed = Threads::list_thread_entries_for_test(&storage, &thread.id)
        .await
        .unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].refs, refs);

    storage.close().await.unwrap();
}

/// Ordinal allocation and entry insertion are one transaction. If insertion
/// fails after UPDATE ... RETURNING, the next successful entry still receives
/// ordinal 1 rather than leaving a gap.
#[tokio::test]
async fn a_failed_entry_insert_rolls_back_its_allocated_ordinal() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = std::sync::Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let params = serde_json::json!({ "slug": "demo", "name": "Demo" });
    let project = Projects::new(storage.clone())
        .create_for_test(
            &ctx("cmd-p", &params),
            "demo",
            "Demo",
            &dir(),
            &shadows_agent::policy::default_modes(),
        )
        .await
        .unwrap();
    let thread = Threads::create_planning_thread_for_test(
        &storage,
        &ctx_kind("cmd-t", "thread.create", &params),
        &project.id,
        "T",
        "claude-code",
        None,
    )
    .await
    .unwrap();

    sqlx::query(
        "CREATE TRIGGER reject_thread_entry BEFORE INSERT ON thread_entry
         BEGIN SELECT RAISE(ABORT, 'forced entry failure'); END",
    )
    .execute(storage.reader())
    .await
    .unwrap();
    Threads::append_thread_entry_for_test(
        &storage,
        &thread.id,
        NewThreadEntry {
            kind: ThreadEntryKind::UserMessage,
            author: Actor::user("local"),
            body: "lost",
            refs: &[],
            card: None,
            operation_id: None,
        },
    )
    .await
    .expect_err("the trigger must reject the entry insert");
    sqlx::query("DROP TRIGGER reject_thread_entry")
        .execute(storage.reader())
        .await
        .unwrap();

    let entry = Threads::append_thread_entry_for_test(
        &storage,
        &thread.id,
        NewThreadEntry {
            kind: ThreadEntryKind::UserMessage,
            author: Actor::user("local"),
            body: "kept",
            refs: &[],
            card: None,
            operation_id: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        entry.ordinal, 1,
        "failed insertion must not consume an ordinal"
    );

    storage.close().await.unwrap();
}

/// Receiving an assistant reply moves a conversation ahead of older replies.
/// User messages and tool activity leave the response order unchanged.
#[tokio::test]
async fn project_threads_follow_latest_agent_reply() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = std::sync::Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let params = serde_json::json!({ "slug": "demo" });
    let project = Projects::new(storage.clone())
        .create_for_test(
            &ctx("c-project", &params),
            "demo",
            "Demo",
            &dir(),
            &shadows_agent::policy::default_modes(),
        )
        .await
        .unwrap();
    let mut created = Vec::new();
    for (i, stamp) in ["2026-01-01T00:00:00.5Z", "2026-01-01T00:00:00.45Z"]
        .into_iter()
        .enumerate()
    {
        let command = format!("c{i}");
        let params = serde_json::json!({ "title": command });
        let thread = Threads::create_planning_thread_for_test(
            &storage,
            &ctx_kind(&command, "thread.create", &params),
            &project.id,
            &command,
            "claude-code",
            None,
        )
        .await
        .unwrap();
        sqlx::query("UPDATE planning_thread SET created_at = ? WHERE id = ?")
            .bind(stamp)
            .bind(thread.id.as_str())
            .execute(storage.reader())
            .await
            .unwrap();
        created.push(thread.id);
    }
    let unanswered = Threads::list_threads_for_project_for_test(&storage, &project.id)
        .await
        .unwrap();
    assert_eq!(unanswered[0].id, created[1]);
    assert_eq!(unanswered[1].id, created[0]);
    for (index, kind, expected) in [
        (0, ThreadEntryKind::AgentMessage, [0, 1]),
        (1, ThreadEntryKind::AgentMessage, [1, 0]),
        (0, ThreadEntryKind::UserMessage, [1, 0]),
        (0, ThreadEntryKind::ToolCall, [1, 0]),
        (0, ThreadEntryKind::AgentMessage, [0, 1]),
    ] {
        Threads::append_thread_entry_for_test(
            &storage,
            &created[index],
            NewThreadEntry {
                kind,
                author: if kind == ThreadEntryKind::UserMessage {
                    Actor::user("local")
                } else {
                    Actor::system()
                },
                body: "Message",
                refs: &[],
                card: None,
                operation_id: None,
            },
        )
        .await
        .unwrap();
        let listed: Vec<_> = Threads::list_threads_for_project_for_test(&storage, &project.id)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(
            listed,
            [created[expected[0]].clone(), created[expected[1]].clone()]
        );
    }

    storage.close().await.unwrap();
}
