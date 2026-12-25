//! The care of a task rises by itself with what its work really changes, whatever its plan named.
use super::apart::{put_in, unasked};
use super::*;
use serde_json::json;

const MIGRATION: &str = "web/migrations/0002_users.sql";

impl Fixture {
    async fn care(&self, task: u32) -> Value {
        let care = self.core.runs().care(&self.workflow, 1, task).await;
        serde_json::to_value(care.unwrap()).unwrap()
    }
}

/// T6 may write anything under `docs/`, so its plan does not say that it is words alone.
const PAGE: &str = "docs/guide.md";
const BESIDE: &str = "docs/migrations/0002_users.sql";
const ADDS: &str = "ALTER TABLE users ADD COLUMN age INT;\n";

#[tokio::test]
async fn a_text_task_that_brings_a_migration_goes_up_while_it_is_done() {
    let f = fixture().await;
    let (_, grant) = f.begin(6).await;
    f.put(PAGE, "How to sign in and pay.\n");
    // The person's own file in the same folder, outside what the task may write.
    f.put("secrets/.env", "ANY=1\n");
    let same = json!({ "tier": "ordinary", "raised_from": null, "reasons": [] });
    assert_eq!(
        f.care(6).await,
        same,
        "a change of text asks for nothing new"
    );

    f.put(BESIDE, ADDS);
    let raised = json!({
        "tier": "guarded",
        "raised_from": "ordinary",
        "reasons": [{ "rule": "stored_data", "path": BESIDE }],
    });
    assert_eq!(f.care(6).await, raised, "only in the folder yet");

    // It took the migration back: nothing of it is left to be careful about.
    std::fs::remove_file(f.root.join(BESIDE)).unwrap();
    assert_eq!(f.care(6).await, same);

    f.put(BESIDE, ADDS);
    let sha = f.commit(&[PAGE, BESIDE], "guide");
    f.report(&grant, &sha).await.unwrap();
    assert_eq!(f.care(6).await, raised, "committed and reported");
    f.finish().await;
}

#[tokio::test]
async fn a_line_that_lets_somebody_in_raises_a_file_with_an_ordinary_name() {
    let f = fixture().await;
    f.begin(5).await;
    f.put("web/page.js", "exports.title = 'Orders';\n");
    assert_eq!(f.care(5).await["raised_from"], Value::Null);
    f.put("web/page.js", "if (!user.isAdmin) return refuse();\n");
    let raised = f.care(5).await;
    assert_eq!(
        raised["reasons"],
        json!([{ "rule": "access", "path": "web/page.js" }]),
        "{raised:#}"
    );
    f.finish().await;
}

#[tokio::test]
async fn work_in_a_folder_of_its_own_is_weighed_there() {
    let f = unasked(true).await;
    f.hold();
    let attempt = f.start_apart("apart", 5).await.unwrap();
    let folder = f.folder(&attempt).await;
    assert_eq!(f.care(5).await["raised_from"], Value::Null);
    put_in(
        &folder,
        MIGRATION,
        "ALTER TABLE users ADD COLUMN age INT;\n",
    );
    let raised = f.care(5).await;
    assert_eq!(raised["tier"], "guarded", "{raised:#}");
    assert_eq!(raised["reasons"][0]["path"], MIGRATION);
    std::fs::write(folder.join("release"), "").unwrap();
    f.finish().await;
}
