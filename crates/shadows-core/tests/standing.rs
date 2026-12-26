//! How every project stands, in one read: conversations and proposals. The tasks' own rows
//! are tested beside their fixture, in `runs_attempts/standing.rs`.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use shadows_agent::events::LimitCut;
use shadows_core::testing::{LiveHandles, Runtime, Storage, acp};
use shadows_core::{
    AppCore, CoreParts, OperationId, ProjectId, QuestionOption, SendTurn, ThreadId, Turns,
    VisionAction, VisionField, VisionPropose,
};

struct World {
    core: Arc<AppCore>,
    storage: Arc<Storage>,
    root: tempfile::TempDir,
}

async fn world() -> World {
    let root = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&root.path().join("s.sqlite3")).await.unwrap());
    let runtime = AppCore::runtime_for_tests(storage.clone()).await.unwrap().0;
    let core = AppCore::assemble(CoreParts {
        operations: AppCore::operations_for_tests(storage.clone()),
        secrets: shadows_core::testing::secrets(storage.clone(), None),
        storage: storage.clone(),
        runtime: Arc::new(runtime),
        sessions: acp::fake_sessions(storage.clone()),
        handles: Arc::new(LiveHandles::default()),
        bus: tokio::sync::broadcast::channel(256).0,
        ui: tokio::sync::broadcast::channel(64).0,
        mcp_url: acp::MCP_URL.into(),
    });
    World {
        core,
        storage,
        root,
    }
}

impl World {
    async fn project(&self, slug: &str) -> ProjectId {
        let folder = self.root.path().join(slug);
        std::fs::create_dir(&folder).unwrap();
        let folder = folder.to_str().unwrap();
        let projects = self.core.project_lifecycle();
        let made = projects.create(slug.into(), slug, slug, folder).await;
        made.unwrap().id
    }

    async fn thread(&self, project: &ProjectId, title: &str) -> ThreadId {
        let threads = self.core.threads();
        let made = threads.create(title.into(), project, title, None, None);
        made.await.unwrap().id
    }

    async fn send(&self, thread: &ThreadId, command: &str, prompt: &str) -> OperationId {
        let turn = SendTurn {
            command_id: command.into(),
            prompt: prompt.into(),
            attachments: Vec::new(),
            model: "fake-large".into(),
            mode: "acceptEdits".into(),
            effort: Some("high".into()),
            focus: None,
            plan: None,
            client_tab: None,
        };
        self.core.turns().send(thread.clone(), turn).await.unwrap()
    }

    /// Sends `prompt` and waits for its turn's end.
    async fn run(&self, thread: &ThreadId, command: &str, prompt: &str) {
        let turn = self.send(thread, command, prompt).await;
        for _ in 0..400 {
            let read = Turns::get_operation_for_test(&self.storage, &turn).await;
            if read.unwrap().finished_at.is_some() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the turn did not end");
    }

    async fn ask(&self, thread: &ThreadId) -> shadows_core::QuestionId {
        let options = ["SQLite", "Postgres"].map(|label| QuestionOption {
            label: label.into(),
        });
        let turns = self.core.turns();
        let asked = turns.ask(thread, "Which database?".into(), options.to_vec());
        asked.await.unwrap()
    }

    async fn propose(&self, project: &ProjectId, thread: &ThreadId, text: &str) -> String {
        let grant = shadows_core::Grants::issue_thread_grant_for_test(&self.storage, thread);
        let proposal = VisionPropose {
            command_id: Some(format!("{project}-{text}")),
            action: VisionAction::Add,
            field: Some(VisionField::Goals),
            item_id: None,
            text: Some(text.into()),
            replaces: None,
        };
        let grant = grant.await.unwrap().0;
        let proposed = self.core.design().propose_vision(&grant, proposal).await;
        proposed.unwrap().id
    }

    async fn standing(&self) -> Value {
        serde_json::to_value(self.core.project_state().standing().await.unwrap()).unwrap()
    }

    /// The standing once `ready` holds of it.
    async fn standing_when(&self, ready: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..400 {
            let standing = self.standing().await;
            if ready(&standing) {
                return standing;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("never stood so: {:#}", self.standing().await);
    }

    async fn sql(&self, sql: &'static str) {
        let done = sqlx::query(sql).execute(self.storage.reader()).await;
        done.unwrap();
    }

    async fn close(self) {
        let nothing = std::future::pending();
        let closed = self.core.shut_down(Duration::from_secs(5), nothing).await;
        closed.unwrap();
    }
}

fn of<'a>(standing: &'a Value, project: &ProjectId) -> &'a Value {
    let mut projects = standing["projects"].as_array().unwrap().iter();
    projects
        .find(|p| p["project_id"] == project.as_str())
        .unwrap()
}

/// One field of every row of a list.
fn each<'a>(rows: &'a Value, field: &str) -> Vec<&'a Value> {
    let rows = rows.as_array().unwrap().iter();
    rows.map(|row| &row[field]).collect()
}

/// The conversation of every row of a list.
fn threads(rows: &Value) -> Vec<&str> {
    let places = each(rows, "at").into_iter();
    places.map(|at| at["thread_id"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn what_waits_and_what_works_is_listed_in_its_own_project() {
    let w = world().await;
    let (shop, blog) = (w.project("shop").await, w.project("blog").await);
    let (asking, busy, open) = (
        w.thread(&shop, "Asking").await,
        w.thread(&shop, "Busy").await,
        w.thread(&shop, "Open").await,
    );
    let other = w.thread(&blog, "Other").await;
    w.run(&open, "open", "hello").await;
    let question = w.ask(&open).await;
    w.ask(&other).await;
    w.send(&busy, "busy", "activity-hold").await;
    let vision = w.propose(&shop, &busy, "Sell books").await;
    w.send(&asking, "asking", "ask-permission").await;

    let standing = w
        .standing_when(|s| {
            of(s, &shop)["waiting"].as_array().unwrap().len() == 3
                && of(s, &shop)["working"][0]["doing"] == "Run wait"
        })
        .await;
    assert_eq!(standing["unread"], json!([]));
    let at_shop = of(&standing, &shop);
    let waiting = at_shop["waiting"].as_array().unwrap();
    let place = |kind: &str| waiting.iter().find(|row| row["kind"] == kind).unwrap();
    let asked = place("question");
    assert_eq!(asked["title"], "Which database?");
    assert_eq!(asked["agent"], "Planner");
    assert_eq!(asked["at"]["thread_id"], open.as_str());
    assert_eq!(asked["at"]["item_id"], question.as_str());
    let permission = place("permission");
    assert_eq!(permission["title"], "Run echo probe");
    assert_eq!(permission["at"]["thread_id"], asking.as_str());
    assert!(permission["at"]["request_id"].is_string());
    let proposal = &waiting[2];
    assert_eq!(proposal["kind"], "vision");
    assert_eq!(proposal["title"], "Sell books");
    assert_eq!(proposal["at"]["item_id"], vision.as_str());
    assert_eq!(
        each(&at_shop["waiting"], "blocks_agent"),
        [&json!(true), &json!(true), &json!(false)],
        "what holds an agent up comes first"
    );
    // The conversation that holds a permission waits; it is not working as well.
    assert_eq!(threads(&at_shop["working"]), [busy.as_str()]);
    assert_eq!(at_shop["working"][0]["quiet"], false);
    let at_blog = of(&standing, &blog);
    assert_eq!(each(&at_blog["waiting"], "kind"), ["question"]);
    assert_eq!(at_blog["waiting"][0]["at"]["thread_id"], other.as_str());
    assert_eq!(at_blog["working"], json!([]));

    // One question is answered; the person writes past the other.
    let answered = w.core.turns().answer("a".into(), &open, &question, 0).await;
    answered.unwrap();
    w.run(&other, "past", "hello").await;
    let standing = w.standing().await;
    let kinds = each(&of(&standing, &shop)["waiting"], "kind");
    assert_eq!(kinds, ["permission", "vision"]);
    assert_eq!(of(&standing, &blog)["waiting"], json!([]));
    w.close().await;
}

#[tokio::test]
async fn a_conversation_is_stopped_by_its_latest_turn_and_never_by_the_person() {
    let w = world().await;
    let project = w.project("shop").await;
    let failed = w.thread(&project, "Failed").await;
    w.run(&failed, "f1", "exit").await;
    let recovered = w.thread(&project, "Recovered").await;
    w.run(&recovered, "r1", "exit").await;
    w.run(&recovered, "r2", "hello").await;
    let cancelled = w.thread(&project, "Cancelled").await;
    let turn = w.send(&cancelled, "c1", "hang").await;
    w.core.turns().stop(&turn).await.unwrap();
    let cut = w.thread(&project, "Cut").await;
    let runtime = Runtime::register_runtime_instance_for_test(&w.storage, "test");
    let runtime = runtime.await.unwrap();
    let turn = Turns::create_pending_operation_for_test(&w.storage, &cut, &runtime);
    let turn = turn.await.unwrap();
    let limit = LimitCut {
        resets_at: Some(1_795_479_600),
        reported: true,
        account: None,
    };
    let started = Turns::mark_operation_started_for_test(&w.storage, &turn, &runtime);
    started.await.unwrap();
    let marked = Turns::mark_operation_cut_for_test(&w.storage, &turn, "limit", &limit);
    marked.await.unwrap();
    // Two that end within one second have no older one.
    let updated = sqlx::query(
        "UPDATE operation SET finished_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 minute')
         WHERE thread_id = ? AND finished_at IS NOT NULL",
    )
    .bind(failed.as_str())
    .execute(w.storage.reader())
    .await
    .unwrap();
    assert_eq!(updated.rows_affected(), 1);

    let standing = w
        .standing_when(|s| of(s, &project)["working"] == json!([]))
        .await;
    let row = of(&standing, &project);
    let stopped = [failed.as_str(), cut.as_str()];
    assert_eq!(threads(&row["stopped"]), stopped, "the oldest first");
    assert_eq!(each(&row["stopped"], "cause"), ["other", "limit"]);
    assert_eq!(each(&row["stopped"], "how"), ["failed", "failed"]);
    assert_eq!(row["stopped"][1]["resets_at"], 1_795_479_600);
    assert_eq!(row["older_stopped"], 0);

    w.sql("UPDATE operation SET finished_at = '2026-01-01T00:00:00Z' WHERE status_kind = 'Failed'")
        .await;
    let standing = w.standing().await;
    let row = of(&standing, &project);
    assert_eq!(
        (&row["stopped"], &row["older_stopped"]),
        (&json!([]), &json!(2))
    );
    w.close().await;
}

/// What could not be read is named where it is missing, and never looks empty.
#[tokio::test]
async fn a_part_that_cannot_be_read_is_named_and_the_rest_is_served() {
    let w = world().await;
    let (shop, blog) = (w.project("shop").await, w.project("blog").await);
    let (at_shop, at_blog) = (w.thread(&shop, "Shop").await, w.thread(&blog, "Blog").await);
    w.send(&at_shop, "s1", "hang").await;
    w.send(&at_blog, "b1", "hang").await;
    w.ask(&at_shop).await;
    let damaged = w.propose(&shop, &at_shop, "Sell books").await;
    w.propose(&blog, &at_blog, "Write weekly").await;
    let damage = sqlx::query("UPDATE design_vision_proposal SET field = 'nothing' WHERE id = ?")
        .bind(&damaged)
        .execute(w.storage.reader());
    damage.await.unwrap();
    let standing = w.standing().await;
    assert_eq!(standing["unread"], json!([]));
    assert_eq!(each(&of(&standing, &shop)["unread"], "part"), ["proposals"]);
    assert_eq!(each(&of(&standing, &shop)["waiting"], "kind"), ["question"]);
    assert_eq!(of(&standing, &blog)["unread"], json!([]));
    assert_eq!(each(&of(&standing, &blog)["waiting"], "kind"), ["vision"]);

    w.sql("ALTER TABLE person_question RENAME TO gone").await;
    let standing = w.standing().await;
    assert_eq!(each(&standing["unread"], "part"), ["questions"]);
    assert_eq!(each(&of(&standing, &blog)["waiting"], "kind"), ["vision"]);

    // Only AYLUL's own project has groups: no other one is said to miss their messages.
    let home = w.root.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let projects = w.core.projects();
    let aylul = projects.ensure_assistant("aylul", "AYLUL", &home).await;
    let aylul = aylul.unwrap().id;
    w.sql(
        "INSERT INTO message_group (id, project_id, name, created_at)
         SELECT 'g1', id, 'Team', created_at FROM project WHERE slug = 'aylul'",
    )
    .await;
    w.sql("ALTER TABLE message RENAME TO burnt").await;
    let standing = w.standing().await;
    assert_eq!(each(&standing["unread"], "part"), ["questions"]);
    assert_eq!(each(&of(&standing, &aylul)["unread"], "part"), ["messages"]);
    assert_eq!(of(&standing, &blog)["unread"], json!([]));

    w.sql("ALTER TABLE project RENAME TO lost").await;
    assert!(w.core.project_state().standing().await.is_err());
}
