//! The attempt file list recorded at admission and as the attempt progresses.
use super::*;
use serde_json::json;

async fn changes(f: &Fixture, id: &AttemptId) -> Value {
    serde_json::to_value(f.core.runs().changes(id).await.unwrap()).unwrap()
}

#[tokio::test]
async fn a_running_attempt_lists_what_it_changed_so_far() {
    let f = fixture_with(false, None).await;
    let PlanOp::TaskAdd { task: mut content } = task(5, "web/**") else {
        unreachable!()
    };
    content.contract = Some(
        serde_json::from_value(json!({
            "files":[{"path":"web/new.txt","action":"create","purpose":"New file"},
                {"path":"web/later.txt","action":"create","purpose":"Later file"},
                {"path":"web/a.txt","action":"read","purpose":"Read only"}]
        }))
        .unwrap(),
    );
    f.core
        .plans()
        .edit_plan_for_test(
            &command("edit"),
            &Writer::Person,
            None,
            &f.workflow,
            1,
            &[PlanOp::TaskUpdate { task: content }],
        )
        .await
        .unwrap();
    f.core
        .plans()
        .approve_plan_for_test(&command("approve"), &f.workflow, 2)
        .await
        .unwrap();
    f.put("web/a.txt", "base");
    f.put("web/b.txt", "base");
    f.commit(&["web/a.txt", "web/b.txt"], "seed");
    f.hold();
    let id = f.start("changes", 5).await.unwrap().id;
    f.put("web/a.txt", "edit");
    std::fs::remove_file(f.root.join("web/b.txt")).unwrap();
    f.put("web/new.txt", "new");
    f.put("other.txt", "person");
    let list = changes(&f, &id).await;
    assert_eq!(list["source"], "folder");
    assert_eq!(list["writes"], json!(["web/**"]));
    assert_eq!(list["declared"][1]["path"], "web/later.txt");
    assert_eq!(list["declared"].as_array().unwrap().len(), 2);
    let files = list["files"].as_array().unwrap();
    assert_eq!(files.len(), 3);
    assert_eq!(files[0]["change"], "modified");
    assert_eq!(files[1]["change"], "deleted");
    assert_eq!(files[2]["change"], "added");
    assert_eq!(files[2]["declared"], true);
    assert_eq!(files[0]["declared"], false);
    f.finish().await;
}

#[tokio::test]
async fn a_committed_attempt_lists_its_commit() {
    let f = fixture().await;
    let (id, grant) = f.begin(5).await;
    f.put("web/a.txt", "new");
    let sha = f.commit(&["web/a.txt"], "new");
    f.report(&grant, &sha).await.unwrap();
    f.put("web/b.txt", "other");
    let list = changes(&f, &id).await;
    assert_eq!(list["source"], "commit");
    assert_eq!(list["files"][0]["change"], "added");
    assert_eq!(list["files"].as_array().unwrap().len(), 1);
    f.finish().await;
}

#[tokio::test]
async fn a_stopped_attempt_lists_its_save() {
    let f = fixture().await;
    let (id, _) = f.begin(5).await;
    f.put("web/a.txt", "new");
    f.wrote(&id, &["web/a.txt"]).await;
    f.core.runs().stop(&id).await.unwrap();
    let list = changes(&f, &id).await;
    assert_eq!(list["source"], "saved");
    assert_eq!(list["files"][0]["state"], "cleaned");
    f.finish().await;
}

#[tokio::test]
async fn an_attempt_that_changed_nothing_lists_nothing() {
    let f = fixture().await;
    let (id, _) = f.begin(5).await;
    f.core.runs().stop(&id).await.unwrap();
    let list = changes(&f, &id).await;
    assert_eq!(list["source"], "none");
    assert_eq!(list["files"], json!([]));
    f.finish().await;
}

#[tokio::test]
async fn a_failed_save_lists_what_was_left() {
    let f = fixture().await;
    let (id, _) = f.begin(5).await;
    std::fs::write(f.root.join(".git/refs/shadows"), "").unwrap();
    f.put("web/a.txt", "new");
    f.put("web/b.txt", "new");
    f.wrote(&id, &["web/a.txt", "web/b.txt"]).await;
    f.core.runs().stop(&id).await.unwrap();
    let list = changes(&f, &id).await;
    assert_eq!(list["source"], "left");
    assert_eq!(list["files"][0]["changed_since"], false);
    f.put("web/a.txt", "mine");
    f.git(&["add", "web/b.txt"]);
    let list = changes(&f, &id).await;
    assert_eq!(list["files"][0]["changed_since"], true);
    assert_eq!(list["files"][1]["changed_since"], true);
    f.finish().await;
}
