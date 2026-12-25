//! How tasks and plans stand in the one read of every project.
use super::*;
use serde_json::json;
use shadows_core::workspaces::{Held, WorkOwner};

impl Fixture {
    /// The fixture's only project as the standing answers it, with nothing unread.
    async fn stands(&self) -> Value {
        let standing = self.core.project_state().standing().await.unwrap();
        let mut standing = serde_json::to_value(standing).unwrap();
        assert_eq!(standing["unread"], json!([]));
        assert_eq!(standing["projects"][0]["unread"], json!([]));
        standing["projects"][0].take()
    }

    /// A committed attempt at T1, which T6 needs.
    async fn reported(&self) -> core_runs::AttemptId {
        let thread = self.executor_thread(1).await;
        self.chain_attempt(&thread, 1, 1, "committed", None, false)
            .await
    }

    /// Whom a work of T1 belongs to.
    fn first_task(&self) -> WorkOwner {
        WorkOwner::Task {
            workflow_id: self.workflow.as_str().into(),
            version: 1,
            task: 1,
        }
    }

    /// Changes who wrote the plan's version, or that its conversation is still there.
    async fn author(&self, sql: &'static str, id: &str) {
        let write = sqlx::query(sql).bind(id).bind(SOURCE);
        write.execute(self.storage.reader()).await.unwrap();
    }
}

fn results(row: &Value) -> Vec<Value> {
    let waiting = row["waiting"].as_array().unwrap().iter();
    waiting
        .filter(|row| row["kind"] == "result")
        .cloned()
        .collect()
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

#[tokio::test]
async fn a_work_with_its_own_folder_waits_for_the_person_until_it_is_refused() {
    let f = fixture().await;
    let attempt = f.reported().await;
    let works = f.core.workspaces();
    let owner = f.first_task();
    let opened = works.open(&f.project, &owner, &[]).await.unwrap();
    let work = opened.workspace;
    std::fs::write(Path::new(&work.folder).join("new.txt"), "new\n").unwrap();
    let commit = works.keep_agent_work(&work.id, "Claude").await;
    let commit = commit.unwrap().unwrap();
    assert_eq!(results(&f.stands().await), Vec::<Value>::new());

    let ready = works.send_ready(&work.id, &commit);
    ready.await.unwrap();
    let row = f.stands().await;
    assert_eq!(row["unsettled"], json!([]), "the work speaks for its task");
    let waits = &results(&row)[0];
    assert_eq!(
        (&waits["title"], &waits["held"]),
        (&json!("Task 1"), &json!(null))
    );
    assert_eq!(waits["blocks_agent"], true, "Task 6 needs it");
    assert_eq!(waits["since"], 1_791_158_460, "when the attempt ended");
    assert_eq!(waits["at"]["task"], 1);
    assert_eq!(waits["at"]["attempt_id"], attempt.as_str());
    assert_eq!(waits["at"]["work_id"], work.id.as_str());

    works.hold(&work.id, Held::NoChecks).await.unwrap();
    let held = &results(&f.stands().await)[0]["held"];
    assert_eq!(held["kind"], "no_checks", "why it is held is told");
    let refused = works.reject("no".into(), &work.id, false);
    refused.await.unwrap();
    assert_eq!(results(&f.stands().await), Vec::<Value>::new());
    f.finish().await;
}

#[tokio::test]
async fn a_result_no_planner_of_ours_hears_is_the_persons() {
    let f = fixture().await;
    let attempt = f.reported().await;
    let grant = planner_grant(&f).await;
    f.author(
        "UPDATE planning_thread SET removed_at = '2026-10-05T00:02:00Z'
          WHERE id = ? AND ? <> ''",
        grant.thread_id.as_ref().unwrap().as_str(),
    )
    .await;
    let row = f.stands().await;
    assert_eq!(row["unsettled"], json!([]), "{row:#}");
    assert_eq!(results(&row)[0]["at"]["attempt_id"], attempt.as_str());
    assert_eq!(results(&row)[0]["blocks_agent"], true, "Task 6 needs it");

    // A plan another program wrote has no Planner here at all.
    let guard = sqlx::query("DROP TRIGGER workflow_frozen_immutable");
    guard.execute(f.storage.reader()).await.unwrap();
    f.author(
        "UPDATE workflow SET written_by_thread = NULL, written_by_operation = NULL,
           written_by_grant = ? WHERE id = ?",
        grant.id.as_str(),
    )
    .await;
    let row = f.stands().await;
    assert_eq!(results(&row)[0]["at"]["attempt_id"], attempt.as_str());

    // The person reads it in the work's own folder before they mark the task done.
    let owner = f.first_task();
    let opened = f.core.workspaces().open(&f.project, &owner, &[]);
    let work = opened.await.unwrap().workspace;
    let wrote = sqlx::query("UPDATE run_attempts SET workspace_id = ? WHERE id = ?");
    let wrote = wrote.bind(work.id.as_str()).bind(attempt.as_str());
    wrote.execute(f.storage.reader()).await.unwrap();
    let row = f.stands().await;
    assert_eq!(results(&row)[0]["at"]["work_id"], work.id.as_str());
    f.finish().await;
}

#[tokio::test]
async fn a_result_its_planner_hears_adds_no_row() {
    let f = fixture().await;
    f.reported().await;
    let row = f.stands().await;
    assert_eq!(results(&row), Vec::<Value>::new());
    assert_eq!(row["unsettled"][0]["kind"], "to_judge");
    f.finish().await;
}
