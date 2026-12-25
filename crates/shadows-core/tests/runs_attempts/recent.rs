//! How far each project has come, and what was recorded of it since the person last looked.
use super::*;
use serde_json::json;
use shadows_core::{DecisionInput, QuestionId, QuestionOption, Since};

/// Before every other moment these tests see.
const LONG_AGO: &str = "2026-01-01T00:00:00.000000000Z";

impl Fixture {
    async fn read_recent(&self, since: &[Since]) -> Value {
        let recent = self.core.project_state().recent(since).await.unwrap();
        serde_json::to_value(recent).unwrap()
    }

    /// What the fixture's only project tells a person whose last look ended at `after`, with
    /// nothing unread.
    async fn changes(&self, after: &Value) -> Value {
        let mut recent = self.read_recent(&[self.look(after)]).await;
        assert_eq!(recent["unread"], json!([]));
        assert_eq!(recent["projects"][0]["unread"], json!([]));
        recent["projects"][0]["changes"].take()
    }

    fn look(&self, after: &Value) -> Since {
        Since {
            project_id: self.project.clone(),
            after: after.as_i64().unwrap(),
        }
    }

    async fn ask(&self, question: &str) -> (ThreadId, QuestionId) {
        let thread = planner_grant(self).await.thread_id.unwrap();
        let options = ["Yes", "No"].map(|label| QuestionOption {
            label: label.into(),
        });
        let turns = self.core.turns();
        let asked = turns.ask(&thread, question.into(), options.to_vec());
        let asked = asked.await.unwrap();
        (thread, asked)
    }

    /// A turn of the plan's Planner: a question is answered to a conversation that had one, and
    /// a decision is proposed in one.
    async fn planner_at_work(&self, prompt: &str) {
        let thread = planner_grant(self).await.thread_id.unwrap();
        let turn = shadows_core::SendTurn {
            command_id: prompt.into(),
            prompt: prompt.into(),
            attachments: Vec::new(),
            model: "fake-large".into(),
            mode: "acceptEdits".into(),
            effort: Some("high".into()),
            focus: None,
            plan: None,
            client_tab: None,
        };
        self.core.turns().send(thread, turn).await.unwrap();
    }

    async fn decide(&self) -> String {
        let input = DecisionInput {
            id: None,
            expected_version: None,
            title: "Keep SQLite".into(),
            decision: "One file".into(),
            rationale: "Nothing to run beside it".into(),
            source: String::new(),
        };
        let grant = planner_grant(self).await;
        let design = self.core.design();
        let made = design.propose_decision(&grant, "propose".into(), input);
        let made = made.await.unwrap();
        let accepted = design.accept_decision("accept".into(), &self.project, &made.id, 1);
        accepted.await.unwrap();
        made.id
    }

    async fn write(&self, sql: &'static str) {
        let done = sqlx::query(sql).execute(self.storage.reader()).await;
        done.unwrap();
    }
}

fn kinds(changes: &Value) -> Vec<&str> {
    let items = changes["items"].as_array().unwrap().iter();
    items.map(|item| item["kind"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn a_project_tells_what_came_since_the_last_look() {
    let f = fixture().await;
    let first = f.read_recent(&[]).await;
    let row = &first["projects"][0];
    assert_eq!(row["plans"], json!({ "approved": 1, "draft": 1 }));
    let tasks = row["tasks"]["total"].as_u64().unwrap();
    assert_eq!(row["tasks"]["not_started"], tasks);
    assert_eq!(row["changes"], Value::Null, "nobody said when they looked");
    let before = f.changes(&json!(0)).await;
    assert_eq!(kinds(&before), ["plan_approved"]);
    assert_eq!(before["items"][0]["title"], "Web");

    let runs = f.core.runs();
    let done = runs.mark_done("one".into(), &f.workflow, 1, 1, true, None);
    done.await.unwrap();
    let attempt = f.start("s1", 3).await.unwrap();
    assert_eq!(f.settled(&attempt).await.state, AttemptState::Failed);
    f.planner_at_work("hang").await;
    let decision = f.decide().await;
    let (thread, question) = f.ask("Which port?").await;

    let changes = f.changes(&first["upto"]).await;
    let told = [
        "question_asked",
        "decision_accepted",
        "task_stopped",
        "task_done",
    ];
    assert_eq!(kinds(&changes), told, "the newest first");
    assert_eq!(changes["more"], 0);
    let at = |n: usize| (&changes["items"][n]["title"], &changes["items"][n]["at"]);
    let (title, place) = at(0);
    assert_eq!(title, "Which port?");
    assert_eq!(place["thread_id"], thread.as_str());
    assert_eq!(place["item_id"], question.as_str());
    let (title, place) = at(1);
    assert_eq!(title, "Keep SQLite");
    assert_eq!(place["item_id"], decision.as_str());
    let (title, place) = at(2);
    assert_eq!(title, "Task 3");
    assert_eq!(place["attempt_id"], attempt.id.as_str());
    let (title, place) = at(3);
    assert_eq!(title, "Task 1");
    assert_eq!(place["workflow_id"], f.workflow.as_str());
    assert_eq!((&place["version"], &place["task"]), (&json!(1), &json!(1)));
    // Nobody ran it: its mark is a word, and the row says so.
    assert_eq!(changes["items"][3]["stands_over"], "no_commit");

    let now = f.read_recent(&[f.look(&first["upto"])]).await;
    let row = &now["projects"][0]["tasks"];
    assert_eq!((&row["done"], &row["started"]), (&json!(1), &json!(1)));
    let later = f.changes(&now["upto"]).await;
    assert_eq!(later, json!({ "items": [], "more": 0 }));
    f.finish().await;
}

/// A question answered since, a task taken up again and a mark taken back are not news.
#[tokio::test]
async fn what_is_no_longer_so_is_not_told() {
    let f = fixture().await;
    let look = f.read_recent(&[]).await["upto"].take();
    let runs = f.core.runs();
    let attempt = f.start("s1", 3).await.unwrap();
    f.settled(&attempt).await;
    f.planner_at_work("hang").await;
    let (thread, question) = f.ask("Which port?").await;
    let mark = runs.mark_done("on".into(), &f.workflow, 1, 1, true, None);
    mark.await.unwrap();
    let told = f.changes(&look).await;
    assert_eq!(
        kinds(&told),
        ["task_done", "question_asked", "task_stopped"]
    );

    let answered = f.core.turns().answer("a".into(), &thread, &question, 0);
    answered.await.unwrap();
    let mark = runs.mark_done("off".into(), &f.workflow, 1, 1, false, None);
    mark.await.unwrap();
    f.hold();
    f.start("s2", 3).await.unwrap();
    let told = f.changes(&look).await;
    assert_eq!(told, json!({ "items": [], "more": 0 }));
    f.finish().await;
}

/// Version 2 keeps the mark of the task it did not change: it is told once, as version 2's.
#[tokio::test]
async fn a_mark_carried_to_the_next_version_is_told_there() {
    let f = rechecks::done_task(false).await;
    let next = carried_marks::second_version(&f).await;
    let told = f.changes(&json!(0)).await;
    assert_eq!(kinds(&told), ["plan_approved", "task_done"]);
    for item in told["items"].as_array().unwrap() {
        assert_eq!(item["at"]["workflow_id"], next.as_str());
    }
    assert_eq!(told["items"][1]["at"]["task"], 3);
    f.finish().await;
}

#[tokio::test]
async fn past_thirty_changes_only_their_number_is_said() {
    let f = fixture().await;
    let look = f.read_recent(&[]).await["upto"].take();
    for n in 1..=32 {
        f.ask(&format!("Question {n}?")).await;
    }
    let told = f.changes(&look).await;
    assert_eq!(kinds(&told).len(), 30);
    assert_eq!(told["items"][0]["title"], "Question 32?");
    assert_eq!(told["more"], 2);
    f.finish().await;
}

/// Changing how a project is set up is not working in it; a turn is.
#[tokio::test]
async fn only_somebodys_work_counts_as_the_last_time() {
    let f = fixture().await;
    f.write("UPDATE durable_event SET created_at = '2026-01-01T00:00:00.000000000Z'")
        .await;
    let modes = f.core.projects().set_modes(
        "modes".into(),
        &f.project,
        std::collections::BTreeMap::from([("claude-code".into(), vec!["acceptEdits".into()])]),
    );
    modes.await.unwrap();
    let last = |recent: &Value| recent["projects"][0]["last_at"].as_i64().unwrap();
    let long_ago = Storage::instant(LONG_AGO).unwrap() / 1_000_000_000;
    let recent = f.read_recent(&[]).await;
    assert_eq!(i128::from(last(&recent)), long_ago);
    planner_turn(&f, "turn", "claude-code", "fake-large").await;
    let recent = f.read_recent(&[]).await;
    assert!(i128::from(last(&recent)) > long_ago);
    f.finish().await;
}

/// What could not be read is named and never looks like nothing; a project that is gone is
/// left out and costs the others nothing.
#[tokio::test]
async fn a_part_that_is_not_read_is_named_and_the_rest_is_told() {
    let f = fixture().await;
    let gone = Since {
        project_id: shadows_core::ProjectId::from_literal("gone"),
        after: 0,
    };
    let looks = [gone, f.look(&json!(0))];
    f.write("ALTER TABLE person_question RENAME TO lost_question")
        .await;
    let recent = f.read_recent(&looks).await;
    assert_eq!(recent["projects"].as_array().unwrap().len(), 1);
    assert_eq!(recent["unread"][0]["part"], "questions");
    let row = &recent["projects"][0];
    assert_eq!(kinds(&row["changes"]), ["plan_approved"]);
    assert!(row["last_at"].is_i64());

    f.write("ALTER TABLE run_attempts RENAME TO lost_attempts")
        .await;
    let recent = f.read_recent(&looks).await;
    let row = &recent["projects"][0];
    assert_eq!(row["unread"][0]["part"], "plans");
    assert_eq!((&row["plans"], &row["tasks"]), (&Value::Null, &Value::Null));
    f.write("ALTER TABLE durable_event RENAME COLUMN created_at TO lost_at")
        .await;
    let recent = f.read_recent(&looks).await;
    let row = &recent["projects"][0];
    assert_eq!(
        (&row["last_at"], &row["changes"]),
        (&Value::Null, &Value::Null)
    );
}
