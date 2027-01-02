//! What a real Claude Code goes on to do by itself, when a command it left in the background
//! ends, is a turn of its conversation. CI skips these; run them signed in, with
//! `-- --ignored --test-threads=1`.
use std::time::Duration;

use shadows_core::{Operation, SendTurn, ThreadEntryKind, Turns};

use crate::app::{self, App};
use crate::listening::{self, Listening};
use crate::live;

const LEAVE_ONE: &str = "Use the Bash tool once with run_in_background set to true and the command \
    `sleep 15; echo marker-7431`. Then end your turn at once with the word WAITING; do not wait for \
    it and do not read its output. When you are told that it ended, read its output and answer \
    with the marker it printed, and nothing else.";

fn turn(command: &str, prompt: &str) -> SendTurn {
    SendTurn {
        command_id: command.into(),
        prompt: prompt.into(),
        attachments: vec![],
        model: live::SUBSCRIPTION_MODEL.into(),
        mode: "auto".into(),
        effort: Some("high".into()),
        focus: None,
        plan: None,
        client_tab: None,
    }
}

/// The app with one turn ended whose command still runs, and that turn.
async fn left_one(live: &live::LiveAdapter, dir: &std::path::Path) -> (Listening, Operation) {
    let l = listening::listening_on(dir, live.adapter.clone()).await;
    l.app.core.follow_sessions();
    let op = (l.app.core.turns())
        .send_with_default_effort(
            l.app.thread.clone(),
            turn("leaves-one", LEAVE_ONE),
            shadows_core::BegunBy::Person,
        )
        .await
        .unwrap();
    let ended = until(&l.app, 120, |all| {
        all.iter().find(|o| o.id == op && o.finished_at.is_some())
    })
    .await;
    assert_eq!(ended.status_kind, "Completed", "{ended:?}");
    (l, ended)
}

/// The turn of the thread, newest first, that `pick` chooses, once there is one.
async fn until(
    app: &App,
    seconds: u64,
    pick: impl Fn(&[Operation]) -> Option<&Operation>,
) -> Operation {
    for _ in 0..seconds * 10 {
        let all = app.core.turns().operations(&app.thread).await.unwrap();
        if let Some(found) = pick(&all) {
            return found.clone();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let all = app.core.turns().operations(&app.thread).await.unwrap();
    println!("waiting: {:?}", app.core.turns().queued(&app.thread).await);
    panic!(
        "no such turn after {seconds}s: {all:?}\n{:?}",
        app::entries(app).await
    );
}

#[tokio::test]
#[ignore = "live: needs the signed-in Claude Code subscription"]
async fn live_what_claude_goes_on_to_do_is_shown_counted_and_keeps_messages_waiting() {
    let live = live::subscription_adapter();
    let tmp = tempfile::tempdir().unwrap();
    let (l, first) = left_one(&live, tmp.path()).await;
    let app = &l.app;
    let own = until(app, 60, |all| all.first().filter(|o| o.id != first.id)).await;
    // The person writes while it works: the message waits and is sent once, after it.
    let queued = (app.core.turns())
        .queue(
            app.thread.clone(),
            turn("meanwhile", "Answer with the word LATER."),
        )
        .await
        .unwrap();
    println!("queued while it works: {queued:?}");
    let last = until(app, 120, |all| {
        all.first()
            .filter(|o| all.len() == 3 && o.finished_at.is_some())
    })
    .await;
    assert_eq!(last.status_kind, "Completed", "{last:?}");
    let own = Turns::get_operation_for_test(&app.storage, &own.id)
        .await
        .unwrap();
    assert_eq!(own.status_kind, "Completed", "{own:?}");
    assert!(own.finished_at <= last.started_at, "{own:?} {last:?}");

    let entries = app::entries(app).await;
    let said = |kind, op: &Operation| {
        let of = Some(op.id.as_str());
        let mine = entries
            .iter()
            .filter(move |e| e.kind == kind && e.operation_id.as_ref().map(|id| id.as_ref()) == of);
        mine.map(|e| e.body.clone()).collect::<Vec<_>>()
    };
    println!("why: {:?}", said(ThreadEntryKind::WentOn, &own));
    assert_eq!(said(ThreadEntryKind::WentOn, &own).len(), 1, "{entries:?}");
    let answer = said(ThreadEntryKind::AgentMessage, &own).join("\n");
    assert!(answer.contains("marker-7431"), "{entries:?}");
    assert!(
        said(ThreadEntryKind::AgentMessage, &last)
            .join("")
            .contains("LATER")
    );

    // The turns begun under the first one's name are it and what it went on to do.
    let spent = app
        .core
        .turns()
        .spent(&app.thread, "leaves-one")
        .await
        .unwrap();
    println!("spent: {spent:?}");
    assert_eq!(spent.len(), 2, "{spent:?}");
    assert!(
        spent.iter().all(|s| s.tokens.is_some_and(|t| t.output > 0)),
        "{spent:?}"
    );
}

#[tokio::test]
#[ignore = "live: needs the signed-in Claude Code subscription"]
async fn live_stop_ends_what_claude_went_on_to_do_and_the_conversation_goes_on() {
    let live = live::subscription_adapter();
    let tmp = tempfile::tempdir().unwrap();
    let (l, first) = left_one(&live, tmp.path()).await;
    let app = &l.app;
    let own = until(app, 60, |all| {
        (all.first()).filter(|o| o.id != first.id && o.status_kind == "Running")
    })
    .await;
    app.core.turns().stop(&own.id).await.unwrap();
    // Its watcher records the ending a moment after the adapter confirms it.
    let stopped = until(app, 30, |all| {
        all.iter()
            .find(|o| o.id == own.id && o.finished_at.is_some())
    })
    .await;
    assert_eq!(stopped.status_kind, "Cancelled", "{stopped:?}");
    (app.core.turns())
        .send_with_default_effort(
            app.thread.clone(),
            turn("after", "Answer with the word AFTER."),
            shadows_core::BegunBy::Person,
        )
        .await
        .unwrap();
    let last = until(app, 120, |all| {
        all.first()
            .filter(|o| all.len() == 3 && o.finished_at.is_some())
    })
    .await;
    assert_eq!(last.status_kind, "Completed", "{last:?}");
    assert!(app::last_agent_entry(app).await.body.contains("AFTER"));
}
