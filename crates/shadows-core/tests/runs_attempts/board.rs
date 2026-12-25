//! What stands between a project and its goal, over real work: a real repository, real checks
//! and the files as they stand now. The order of what is in the way is tested beside its rule,
//! in `project-state/src/board/rank.rs`.
use super::evidence::{REAL, built};
use super::*;
use serde_json::json;

const LINE: &str = "backend/app/orders.js";

impl Fixture {
    async fn board(&self) -> Value {
        let board = self.core.project_state().board(&self.project).await;
        serde_json::to_value(board.unwrap()).unwrap()
    }

    /// The board once all of it was read. A busy machine may not give the files within its bound,
    /// and then it says so and is asked again.
    async fn whole_board(&self) -> Value {
        let mut board = self.board().await;
        for _ in 0..20 {
            if board["unread"] == json!([]) {
                break;
            }
            board = self.board().await;
        }
        assert_eq!(board["unread"], json!([]), "{board:#}");
        board
    }
}

#[tokio::test]
async fn a_done_task_whose_recheck_fails_is_the_worst_of_its_project() {
    let f = rechecks::done_task(true).await;
    rechecks::cause(&f).await;
    rechecks::finished(&f).await;
    let board = f.whole_board().await;
    assert_eq!(board["worst"]["kind"], "no_longer_holds", "{board:#}");
    assert_eq!(board["worst"]["at"]["task"], 3);
    let broken = &board["no_longer_holds"][0];
    assert_eq!(broken["state"], "failed");
    assert_eq!(broken["check"]["ran"], "recheck", "{board:#}");
    assert!(broken["check"]["at"].is_string());
    assert_eq!(board["never_proved"], json!([]));
    f.finish().await;
}

#[tokio::test]
async fn a_done_task_is_held_against_the_files_that_stand_now() {
    let (f, _, _) = built(REAL).await;
    let outcome = AppCore::design_for_tests(f.storage.clone())
        .seed_delivery_outcome_for_tests(&f.project)
        .await
        .unwrap();
    let plan: String = sqlx::query_scalar("SELECT plan_id FROM workflow WHERE id = ?")
        .bind(f.workflow.as_str())
        .fetch_one(f.storage.reader())
        .await
        .unwrap();
    let plan = shadows_core::PlanId::from_literal(plan);
    AppCore::plans_for_tests(f.storage.clone())
        .link_plan_outcome_for_test(&f.project, &plan, &outcome)
        .await
        .unwrap();
    let runs = f.core.runs();
    let tried = Some("I tried it".into());
    let marked = runs.mark_done("tried".into(), &f.workflow, 1, 3, true, tried);
    marked.await.unwrap();

    // One of its two lines has a test, and nobody checks the other.
    let board = f.whole_board().await;
    assert_eq!(board["no_longer_holds"], json!([]), "{board:#}");
    let never = &board["never_proved"][0];
    assert_eq!(
        (&never["state"], &never["item"], &never["done_by"]),
        (
            &json!("not_checked"),
            &json!("It is quick"),
            &json!("person")
        )
    );
    assert_eq!(board["outcomes"]["at_work"], 1);

    f.put(LINE, "exports.retry = () => 2;\n");
    let board = f.whole_board().await;
    assert_eq!(board["never_proved"], json!([]), "{board:#}");
    let aged = &board["no_longer_holds"][0];
    assert_eq!(aged["state"], "needs_recheck");
    assert_eq!(aged["why"]["path"], LINE);

    // With no time for the files, a task whose proof stands on none still has its answer.
    let asked = [(f.workflow.clone(), 1, 3), (f.workflow.clone(), 1, 4)];
    let late = f.core.runs().proofs(&asked, Some(Duration::ZERO)).await;
    assert!(late[0].is_err(), "{late:?}");
    assert!(late[1].is_ok(), "{late:?}");

    // Without its history nothing can be compared, and that is said instead of a good answer.
    let root = &f.root;
    std::fs::rename(root.join(".git"), root.join("moved")).unwrap();
    let board = f.board().await;
    assert_eq!(board["tasks_unread"], 1, "{board:#}");
    assert_eq!(board["unread_tasks"][0]["at"]["task"], 3);
    let unread = board["unread"].as_array().unwrap().iter();
    assert!(
        unread.clone().any(|part| part["part"] == "proofs"),
        "{board:#}"
    );
    assert_eq!(board["no_longer_holds"], json!([]));
    assert_eq!(board["never_proved"], json!([]));
    std::fs::rename(root.join("moved"), root.join(".git")).unwrap();
    f.finish().await;
}

#[tokio::test]
async fn a_board_whose_questions_cannot_be_read_says_so() {
    let f = fixture().await;
    let rename = "ALTER TABLE person_question RENAME TO gone";
    let write = sqlx::query(rename).execute(f.storage.reader());
    write.await.unwrap();
    let board = f.board().await;
    assert_eq!(board["unread"][0]["part"], "questions", "{board:#}");
    assert!(!board["unread"][0]["reason"].as_str().unwrap().is_empty());
    f.finish().await;
}
