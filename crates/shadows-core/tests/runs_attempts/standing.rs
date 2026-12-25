//! How tasks and plans stand in the one read of every project.
use super::*;
use serde_json::json;

impl Fixture {
    /// The fixture's only project as the standing answers it, with nothing unread.
    async fn stands(&self) -> Value {
        let standing = self.core.project_state().standing().await.unwrap();
        let mut standing = serde_json::to_value(standing).unwrap();
        assert_eq!(standing["unread"], json!([]));
        assert_eq!(standing["projects"][0]["unread"], json!([]));
        standing["projects"][0].take()
    }
}

#[tokio::test]
async fn an_executor_is_one_row_and_its_task_speaks_for_it() {
    let f = fixture().await;
    f.hold();
    let attempt = f.start("s1", 3).await.unwrap();
    let row = f.stands().await;
    assert_eq!(row["working"].as_array().unwrap().len(), 1, "{row:#}");
    let working = &row["working"][0];
    assert_eq!(
        (&working["title"], &working["agent"]),
        (&json!("Task 3"), &json!("Executor"))
    );
    assert_eq!(working["at"]["task"], 3);
    assert_eq!(working["at"]["attempt_id"], attempt.id.as_str());
    assert_eq!(working["at"]["workflow_id"], f.workflow.as_str());

    // Its turn ends without a commit: still one row, now among the stopped.
    f.release();
    assert_eq!(f.settled(&attempt).await.state, AttemptState::Failed);
    let row = f.stands().await;
    assert_eq!(row["working"], json!([]));
    assert_eq!(row["stopped"].as_array().unwrap().len(), 1, "{row:#}");
    assert_eq!(row["stopped"][0]["cause"], "no_commit");
    assert_eq!(row["stopped"][0]["at"]["attempt_id"], attempt.id.as_str());
    f.finish().await;
}

#[tokio::test]
async fn a_task_waits_for_the_person_once_its_additions_are_spent() {
    let f = fixture().await;
    let waits = |row: &Value| -> Option<Value> {
        let mut waiting = row["waiting"].as_array().unwrap().iter();
        waiting.find(|row| row["at"]["task"] == 3).cloned()
    };
    f.capped_chain().await;
    let row = f.stands().await;
    assert_eq!(waits(&row), None);
    assert_eq!(row["unsettled"][0]["kind"], "to_judge");

    let grant = planner_grant(&f).await;
    let refused = f.core.runs().amend(&grant, &f.workflow, 3, "more".into());
    assert!(matches!(
        refused.await,
        Err(RunsError::AdditionsSpent { task: 3 })
    ));
    let row = f.stands().await;
    assert_eq!(row["unsettled"], json!([]));
    let waiting = waits(&row).unwrap();
    assert_eq!(waiting["kind"], "handed_back");
    assert_eq!(waiting["blocks_agent"], false);
    f.finish().await;
}

#[tokio::test]
async fn a_done_task_whose_recheck_fails_no_longer_holds() {
    let f = rechecks::done_task(true).await;
    assert_eq!(f.stands().await["unsettled"], json!([]));
    rechecks::cause(&f).await;
    rechecks::finished(&f).await;
    let row = f.stands().await;
    assert_eq!(row["unsettled"].as_array().unwrap().len(), 1, "{row:#}");
    assert_eq!(row["unsettled"][0]["kind"], "no_longer_holds");
    assert_eq!(row["unsettled"][0]["at"]["task"], 3);
    f.finish().await;
}

#[tokio::test]
async fn a_draft_waits_once_nobody_is_writing_it() {
    let f = fixture_with(false, None).await;
    let plans = |row: &Value| -> Vec<Value> {
        let waiting = row["waiting"].as_array().unwrap().iter();
        let plans = waiting.filter(|row| row["kind"] == "plan");
        plans.map(|row| row["at"]["workflow_id"].clone()).collect()
    };
    let ready = plans(&f.stands().await);
    assert!(ready.contains(&json!(f.workflow.as_str())), "{ready:?}");

    // Its Planner is at work again, and may still change it.
    let thread = planner_grant(&f).await.thread_id.unwrap();
    let turn = shadows_core::SendTurn {
        command_id: "write".into(),
        prompt: "hang".into(),
        attachments: Vec::new(),
        model: "fake-large".into(),
        mode: "acceptEdits".into(),
        effort: Some("high".into()),
        focus: None,
        plan: None,
        client_tab: None,
    };
    let turn = f.core.turns().send(thread, turn).await.unwrap();
    assert_eq!(plans(&f.stands().await), Vec::<Value>::new());
    f.core.turns().stop(&turn).await.unwrap();
    f.finish().await;
}
