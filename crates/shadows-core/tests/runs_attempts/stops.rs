//! Durable notices for interrupted attempts and the person's Stop.
use super::*;

async fn running(f: &Fixture) -> core_runs::AttemptId {
    let thread = f.executor_thread(3).await;
    let id = f.chain_attempt(&thread, 3, 1, "running", None, false).await;
    std::fs::create_dir_all(f.root.join("backend/app")).unwrap();
    std::fs::write(f.root.join("backend/app/a.php"), "unfinished\n").unwrap();
    id
}

pub(super) async fn notice(f: &Fixture, planner: &ThreadId) -> shadows_core::QueuedMessage {
    // A restart saves the files before it tells, with some ten runs of git.
    for _ in 0..1200 {
        if let Some(message) = f
            .core
            .turns()
            .queued(planner)
            .await
            .unwrap()
            .into_iter()
            .next()
        {
            return message;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the Planner received no notice");
}

#[tokio::test]
async fn a_restart_tells_the_planner_of_each_interrupted_attempt() {
    let f = fixture().await;
    let planner = super::checks::prepare_planner(&f).await;
    let id = running(&f).await;
    f.core.runs().recover().await.unwrap();
    let message = notice(&f, &planner).await;
    let card = &message.notice.as_ref().unwrap().card;
    assert_eq!(card["attempt_id"], id.as_str());
    assert_eq!(card["outcome"], "interrupted");
    assert_eq!(card["left_files"], serde_json::json!(["backend/app/a.php"]));
    assert!(message.prompt.contains("was interrupted"));
    f.finish().await;
}

/// The Planner does not take half an answer for the executor's report.
#[tokio::test]
async fn a_reply_cut_by_a_restart_is_told_as_cut() {
    let f = fixture().await;
    let planner = super::checks::prepare_planner(&f).await;
    let id = running(&f).await;
    let thread = f.core.runs().attempt(&id).await.unwrap().thread_id;
    for sql in [
        "INSERT INTO operation (id, kind, status_kind, thread_id, runtime_instance_id,
                                created_at, started_at, finished_at, interrupt_reason)
         SELECT 'cut-turn', 'PlannerTurn', 'Interrupted', thread_id,
                (SELECT id FROM runtime_instance ORDER BY started_at DESC LIMIT 1),
                'now', 'now', 'now', 'PreviousRuntimeEnded' FROM run_attempts",
        "UPDATE run_attempts SET operation_id = 'cut-turn'",
    ] {
        sqlx::query(sql).execute(f.storage.reader()).await.unwrap();
    }
    shadows_core::Threads::append_thread_entry_for_test(
        &f.storage,
        &thread,
        shadows_core::testing::NewThreadEntry {
            kind: shadows_core::ThreadEntryKind::AgentMessage,
            author: shadows_core::Actor::system(),
            body: "All the tests pass",
            refs: &[],
            card: Some(&shadows_core::ThreadEntry::cut_card("2026-12-25T10:00:00Z")),
            operation_id: Some("cut-turn"),
        },
    )
    .await
    .unwrap();
    f.core.runs().recover().await.unwrap();
    let told = notice(&f, &planner).await.prompt;
    let (_, after) = told.split_once("All the tests pass").expect("its words");
    assert!(after.trim_start().starts_with("[Cut off here"), "{told}");
    f.finish().await;
}

#[tokio::test]
async fn a_second_restart_sends_no_second_interrupted_notice() {
    let f = fixture().await;
    let planner = super::checks::prepare_planner(&f).await;
    running(&f).await;
    f.core.runs().recover().await.unwrap();
    notice(&f, &planner).await;
    f.core.runs().recover().await.unwrap();
    assert_eq!(f.core.turns().queued(&planner).await.unwrap().len(), 1);
    f.finish().await;
}

/// The plan's Planner answers one message, with settings its next turn can start on too.
pub(super) async fn planner_answers(
    f: &Fixture,
    command: &str,
) -> (ThreadId, core_operations::OperationId) {
    let planner = planner_grant(f).await.thread_id.unwrap();
    let message = shadows_core::SendTurn {
        command_id: command.into(),
        prompt: "report".into(),
        attachments: vec![],
        model: "fake-large".into(),
        mode: "acceptEdits".into(),
        effort: Some("high".into()),
        focus: None,
        plan: None,
        client_tab: None,
    };
    let turns = f.core.turns();
    let turn = turns.send(planner.clone(), message).await.unwrap();
    for _ in 0..400 {
        let operations = turns.operations(&planner).await.unwrap();
        if (operations.iter()).any(|op| op.id == turn && op.finished_at.is_some()) {
            return (planner, turn);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the Planner's turn did not end");
}

/// Whoever stops what works does not ask for the next thing to begin.
#[tokio::test]
async fn the_persons_stop_starts_no_turn_and_is_told_with_their_next_message() {
    let f = fixture().await;
    let (planner, _) = planner_answers(&f, "first").await;
    let id = running(&f).await;
    f.core.runs().stop(&id).await.unwrap();
    let news = notice(&f, &planner).await;
    let card = news.notice.as_ref().unwrap().card.clone();
    assert_eq!(card["outcome"], "stopped");
    assert!(card["reason"].is_null() && card["report"].is_null());
    let turns = f.core.turns();
    assert_eq!(turns.operations(&planner).await.unwrap().len(), 1);

    let mut heard = Vec::new();
    for command in ["next", "after"] {
        let (_, turn) = planner_answers(&f, command).await;
        let entries = f.core.threads().entries(&planner).await.unwrap();
        let of_turn = |entry: &&shadows_core::ThreadEntry| {
            entry.operation_id.as_deref() == Some(turn.as_str())
        };
        let answer = (entries.iter().filter(of_turn))
            .find(|entry| entry.kind == shadows_core::ThreadEntryKind::AgentMessage)
            .expect("the Planner answered");
        heard.push(answer.body.contains("stopped by the person"));
        let told = (entries.iter().filter(of_turn))
            .filter(|entry| entry.card.as_ref() == Some(&card))
            .count();
        assert_eq!(told, usize::from(command == "next"));
    }
    assert_eq!(heard, [true, false], "once, in the next turn");
    assert!(turns.queued(&planner).await.unwrap().is_empty());
    assert_eq!(turns.operations(&planner).await.unwrap().len(), 3);
    f.finish().await;
}

#[tokio::test]
async fn the_planners_stop_sends_no_notice() {
    let f = fixture().await;
    let planner = super::checks::prepare_planner(&f).await;
    let grant = planner_grant(&f).await;
    let id = running(&f).await;
    f.core
        .runs()
        .stop_for(&grant, "stop".into(), &id)
        .await
        .unwrap();
    assert!(f.core.turns().queued(&planner).await.unwrap().is_empty());
    f.finish().await;
}

#[tokio::test]
async fn a_persons_stop_notice_survives_a_failed_enqueue() {
    let f = fixture().await;
    let id = running(&f).await;
    f.core.runs().stop(&id).await.unwrap();
    let planner = super::checks::prepare_planner(&f).await;
    f.core.runs().recover().await.unwrap();
    let message = notice(&f, &planner).await;
    assert_eq!(message.notice.unwrap().card["outcome"], "stopped");
    f.finish().await;
}

#[tokio::test]
async fn an_owed_notice_is_sent_on_the_next_start() {
    let f = fixture().await;
    let id = running(&f).await;
    f.core.runs().recover().await.unwrap();
    // No Planner settings exist, so the first recovery cannot enqueue its notice.
    for _ in 0..100 {
        if f.core.runs().attempt(&id).await.unwrap().state == AttemptState::Interrupted {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let planner = super::checks::prepare_planner(&f).await;
    f.core.runs().recover().await.unwrap();
    let message = notice(&f, &planner).await;
    assert_eq!(message.notice.unwrap().card["outcome"], "interrupted");
    f.finish().await;
}

async fn with_files(restart: bool) {
    let f = fixture().await;
    let planner = super::checks::prepare_planner(&f).await;
    let (id, _) = f.begin(5).await;
    f.put("web/a.txt", "unfinished\n");
    f.wrote(&id, &["web/a.txt"]).await;
    if restart {
        f.core.runs().recover().await.unwrap();
    } else {
        f.core.runs().stop(&id).await.unwrap();
    }
    let message = notice(&f, &planner).await;
    let card = &message.notice.unwrap().card;
    assert_eq!(card["saved_files"], serde_json::json!(["web/a.txt"]));
    assert_eq!(card["left_files"], serde_json::json!([]));
    assert!(
        message
            .prompt
            .contains("uncommitted files (1) were set aside")
    );
    assert!(message.prompt.contains("when T5 starts again"));
    f.finish().await;
}

#[tokio::test]
async fn a_stop_notice_names_what_was_set_aside() {
    with_files(false).await;
}

#[tokio::test]
async fn a_restart_notice_names_what_was_set_aside() {
    with_files(true).await;
}

/// In the folder they share, a change that no call of the attempt names may be the person's.
#[tokio::test]
async fn a_stop_leaves_the_persons_edit_in_the_folder_and_names_it() {
    let f = fixture().await;
    let planner = super::checks::prepare_planner(&f).await;
    f.put("web/page.txt", "start\n");
    f.commit(&["web/page.txt"], "seed");
    let (id, _) = f.begin(5).await;
    f.put("web/page.txt", "the person's\n");
    f.put("web/a.txt", "the agent's\n");
    f.wrote(&id, &["web/a.txt"]).await;
    let read = |path: &str| std::fs::read_to_string(f.root.join(path)).ok();
    let theirs = Some("the person's\n".to_string());

    f.core.runs().stop(&id).await.unwrap();
    assert_eq!(
        (read("web/page.txt"), read("web/a.txt")),
        (theirs.clone(), None)
    );
    let message = notice(&f, &planner).await;
    let card = &message.notice.unwrap().card;
    assert_eq!(card["saved_files"], serde_json::json!(["web/a.txt"]));
    assert_eq!(card["left_files"], serde_json::json!(["web/page.txt"]));

    // The next attempt gets the agent's file back, and a Stop sets only that aside again.
    f.hold();
    let next = f.start("next", 5).await.unwrap();
    assert_eq!(read("web/a.txt").as_deref(), Some("the agent's\n"));
    let stopped = f.core.runs().stop(&next.id).await.unwrap();
    assert_eq!((read("web/page.txt"), read("web/a.txt")), (theirs, None));
    let mut files = stopped.saved.unwrap().files;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let states: Vec<_> = files
        .iter()
        .map(|file| (file.path.as_str(), file.state))
        .collect();
    use core_runs::SavedState::{Cleaned, Unproven};
    assert_eq!(states, [("web/a.txt", Cleaned), ("web/page.txt", Unproven)]);
    f.finish().await;
}

#[tokio::test]
async fn a_notice_names_a_file_kept_in_the_folder() {
    let f = fixture().await;
    let planner = super::checks::prepare_planner(&f).await;
    let (id, _) = f.begin(5).await;
    f.put("web/a.txt", "unfinished\n");
    f.put("web/b.txt", "other\n");
    f.wrote(&id, &["web/a.txt", "web/b.txt"]).await;
    let (copied, go) = f.core.runs().gate_cleaning_for_tests();
    let (result, ()) = tokio::join!(f.core.runs().stop(&id), async {
        copied.await.unwrap();
        f.put("web/b.txt", "person\n");
        go.send(()).unwrap();
    });
    result.unwrap();
    let message = notice(&f, &planner).await;
    let card = &message.notice.unwrap().card;
    assert_eq!(card["left_files"], serde_json::json!(["web/b.txt"]));
    assert_eq!(card["saved_files"], serde_json::json!(["web/a.txt"]));
    assert!(message.prompt.contains("web/b.txt"));
    f.finish().await;
}
