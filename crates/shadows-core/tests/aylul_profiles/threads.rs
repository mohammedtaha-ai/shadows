//! AYLUL threads behavior.
use super::*;

#[tokio::test]
async fn aylul_harness_only_in_the_aylul_project() {
    let w = seeded().await;
    let core = core(&w).await;
    w.app
        .agents()
        .create_agent("agent".into(), agent("Work"))
        .await
        .unwrap();
    let normal = core
        .project_lifecycle()
        .create(
            "normal".into(),
            "normal",
            "Normal",
            w._tmp.path().to_str().unwrap(),
        )
        .await
        .unwrap();
    let assistant = core
        .projects()
        .ensure_assistant("aylul", "AYLUL", &w._tmp.path().join("home"))
        .await
        .unwrap();
    assert!(
        core.threads()
            .create(
                "invalid1".into(),
                &normal.id,
                "Chat",
                Some("aylul"),
                Some("work")
            )
            .await
            .is_err()
    );
    assert!(
        core.threads()
            .create("invalid2".into(), &assistant.id, "Chat", None, None)
            .await
            .is_err()
    );

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

pub(super) async fn core(w: &World) -> Arc<shadows_core::AppCore> {
    w.app.clone()
}

#[tokio::test]
async fn aylul_thread_requires_a_live_agent() {
    let w = seeded().await;
    let core = core(&w).await;
    let p = core
        .projects()
        .ensure_assistant("aylul", "AYLUL", &w._tmp.path().join("home"))
        .await
        .unwrap();
    assert!(
        core.threads()
            .create("t".into(), &p.id, "Chat", Some("aylul"), None)
            .await
            .is_err()
    );
    w.app
        .agents()
        .create_agent("a".into(), agent("Work"))
        .await
        .unwrap();
    let t = core
        .threads()
        .create("t".into(), &p.id, "Chat", Some("aylul"), Some("work"))
        .await
        .unwrap();
    assert_eq!(t.profile.as_deref(), Some("work"));
    assert_eq!(
        shadows_core::Threads::turn_context_for_test(&w.storage, &t.id)
            .await
            .unwrap()
            .profile
            .as_deref(),
        Some("work")
    );
    core.harness()
        .delete_agent("d".into(), "work")
        .await
        .unwrap();
    assert!(
        core.threads()
            .create("t2".into(), &p.id, "Chat", Some("aylul"), Some("work"))
            .await
            .is_err()
    );

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn planner_thread_refuses_an_agent() {
    let w = seeded().await;
    let core = core(&w).await;
    let p = core
        .project_lifecycle()
        .create(
            "p2".into(),
            "project",
            "Project",
            w._tmp.path().to_str().unwrap(),
        )
        .await
        .unwrap();
    assert!(
        core.threads()
            .create("t".into(), &p.id, "Chat", None, Some("work"))
            .await
            .is_err()
    );

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn threads_list_by_profile_only() {
    let w = seeded().await;
    let core = core(&w).await;
    let p = core
        .projects()
        .ensure_assistant("aylul", "AYLUL", &w._tmp.path().join("home"))
        .await
        .unwrap();
    for name in ["Work", "Personal"] {
        w.app
            .agents()
            .create_agent(name.into(), agent(name))
            .await
            .unwrap();
    }
    let first = core
        .threads()
        .create("t1".into(), &p.id, "First", Some("aylul"), Some("work"))
        .await
        .unwrap();
    core.threads()
        .create(
            "t2".into(),
            &p.id,
            "Personal",
            Some("aylul"),
            Some("personal"),
        )
        .await
        .unwrap();
    let last = core
        .threads()
        .create("t3".into(), &p.id, "Last", Some("aylul"), Some("work"))
        .await
        .unwrap();
    let threads = core.threads().list_for_profile("work").await.unwrap();
    assert_eq!(
        threads.iter().map(|t| &t.id).collect::<Vec<_>>(),
        vec![&last.id, &first.id]
    );

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn fork_keeps_profile() {
    let w = seeded().await;
    let core = core(&w).await;
    let p = core
        .projects()
        .ensure_assistant("aylul", "AYLUL", &w._tmp.path().join("home"))
        .await
        .unwrap();
    w.app
        .agents()
        .create_agent("a".into(), agent("Work"))
        .await
        .unwrap();
    let t = core
        .threads()
        .create("t".into(), &p.id, "Chat", Some("aylul"), Some("work"))
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO operation(id,kind,status_kind,thread_id,runtime_instance_id,
        created_at,started_at,finished_at,outcome_json) VALUES('op','PlannerTurn','Completed',?,
        (SELECT id FROM runtime_instance ORDER BY started_at DESC LIMIT 1),'now','now','now','{}')",
    )
    .bind(t.id.as_str())
    .execute(w.storage.reader())
    .await
    .unwrap();
    let entry = shadows_core::Threads::append_thread_entry_for_test(
        &w.storage,
        &t.id,
        testing::NewThreadEntry {
            kind: shadows_core::ThreadEntryKind::AgentMessage,
            author: shadows_core::Actor::system(),
            body: "Completed",
            refs: &[],
            card: None,
            operation_id: Some(shadows_core::OperationId::from_literal("op").as_str()),
        },
    )
    .await
    .unwrap();
    shadows_core::Threads::record_harness_session_for_test(&w.storage, &t.id, "synthetic-session")
        .await
        .unwrap();
    let fork = core
        .harness()
        .fork_thread("fork".into(), &t.id, &entry.id)
        .await
        .unwrap();
    assert_eq!(fork.profile.as_deref(), Some("work"));
    assert_eq!(
        shadows_core::Threads::turn_context_for_test(&w.storage, &fork.id)
            .await
            .unwrap()
            .profile
            .as_deref(),
        Some("work")
    );

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
