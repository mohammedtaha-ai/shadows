use std::{path::PathBuf, sync::Arc, time::Duration};

use shadows_agent::{
    AccountKey,
    claude::ClaudeAdapter,
    events::{AccountLimits, HarnessEvent, LimitWindow},
};
use shadows_core::{
    OpenError, StorageError, ThreadId,
    testing::{CommandContext, Harness, OpenSession, ProjectDirectory, SessionsConfig, Storage},
};

struct Fixture {
    project_dir: PathBuf,
    storage: Arc<Storage>,
    sessions: Arc<Harness>,
    thread: ThreadId,
    _tmp: tempfile::TempDir,
}

async fn fixture(config: SessionsConfig) -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let project_dir = tmp.path().join("project");
    std::fs::create_dir(&project_dir).unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let params = serde_json::json!({ "slug": "demo" });
    let ctx = CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: "c1".into(),
        command_kind: "project.create".into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint("project.create", &params),
    };
    let project = shadows_core::testing::create_project(
        &storage,
        &ctx,
        "demo",
        "Demo",
        &ProjectDirectory::resolve(&project_dir).unwrap(),
        &shadows_agent::policy::default_modes(),
    )
    .await
    .unwrap();
    let tctx = CommandContext {
        command_id: "c2".into(),
        command_kind: "thread.create".into(),
        request_fingerprint: CommandContext::fingerprint("thread.create", &params),
        ..ctx
    };
    let thread = shadows_core::Threads::create_planning_thread_for_test(
        &storage,
        &tctx,
        &project.id,
        "T",
        "claude-code",
        None,
    )
    .await
    .unwrap()
    .id;
    let adapter = Arc::new(ClaudeAdapter::new(
        shadows_core::testing::fake_acp_path(),
        PathBuf::from("unused"),
        PathBuf::from("unused"),
        "fake".into(),
        "fake".into(),
    ));
    let sessions = shadows_core::AppCore::harness_for_tests(adapter, storage.clone(), config);
    Fixture {
        _tmp: tmp,
        project_dir,
        storage,
        sessions,
        thread,
    }
}

async fn prompt_text(fx: &Fixture, s: &OpenSession, text: &str) -> String {
    let mut events = fx.sessions.take_events(&fx.thread).await.unwrap();
    s.connection()
        .prompt(&s.session_id, text, &[])
        .await
        .unwrap();
    let mut result = String::new();
    while let Ok(event) = events.try_recv() {
        if let HarnessEvent::Chunk { text, .. } = event {
            result.push_str(&text);
        }
    }
    fx.sessions.give_back_events(&fx.thread, s, events).await;
    result
}

#[tokio::test]
async fn opening_twice_reuses_one_adapter_and_starts_in_auto() {
    let fx = fixture(SessionsConfig::default()).await;
    let a = fx.sessions.open(&fx.thread).await.unwrap();
    let b = fx.sessions.open(&fx.thread).await.unwrap();
    assert_eq!(a.session_id, b.session_id);
    assert_eq!(fx.sessions.live_count().await, 1);
    let report: serde_json::Value =
        serde_json::from_str(&prompt_text(&fx, &a, "report").await).unwrap();
    assert_eq!(report["mode"], "auto");
    assert_eq!(report["how"], "new");
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn a_thread_with_a_recorded_session_resumes_it() {
    let fx = fixture(SessionsConfig::default()).await;
    shadows_core::Threads::record_harness_session_for_test(&fx.storage, &fx.thread, "fake-77")
        .await
        .unwrap();
    let s = fx.sessions.open(&fx.thread).await.unwrap();
    assert_eq!((s.session_id.as_str(), s.how), ("fake-77", "resume"));
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn a_removed_thread_cannot_reuse_its_still_open_adapter() {
    let fx = fixture(SessionsConfig::default()).await;
    fx.sessions.open(&fx.thread).await.unwrap();
    let ctx = CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: "remove".into(),
        command_kind: "thread.remove".into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint(
            "thread.remove",
            &serde_json::json!({ "thread_id": fx.thread }),
        ),
    };
    shadows_core::Turns::remove_thread_for_test(&fx.storage, &ctx, &fx.thread)
        .await
        .unwrap();
    // Between the removal commit and Stop/close, the cached adapter still exists.
    let refused = fx.sessions.open(&fx.thread).await;
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
    assert!(matches!(
        refused,
        Err(OpenError::Storage(shadows_core::StorageError::NotFound(
            "planning_thread"
        )))
    ));
}

#[tokio::test]
async fn an_idle_connection_is_closed_and_the_next_opening_resumes() {
    let fx = fixture(SessionsConfig {
        idle_after: Duration::from_millis(300),
        ..Default::default()
    })
    .await;
    shadows_core::Threads::record_harness_session_for_test(&fx.storage, &fx.thread, "fake-5")
        .await
        .unwrap();
    fx.sessions.open(&fx.thread).await.unwrap();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(fx.sessions.live_count().await, 0);
    let again = fx.sessions.open(&fx.thread).await.unwrap();
    assert_eq!((again.session_id.as_str(), again.how), ("fake-5", "resume"));
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn idle_close_before_first_turn_discards_the_unrecorded_session() {
    let fx = fixture(SessionsConfig {
        idle_after: Duration::from_millis(300),
        ..Default::default()
    })
    .await;
    let first = fx.sessions.open(&fx.thread).await.unwrap();
    assert_eq!(first.how, "new");
    assert!(
        shadows_core::Threads::turn_context_for_test(&fx.storage, &fx.thread)
            .await
            .unwrap()
            .harness_session_id
            .is_none()
    );
    tokio::time::timeout(Duration::from_secs(3), async {
        while fx.sessions.live_count().await != 0 {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("idle reaper should close the adapter");
    let again = fx.sessions.open(&fx.thread).await.unwrap();
    assert_eq!(again.how, "new");
    assert_eq!(prompt_text(&fx, &again, "hi").await, "hello from fake_acp");
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn a_dead_connection_is_replaced_on_the_next_opening() {
    let fx = fixture(SessionsConfig::default()).await;
    let s = fx.sessions.open(&fx.thread).await.unwrap();
    let _ = s.connection().prompt(&s.session_id, "exit", &[]).await;
    let again = fx.sessions.open(&fx.thread).await.unwrap();
    assert_eq!(prompt_text(&fx, &again, "hi").await, "hello from fake_acp");
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn a_project_without_its_directory_does_not_start_an_adapter() {
    let fx = fixture(SessionsConfig::default()).await;
    std::fs::remove_dir_all(&fx.project_dir).unwrap();
    assert!(matches!(
        fx.sessions.open(&fx.thread).await,
        Err(OpenError::Workspace(reason)) if reason.contains("missing")
    ));
    assert_eq!(fx.sessions.live_count().await, 0);
    fx.storage.close().await.unwrap();
}

async fn give_folder(fx: &Fixture, folder: &std::path::Path) -> Result<(), StorageError> {
    let (thread, folder) = (fx.thread.clone(), folder.to_path_buf());
    fx.storage
        .write_txn(move |conn| {
            Box::pin(
                async move { shadows_core::Threads::set_folder_in(conn, &thread, &folder).await },
            )
        })
        .await
}

fn names(folder: &std::path::Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn a_thread_with_its_own_folder_works_there_and_goes_back_to_it() {
    let fx = fixture(SessionsConfig::default()).await;
    let own = fx._tmp.path().join("own");
    std::fs::create_dir(&own).unwrap();
    give_folder(&fx, &own).await.unwrap();
    let first = fx.sessions.open(&fx.thread).await.unwrap();
    prompt_text(&fx, &first, "edits a.txt").await;
    shadows_core::Threads::record_harness_session_for_test(
        &fx.storage,
        &fx.thread,
        &first.session_id,
    )
    .await
    .unwrap();
    fx.sessions.close_session(&fx.thread).await.unwrap();
    let again = fx.sessions.open(&fx.thread).await.unwrap();
    assert_eq!(again.how, "resume");
    prompt_text(&fx, &again, "edits b.txt").await;
    assert_eq!(names(&own), ["a.txt", "b.txt"]);
    assert!(names(&fx.project_dir).is_empty());
    // A session is found again only from the folder it began in.
    assert!(give_folder(&fx, &fx.project_dir).await.is_err());
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn a_thread_whose_own_folder_is_gone_never_runs_in_the_projects() {
    let fx = fixture(SessionsConfig::default()).await;
    let own = fx._tmp.path().join("own");
    give_folder(&fx, &own).await.unwrap();
    let refused = fx.sessions.open(&fx.thread).await;
    let Err(OpenError::Workspace(reason)) = refused else {
        panic!("a session opened with its folder gone");
    };
    assert!(reason.contains(&*own.to_string_lossy()), "{reason}");
    assert_eq!(fx.sessions.live_count().await, 0);
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn reaper_keeps_a_connection_while_its_turn_holds_events() {
    let fx = fixture(SessionsConfig {
        idle_after: Duration::from_millis(200),
        ..Default::default()
    })
    .await;
    let opened = fx.sessions.open(&fx.thread).await.unwrap();
    let events = fx.sessions.take_events(&fx.thread).await.unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(fx.sessions.live_count().await, 1);
    fx.sessions
        .give_back_events(&fx.thread, &opened, events)
        .await;
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn a_harness_slower_than_setup_wait_fails_and_leaves_no_adapter() {
    let fx = fixture(SessionsConfig {
        setup_wait: Duration::from_millis(300),
        ..Default::default()
    })
    .await;
    shadows_core::Threads::record_harness_session_for_test(&fx.storage, &fx.thread, "slow-1")
        .await
        .unwrap();
    assert!(matches!(
        fx.sessions.open(&fx.thread).await,
        Err(OpenError::Start(reason)) if reason.contains("timed out")
    ));
    assert_eq!(fx.sessions.live_count().await, 0);
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn the_default_setup_wait_outlasts_a_slow_harness() {
    // Claude Code took 2.6–5.7 s to open a session on Windows; 5 s failed it.
    assert!(SessionsConfig::default().setup_wait >= Duration::from_secs(15));
    let fx = fixture(SessionsConfig::default()).await;
    shadows_core::Threads::record_harness_session_for_test(&fx.storage, &fx.thread, "slow-2")
        .await
        .unwrap();
    let s = fx.sessions.open(&fx.thread).await.unwrap();
    assert_eq!((s.session_id.as_str(), s.how), ("slow-2", "resume"));
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
}

async fn second_thread(fx: &Fixture) -> ThreadId {
    let project = shadows_core::Threads::turn_context_for_test(&fx.storage, &fx.thread)
        .await
        .unwrap()
        .project_id;
    let params = serde_json::json!({ "slug": "demo" });
    let ctx = CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: "c3".into(),
        command_kind: "thread.create".into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint("thread.create", &params),
    };
    shadows_core::Threads::create_planning_thread_for_test(
        &fx.storage,
        &ctx,
        &project,
        "U",
        "claude-code",
        None,
    )
    .await
    .unwrap()
    .id
}

/// An adapter slow to open holds only its own thread. Stop on
/// another thread does not wait for it.
#[tokio::test]
async fn one_thread_opening_does_not_hold_another() {
    let fx = fixture(SessionsConfig::default()).await;
    let other = second_thread(&fx).await;
    fx.sessions.open(&other).await.unwrap();
    // fake-acp sleeps 1.5 s resuming a session whose id starts with `slow-`.
    shadows_core::Threads::record_harness_session_for_test(&fx.storage, &fx.thread, "slow-3")
        .await
        .unwrap();
    let sessions = fx.sessions.clone();
    let slow = fx.thread.clone();
    let opening = tokio::spawn(async move { sessions.open(&slow).await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    let started = std::time::Instant::now();
    fx.sessions.terminate(&other).await.unwrap();
    // Ordered, not timed: a terminate that waited for the opening can only
    // return after it has finished, however fast or slow the machine is.
    assert!(
        !opening.is_finished(),
        "terminate waited {:?} for another thread's opening",
        started.elapsed()
    );
    assert!(opening.await.unwrap().is_ok());
    assert_eq!(fx.sessions.live_count().await, 1);
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn terminate_removes_the_connection() {
    let fx = fixture(SessionsConfig::default()).await;
    fx.sessions.open(&fx.thread).await.unwrap();
    fx.sessions.terminate(&fx.thread).await.unwrap();
    assert_eq!(fx.sessions.live_count().await, 0);
    fx.storage.close().await.unwrap();
}

fn account(name: &str) -> AccountKey {
    let status = serde_json::json!({"authMethod": "claude.ai", "apiProvider": "firstParty",
        "email": format!("{name}@example.com"), "orgId": "org-1"});
    AccountKey::from_claude_status(&status.to_string()).unwrap()
}

/// The figures are recorded and read through the harness as a turn does; the list and the
/// conversation answer the account last seen.
#[tokio::test]
async fn a_second_account_keeps_its_own_limits() {
    let fx = fixture(SessionsConfig::default()).await;
    let (a, b) = (account("a"), account("b"));
    let limits = |used: f64| AccountLimits {
        five_hour: Some(LimitWindow {
            utilization: used,
            resets_at: 1_790_212_200,
        }),
        seven_day: None,
        observed_at: "2026-12-23T10:00:00Z".into(),
    };
    for (key, used) in [(&a, 0.9), (&b, 0.1)] {
        fx.sessions
            .record_limits("claude-code", Some(key), &limits(used))
            .await
            .unwrap();
    }
    for (key, used) in [(&a, 0.9), (&b, 0.1), (&a, 0.9)] {
        fx.sessions
            .sign_in_for_test("claude-code", Some(key.clone()));
        let now = fx.sessions.current_account("claude-code").await;
        assert_eq!(now.as_ref(), Some(key));
        fx.sessions
            .open_for_images(&fx.thread, false)
            .await
            .unwrap();
        let own = fx.sessions.latest_limits("claude-code", Some(key)).await;
        assert_eq!(own.unwrap(), Some(limits(used)));
        assert_eq!(fx.sessions.limits_of(&fx.thread).await, Some(limits(used)));
    }
    fx.sessions.sign_in_for_test("claude-code", None);
    assert_eq!(fx.sessions.current_account("claude-code").await, None);
    fx.sessions
        .open_for_images(&fx.thread, false)
        .await
        .unwrap();
    assert_eq!(fx.sessions.limits_of(&fx.thread).await, None);
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn a_changed_account_reopens_the_session() {
    let fx = fixture(SessionsConfig::default()).await;
    shadows_core::Threads::record_harness_session_for_test(&fx.storage, &fx.thread, "fake-77")
        .await
        .unwrap();
    let (a, b) = (account("a"), account("b"));
    let turn = async |signed_in: Option<&AccountKey>| {
        fx.sessions
            .sign_in_for_test("claude-code", signed_in.cloned());
        let opened = fx
            .sessions
            .open_for_images(&fx.thread, false)
            .await
            .unwrap();
        assert_eq!(opened.session_id, "fake-77", "the conversation goes on");
        (fx.sessions.pid(&fx.thread).await.unwrap(), opened.account)
    };
    let (first, on) = turn(Some(&a)).await;
    assert_eq!(on.as_ref(), Some(&a));
    assert_eq!(turn(Some(&a)).await.0, first, "the same account");
    assert_eq!(turn(None).await, (first, Some(a.clone())), "an unknown one");
    let (second, on) = turn(Some(&b)).await;
    assert_ne!(second, first);
    assert_eq!(on, Some(b));
    fx.sessions.close_all().await.unwrap();
    fx.storage.close().await.unwrap();
}
