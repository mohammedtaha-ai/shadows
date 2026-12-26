//! The external and Planner menus use the same project facts.
use std::sync::Arc;
use std::time::Duration;

use axum::{body, http};
use serde_json::{Value, json};
use shadows_core::{AppCore, DesignAnchor, DesignOp, ProjectId, VisionField, WorkflowId, testing};
use tower::ServiceExt;

struct Fixture {
    _temp: tempfile::TempDir,
    db: std::path::PathBuf,
    root: std::path::PathBuf,
    core: Arc<AppCore>,
    project: ProjectId,
    external: String,
    planner: String,
    router: axum::Router,
}

impl Fixture {
    async fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("shadows.sqlite3");
        let root = temp.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let core = testing::app(path.clone()).await.unwrap();
        let project = core
            .project_lifecycle()
            .create(
                "create".into(),
                "demo",
                "Guide test",
                root.to_str().unwrap(),
            )
            .await
            .unwrap()
            .id;
        let thread = core
            .threads()
            .create("thread".into(), &project, "Planner", None, None)
            .await
            .unwrap();
        let storage = testing::Storage::open(&path).await.unwrap();
        let (_, planner) = shadows_core::Grants::issue_thread_grant_for_test(&storage, &thread.id)
            .await
            .unwrap();
        storage.close().await.unwrap();
        let external = core
            .grants()
            .issue_external("External".into(), None, vec![project.clone()])
            .await
            .unwrap()
            .token
            .unwrap();
        let router = shadows_mcp::service(core.clone());
        Self {
            _temp: temp,
            db: path,
            root,
            core,
            project,
            external,
            planner: planner.as_str().to_owned(),
            router,
        }
    }

    async fn tool(&self, bearer: &str, name: &str, arguments: Value) -> Value {
        let payload = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": name, "arguments": arguments},
        })
        .to_string();
        let request = http::Request::post("/mcp")
            .header(http::header::HOST, "127.0.0.1")
            .header(http::header::AUTHORIZATION, format!("Bearer {bearer}"))
            .header(http::header::CONTENT_TYPE, "application/json")
            .header(http::header::ACCEPT, "application/json, text/event-stream")
            .body(body::Body::from(payload))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = body::to_bytes(response.into_body(), 1_000_000)
            .await
            .unwrap();
        assert_eq!(
            status,
            http::StatusCode::OK,
            "{}",
            String::from_utf8_lossy(&body)
        );
        let message: Value = serde_json::from_slice(&body).unwrap();
        let result = &message["result"];
        assert_ne!(
            result.get("isError").and_then(Value::as_bool),
            Some(true),
            "{message}"
        );
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    async fn external_state(&self) -> Value {
        self.tool(
            &self.external,
            "project_state",
            json!({"project_id": self.project}),
        )
        .await
    }

    async fn edit_vision(&self) {
        let ops = [
            VisionField::Purpose,
            VisionField::Users,
            VisionField::Goals,
            VisionField::Boundaries,
            VisionField::TechnicalDirection,
        ]
        .into_iter()
        .map(|field| DesignOp::VisionItemAdd {
            field,
            text: "A small tool".into(),
        })
        .collect();
        self.core
            .plans()
            .edit_design("vision".into(), &self.project, 0, ops)
            .await
            .unwrap();
    }

    async fn close(&self) {
        self.core
            .shut_down(Duration::from_secs(5), std::future::pending())
            .await
            .unwrap();
    }

    async fn draft(&self) -> (Value, shadows_core::OutcomeId) {
        self.edit_vision().await;
        let part = self
            .core
            .design()
            .seed_roadmap_for_tests(&self.project)
            .await
            .unwrap();
        let outcome = self
            .core
            .design()
            .seed_delivery_outcome_for_tests(&self.project)
            .await
            .unwrap();
        let draft = self
            .tool(
                &self.external,
                "draft_start",
                json!({
                    "project_id": self.project, "command_id": "start-result",
                    "title": "A result", "goal": "Deliver a result", "parts": [part]
                }),
            )
            .await;
        (draft, outcome)
    }

    async fn link_outcome(&self, draft: &Value, outcome: shadows_core::OutcomeId) {
        let revision = self
            .core
            .design()
            .vision(&self.project)
            .await
            .unwrap()
            .revision;
        self.core
            .plans()
            .edit_design(
                "link-outcome".into(),
                &self.project,
                revision,
                vec![DesignOp::PlanLinkPut {
                    anchor: DesignAnchor::Outcome(outcome),
                    plan: serde_json::from_value(draft["plan_id"].clone()).unwrap(),
                }],
            )
            .await
            .unwrap();
    }

    async fn add_task(&self, draft: &Value) -> (WorkflowId, i64) {
        let edit = self
            .tool(
                &self.external,
                "plan_edit",
                json!({
                        "project_id": self.project, "command_id": "add-task",
                "workflow_id": draft["workflow_id"], "expected_revision": 0,
                        "ops": [{"op": "task_add", "task": {
                            "number": 1, "title": "Build", "goal": "A small working result",
                            "writes": ["seeded/**"], "reads": [],
                            "acceptance": [{"number": 1, "text": "It works"}]
                        }}],
                    }),
            )
            .await;
        (
            serde_json::from_value(draft["workflow_id"].clone()).unwrap(),
            edit["revision"].as_i64().unwrap(),
        )
    }

    async fn runnable(&self) -> WorkflowId {
        let (draft, outcome) = self.draft().await;
        let (workflow, revision) = self.add_task(&draft).await;
        self.link_outcome(&draft, outcome).await;
        self.core
            .plans()
            .approve("approve".into(), &workflow, revision)
            .await
            .unwrap();
        self.tool(
            &self.external,
            "project_git_init",
            json!({"project_id": self.project}),
        )
        .await;
        self.core
            .runs()
            .choose_executor_for_test(&workflow, 1, "claude-code", "fake-large", None)
            .await
            .unwrap();
        workflow
    }

    async fn external_grant(&self) -> shadows_core::Grant {
        let connection = self
            .core
            .grants()
            .authorize_external(&self.external)
            .await
            .unwrap()
            .unwrap();
        self.core
            .grants()
            .external_project(&connection.id, &self.project)
            .await
            .unwrap()
    }

    async fn insert_attempt(
        &self,
        storage: &testing::Storage,
        workflow: &WorkflowId,
        number: u32,
        state: &str,
        released: bool,
    ) -> String {
        let grant = self
            .core
            .grants()
            .authorize(&self.planner)
            .await
            .unwrap()
            .unwrap();
        let thread = grant.thread_id.unwrap();
        let id = format!("attempt-{number}");
        let time = "2026-11-28T10:00:00Z";
        let ended = (state != "running").then_some(time);
        sqlx::query(
            "INSERT INTO run_attempts (
               id, project_id, workflow_id, version, task, number, thread_id, model, state,
               commit_sha, report, reason, writes_json, started_at, ended_at, released_at,
               command_id, fingerprint, notice_sent_at, origin
             ) VALUES (?, ?, ?, 1, 1, ?, ?, 'fake-large', ?, ?, ?, ?, '[\"seeded/**\"]',
                       ?, ?, ?, ?, 'fixture', ?, ?)",
        )
        .bind(&id)
        .bind(self.project.as_str())
        .bind(workflow.as_str())
        .bind(number)
        .bind(thread.as_str())
        .bind(state)
        .bind((state == "committed").then_some("1111111111111111111111111111111111111111"))
        .bind((state == "committed").then_some("Built."))
        .bind((state == "failed").then_some("No work was committed."))
        .bind(time)
        .bind(ended)
        .bind(released.then_some(time))
        .bind(&id)
        .bind(ended)
        .bind(if number == 1 { "start" } else { "planner" })
        .execute(storage.reader())
        .await
        .unwrap();
        id
    }
}

fn has_step(state: &Value, tool: &str) -> bool {
    state["next"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["tool"] == tool)
}

fn person_page(state: &Value, page: &str) -> bool {
    state["next"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["by"] == "person" && entry["page"] == page)
}

#[tokio::test]
async fn next_leads_a_draft_to_approval() {
    let f = Fixture::new().await;
    let (draft, outcome) = f.draft().await;
    let empty = f.external_state().await;
    assert!(
        !step(&empty, "plan_edit")["needs"]["blockers"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let (workflow, revision) = f.add_task(&draft).await;
    let missing_outcome = f.external_state().await;
    assert!(person_page(&missing_outcome, "roadmap"));
    assert!(!has_step(&missing_outcome, "plan_edit"));
    assert!(!person_page(&missing_outcome, "plan"));
    f.link_outcome(&draft, outcome).await;
    let ready = f.external_state().await;
    assert!(person_page(&ready, "plan"));
    assert!(!person_page(&ready, "roadmap"));
    let part: shadows_core::PartId =
        serde_json::from_value(step(&ready, "draft_start")["needs"]["parts"][0]["part_id"].clone())
            .unwrap();
    let op = "c0000000-0000-4000-8000-000000000001";
    let agreement = f
        .core
        .design()
        .start_agreement(
            "draft-agreement".into(),
            &f.project,
            None,
            Some(shadows_core::AgreementContent {
                capability: "Deliver".into(),
                purpose: "Define the result".into(),
                behavior: String::new(),
                acceptance: vec!["The result is usable".into()],
                parties: vec![shadows_core::AgreementParty {
                    part_id: part.clone(),
                    role: shadows_core::AgreementRole::Provides,
                }],
                openapi: json!({
                    "openapi": "3.1.0", "info": {"title": "Result", "version": "1"},
                    "paths": {"/result": {"get": {"x-shadows-operation-id": op,
                        "responses": {"200": {"description": "OK"}}}}},
                }),
            }),
            None,
        )
        .await
        .unwrap();
    let storage = testing::Storage::open(&f.db).await.unwrap();
    sqlx::query(
        "INSERT INTO task_agreement_binding
         (workflow_id, project_id, task_id, agreement_id, agreement_version,
          part_id, role, operations_json)
         SELECT workflow_id, ?, id, ?, 1, ?, 'provides', ?
         FROM task WHERE workflow_id=?",
    )
    .bind(f.project.as_str())
    .bind(agreement.agreement_id.as_str())
    .bind(part.as_str())
    .bind(json!([op]).to_string())
    .bind(workflow.as_str())
    .execute(storage.reader())
    .await
    .unwrap();
    let blocked = f.external_state().await;
    assert!(!person_page(&blocked, "plan"));
    assert!(
        !step(&blocked, "plan_edit")["needs"]["bindings"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        f.core
            .plans()
            .approve("blocked".into(), &workflow, revision)
            .await
            .is_err()
    );
    storage.close().await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn next_leads_from_an_approved_plan_to_a_start() {
    let f = Fixture::new().await;
    let (draft, outcome) = f.draft().await;
    let (workflow, revision) = f.add_task(&draft).await;
    f.link_outcome(&draft, outcome).await;
    f.core
        .plans()
        .approve("approve".into(), &workflow, revision)
        .await
        .unwrap();
    assert!(has_step(&f.external_state().await, "project_git_init"));
    f.tool(
        &f.external,
        "project_git_init",
        json!({"project_id": f.project}),
    )
    .await;
    let unchosen = f.external_state().await;
    assert!(has_step(&unchosen, "executor_catalog"));
    assert_eq!(
        step(&unchosen, "task_executor_set")["needs"]["task_numbers"],
        json!([1])
    );
    f.core
        .runs()
        .choose_executor_for_test(&workflow, 1, "claude-code", "fake-large", None)
        .await
        .unwrap();
    let chosen = f.external_state().await;
    assert_eq!(
        step(&chosen, "task_start")["needs"]["workflow_id"],
        json!(workflow)
    );
    f.close().await;
}

#[tokio::test]
async fn next_leads_from_a_report_to_done() {
    let f = Fixture::new().await;
    let workflow = f.runnable().await;
    let storage = testing::Storage::open(&f.db).await.unwrap();
    let attempt = f
        .insert_attempt(&storage, &workflow, 1, "committed", false)
        .await;
    let author = f.external_grant().await;
    sqlx::query(
        "INSERT INTO run_author_report
         (report_id, kind, source_id, attempt_id, project_id, grant_id, workflow_id,
          task, body, created_at)
         VALUES ('ended:attempt-1', 'ended', ?, ?, ?, ?, ?, 1, 'Built.', '2026-11-28')",
    )
    .bind(&attempt)
    .bind(&attempt)
    .bind(f.project.as_str())
    .bind(author.id.as_str())
    .bind(workflow.as_str())
    .execute(storage.reader())
    .await
    .unwrap();
    assert!(has_step(&f.external_state().await, "task_wait"));
    let report = f
        .tool(
            &f.external,
            "task_wait",
            json!({"project_id": f.project, "seconds": 1}),
        )
        .await;
    assert_eq!(report["outcome"], "ended");
    f.tool(
        &f.external,
        "task_wait",
        json!({
            "project_id": f.project, "seconds": 1, "ack": [report["reports"][0]["report_id"]],
        }),
    )
    .await;
    let review = f.external_state().await;
    assert!(!has_step(&review, "task_wait"));
    for name in ["task_checks", "task_diff", "task_done", "task_amend"] {
        assert!(has_step(&review, name));
    }
    f.tool(
        &f.external,
        "task_done",
        json!({
            "project_id": f.project, "workflow_id": workflow, "task_number": 1, "done": true,
        }),
    )
    .await;
    assert!(!has_step(&f.external_state().await, "task_done"));
    storage.close().await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn next_waits_while_checks_run() {
    let f = Fixture::new().await;
    let workflow = f.runnable().await;
    let storage = testing::Storage::open(&f.db).await.unwrap();
    let attempt = f
        .insert_attempt(&storage, &workflow, 1, "committed", false)
        .await;
    sqlx::query("UPDATE run_attempts SET notice_sent_at=NULL WHERE id=?")
        .bind(attempt)
        .execute(storage.reader())
        .await
        .unwrap();
    let reporting = f.external_state().await;
    assert!(has_step(&reporting, "task_wait"));
    assert!(!has_step(&reporting, "task_checks"));
    assert!(!has_step(&reporting, "task_diff"));
    storage.close().await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn next_does_not_review_an_attempt_without_a_commit() {
    let f = Fixture::new().await;
    let workflow = f.runnable().await;
    let storage = testing::Storage::open(&f.db).await.unwrap();
    f.insert_attempt(&storage, &workflow, 1, "committed", true)
        .await;
    f.insert_attempt(&storage, &workflow, 2, "failed", true)
        .await;
    let failed = f.external_state().await;
    assert!(has_step(&failed, "task_runs"));
    assert!(has_step(&failed, "task_start"));
    for name in ["task_checks", "task_diff", "task_amend"] {
        assert!(!has_step(&failed, name));
    }
    std::fs::create_dir_all(f.root.join("seeded")).unwrap();
    std::fs::write(f.root.join("seeded/dirty.txt"), "uncommitted").unwrap();
    sqlx::query("UPDATE run_attempts SET released_at=NULL WHERE number=2")
        .execute(storage.reader())
        .await
        .unwrap();
    // Its files are still being set aside: the held scope is the reason, not the files.
    let dirty = f.external_state().await;
    assert!(has_step(&dirty, "task_runs"));
    assert!(!has_step(&dirty, "task_start"));
    assert!(
        dirty["next"]
            .as_array()
            .unwrap()
            .iter()
            .any(|step| step["what"]
                == "the task's last attempt is ending; its files are being put in order"),
        "{}",
        dirty["next"]
    );
    storage.close().await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn next_reviews_an_attempt_past_its_additions() {
    let f = Fixture::new().await;
    let workflow = f.runnable().await;
    let storage = testing::Storage::open(&f.db).await.unwrap();
    for number in 1..=3 {
        f.insert_attempt(&storage, &workflow, number, "committed", number != 3)
            .await;
    }
    assert!(has_step(&f.external_state().await, "task_amend"));
    sqlx::query("UPDATE run_attempts SET released_at=ended_at WHERE number=3")
        .execute(storage.reader())
        .await
        .unwrap();
    let fourth = f
        .insert_attempt(&storage, &workflow, 4, "committed", false)
        .await;
    let cap = f.external_state().await;
    assert!(!has_step(&cap, "task_amend"));
    assert!(!has_step(&cap, "task_start"));
    for name in ["task_checks", "task_diff", "task_done"] {
        assert!(has_step(&cap, name));
    }
    sqlx::query("UPDATE run_attempts SET released_at=ended_at WHERE id=?")
        .bind(fourth)
        .execute(storage.reader())
        .await
        .unwrap();
    let released = f.external_state().await;
    assert!(!has_step(&released, "task_amend"));
    for name in ["task_checks", "task_diff", "task_done", "task_start"] {
        assert!(has_step(&released, name));
    }
    storage.close().await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn next_keeps_the_task_that_unblocks() {
    let f = Fixture::new().await;
    let (draft, outcome) = f.draft().await;
    let mut ops = Vec::new();
    for number in 1..=12 {
        ops.push(shadows_core::PlanOp::TaskAdd {
            task: shadows_core::TaskContent {
                number,
                title: format!("Task {number}"),
                goal: "A usable result".into(),
                reads: vec![],
                writes: vec![format!("seeded/{number}/**")],
                acceptance: vec![shadows_core::AcceptanceItem {
                    number: 1,
                    text: "Works".into(),
                }],
                contract: None,
                phases: vec![],
            },
        });
        if number <= 10 {
            ops.push(shadows_core::PlanOp::LinkPut {
                link: shadows_core::Link {
                    task: number,
                    after: shadows_core::TaskParent::Local(11),
                    kind: shadows_core::LinkKind::Needs,
                    label: "Uses the result".into(),
                    waiting_items: vec![],
                },
            });
        }
    }
    let workflow: WorkflowId = serde_json::from_value(draft["workflow_id"].clone()).unwrap();
    let edit = f
        .tool(
            &f.external,
            "plan_edit",
            json!({
                "project_id": f.project, "command_id": "tasks", "workflow_id": workflow,
                "expected_revision": 0, "ops": ops,
            }),
        )
        .await;
    f.link_outcome(&draft, outcome).await;
    f.core
        .plans()
        .approve(
            "approve".into(),
            &workflow,
            edit["revision"].as_i64().unwrap(),
        )
        .await
        .unwrap();
    f.tool(
        &f.external,
        "project_git_init",
        json!({"project_id": f.project}),
    )
    .await;
    for task in [11, 12] {
        f.core
            .runs()
            .choose_executor_for_test(&workflow, task, "claude-code", "fake-large", None)
            .await
            .unwrap();
    }
    let state = f.external_state().await;
    assert_eq!(step(&state, "task_start")["needs"]["task_number"], 11);
    f.close().await;
}

#[tokio::test]
async fn next_names_who_hears_an_attempt() {
    let f = Fixture::new().await;
    let workflow = f.runnable().await;
    let storage = Arc::new(testing::Storage::open(&f.db).await.unwrap());
    f.insert_attempt(&storage, &workflow, 1, "running", false)
        .await;
    let author = f.external_state().await;
    assert!(has_step(&author, "task_wait"));
    let other = f
        .core
        .grants()
        .issue_external("Other".into(), None, vec![f.project.clone()])
        .await
        .unwrap()
        .token
        .unwrap();
    let other = f
        .tool(&other, "project_state", json!({"project_id": f.project}))
        .await;
    assert!(!has_step(&other, "task_wait"));
    assert!(
        other["next"]
            .as_array()
            .unwrap()
            .iter()
            .any(|step| step["what"] == "another author's attempt" && step["tool"].is_null())
    );
    storage.close().await.unwrap();
    f.close().await;

    let f = Fixture::new().await;
    let (draft, outcome) = f.draft().await;
    let (workflow, revision) = f.add_task(&draft).await;
    f.link_outcome(&draft, outcome).await;
    let storage = Arc::new(testing::Storage::open(&f.db).await.unwrap());
    let planner = f
        .core
        .grants()
        .authorize(&f.planner)
        .await
        .unwrap()
        .unwrap();
    let thread = planner.thread_id.unwrap();
    sqlx::query("UPDATE workflow SET written_by_grant=NULL, written_by_thread=? WHERE id=?")
        .bind(thread.as_str())
        .bind(workflow.as_str())
        .execute(storage.reader())
        .await
        .unwrap();
    f.core
        .plans()
        .approve("approve".into(), &workflow, revision)
        .await
        .unwrap();
    f.insert_attempt(&storage, &workflow, 1, "running", false)
        .await;
    let runtime = testing::Runtime::start(storage.clone()).await.unwrap();
    let settings = testing::turn::default_turn_settings();
    let prompt = "Review the plan";
    shadows_core::Turns::start_turn_for_test(
        &storage,
        &testing::turn::turn_command("test-turn", &thread, prompt, &settings),
        testing::turn::new_turn(&thread, &runtime, prompt, &settings),
    )
    .await
    .unwrap();
    let planner = f.tool(&f.planner, "project_state", json!({})).await;
    assert!(!has_step(&planner, "task_wait"));
    assert!(
        planner["next"]
            .as_array()
            .unwrap()
            .iter()
            .any(
                |step| step["what"] == "Shadows reports it in this conversation"
                    && step["tool"].is_null()
            )
    );
    storage.close().await.unwrap();
    f.close().await;
}

fn step<'a>(state: &'a Value, tool: &str) -> &'a Value {
    state["next"]
        .as_array()
        .expect("project_state has a next menu")
        .iter()
        .find(|entry| entry["tool"] == tool)
        .unwrap_or_else(|| panic!("{tool} missing from {}", state["next"]))
}

#[tokio::test]
async fn project_state_next() {
    let f = Fixture::new().await;
    let idea = f.external_state().await;
    assert_eq!(idea["stage"], "idea");
    let vision = step(&idea, "vision_propose");
    assert_eq!(vision["by"], "agent");
    assert_eq!(vision["needs"]["field"], "purpose");
    assert_eq!(
        f.tool(&f.planner, "project_state", json!({})).await["next"],
        idea["next"]
    );
    let web = f
        .core
        .project_state()
        .state_for(&f.project, None, None)
        .await
        .unwrap();
    assert!(serde_json::to_value(web).unwrap().get("next").is_none());

    f.edit_vision().await;
    let map = f.external_state().await;
    assert_eq!(map["stage"], "map");
    let shape = &step(&map, "map_propose")["needs"];
    assert_eq!(shape["action"], "first");
    let database = shape["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|kind| kind["kind"] == "database")
        .unwrap();
    assert_eq!(database["required"], true);
    assert!(
        database["layers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|layer| layer["id"] == "connection")
    );

    let parts: Vec<_> = ["backend", "database", "api"]
        .into_iter()
        .map(|kind| {
            let catalog = shape["kinds"]
                .as_array()
                .unwrap()
                .iter()
                .find(|part| part["kind"] == kind)
                .unwrap();
            let layers: Vec<_> = catalog["layers"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|entry| entry["required"] == true)
                .map(|entry| {
                    let id = entry["id"].as_str().unwrap();
                    json!({"layer": id, "place": format!("{kind}/{id}")})
                })
                .collect();
            json!({
                "key": kind,
                "content": {
                    "title": kind, "responsibility": "Implement the tool", "design": "",
                    "kind": kind, "folder": kind, "serves": ["G1"], "layers": layers,
                },
            })
        })
        .collect();
    let card = f
        .tool(
            &f.external,
            "map_propose",
            json!({
                "project_id": f.project, "command_id": "map", "action": "first", "parts": parts,
                "waivers": [{"part": "frontend", "reason": "Command line interface"}],
            }),
        )
        .await;
    let pending = f.external_state().await;
    assert!(pending["next"].as_array().unwrap().iter().any(|entry| {
        entry["by"] == "person"
            && entry["page"] == "map"
            && entry["needs"]["proposal_id"] == card["id"]
    }));
    f.core
        .design()
        .approve_map_proposal(
            "approve-map".into(),
            &f.project,
            card["id"].as_str().unwrap(),
        )
        .await
        .unwrap();

    let roadmap = f.external_state().await;
    let first = &step(&roadmap, "roadmap_propose")["needs"];
    let part = &first["parts"][0]["part_id"];
    assert!(part.is_string());
    let card = f
        .tool(
            &f.external,
            "roadmap_propose",
            json!({
                "project_id": f.project, "command_id": "roadmap", "action": "first",
                "outcomes": [{
                    "key": "result", "parts": [part],
                    "content": {"title": "Result", "intended_result": "It works", "acceptance": []},
                }],
            }),
        )
        .await;
    f.core
        .plans()
        .approve_roadmap_proposal(
            "approve-roadmap".into(),
            &f.project,
            card["id"].as_str().unwrap(),
        )
        .await
        .unwrap();

    let plans = f.external_state().await;
    assert_eq!(plans["stage"], "plans");
    let needs = &step(&plans, "draft_start")["needs"];
    assert_eq!(needs["outcomes"][0]["title"], "Result");
    assert_eq!(needs["parts"][0]["part_id"], *part);
    f.close().await;
}

/// The step in `state` whose needs name `proposal`.
fn proposal_step<'a>(state: &'a Value, proposal: &str) -> &'a Value {
    state["next"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["needs"]["proposal_id"] == proposal)
        .unwrap_or_else(|| panic!("{proposal} missing from {}", state["next"]))
}

fn add_purpose(command_id: &str) -> shadows_core::VisionPropose {
    shadows_core::VisionPropose {
        command_id: Some(command_id.into()),
        action: shadows_core::VisionAction::Add,
        field: Some(VisionField::Purpose),
        item_id: None,
        text: Some("Sell books".into()),
        replaces: None,
    }
}

#[tokio::test]
async fn an_external_agent_is_told_to_ask_then_approve_its_own_proposal() {
    let f = Fixture::new().await;
    let design = f.core.design();
    let own = design
        .propose_vision(&f.external_grant().await, add_purpose("own"))
        .await
        .unwrap();
    let issued = f
        .core
        .grants()
        .issue_external("Other".into(), None, vec![f.project.clone()])
        .await
        .unwrap();
    let other = f
        .core
        .grants()
        .external_project(&issued.connection.id, &f.project)
        .await
        .unwrap();
    let theirs = design
        .propose_vision(&other, add_purpose("theirs"))
        .await
        .unwrap();

    let state = f.external_state().await;
    let mine = proposal_step(&state, &own.id);
    assert_eq!(mine["tool"], "vision_approve", "{mine}");
    assert_eq!(mine["by"], "agent");
    assert_eq!(mine["what"], "ask the person, then approve on their Accept");
    let foreign = proposal_step(&state, &theirs.id);
    assert_eq!(foreign["by"], "person", "{foreign}");
    assert!(foreign["tool"].is_null());

    let planner = f.tool(&f.planner, "project_state", json!({})).await;
    for id in [&own.id, &theirs.id] {
        let entry = proposal_step(&planner, id);
        assert_eq!(entry["by"], "person", "{entry}");
        assert!(entry["tool"].is_null());
    }
    f.close().await;
}

#[tokio::test]
async fn a_first_map_with_a_waiver_is_left_to_the_person() {
    let f = Fixture::new().await;
    f.edit_vision().await;
    let part = |kind: &str| shadows_core::ProposedPart {
        key: kind.into(),
        parent_key: None,
        parent: None,
        content: shadows_core::PartContent {
            title: kind.into(),
            responsibility: format!("Own {kind}"),
            design: "Design".into(),
            kind: Some(kind.into()),
            folder: kind.into(),
            layers: shadows_core::Standards::base()
                .parts
                .iter()
                .find(|entry| entry.name == kind)
                .unwrap()
                .layers
                .iter()
                .filter(|layer| layer.required)
                .map(|layer| shadows_core::PartLayer {
                    layer: layer.id.clone(),
                    place: format!("{kind}/{}", layer.id),
                    not_used: None,
                })
                .collect(),
            serves: vec!["G1".into()],
            ..Default::default()
        },
    };
    let map = f
        .core
        .design()
        .propose_map(
            &f.external_grant().await,
            shadows_core::MapPropose {
                command_id: Some("map".into()),
                action: shadows_core::MapAction::First,
                parts: vec![part("backend"), part("database"), part("api")],
                part_id: None,
                waivers: vec![shadows_core::ProposedWaiver {
                    part: "frontend".into(),
                    reason: "Terminal tool".into(),
                }],
                replaces: None,
            },
        )
        .await
        .unwrap();
    let state = f.external_state().await;
    assert!(!has_step(&state, "map_approve"), "{}", state["next"]);
    let entry = proposal_step(&state, &map.id);
    assert_eq!(entry["by"], "person", "{entry}");
    assert_eq!(
        entry["what"],
        "approve the first map with its waivers (the person's button, on the Waiting page)"
    );

    let payload = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string();
    let request = http::Request::post("/mcp")
        .header(http::header::HOST, "127.0.0.1")
        .header(
            http::header::AUTHORIZATION,
            format!("Bearer {}", f.external),
        )
        .header(http::header::CONTENT_TYPE, "application/json")
        .header(http::header::ACCEPT, "application/json, text/event-stream")
        .body(body::Body::from(payload))
        .unwrap();
    let response = f.router.clone().oneshot(request).await.unwrap();
    let body = body::to_bytes(response.into_body(), 1_000_000)
        .await
        .unwrap();
    let list: Value = serde_json::from_slice(&body).unwrap();
    let map_propose = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "map_propose")
        .unwrap();
    assert!(
        map_propose["description"]
            .as_str()
            .unwrap()
            .contains("do not call `map_approve`"),
        "{map_propose}"
    );
    f.close().await;
}

#[tokio::test]
async fn a_waiting_confirmation_names_whom_it_waits_for() {
    let f = Fixture::new().await;
    let workflow = f.runnable().await;
    let storage = Arc::new(testing::Storage::open(&f.db).await.unwrap());
    let attempt = f
        .insert_attempt(&storage, &workflow, 1, "committed", false)
        .await;
    sqlx::query("UPDATE run_attempts SET notice_sent_at=NULL WHERE id=?")
        .bind(&attempt)
        .execute(storage.reader())
        .await
        .unwrap();
    // T1's saved context gains a check, so its confirmation has something to wait for.
    let (project, flow) = (f.project.clone(), workflow.clone());
    let (executor, busy) = storage
        .write_txn(move |conn| {
            Box::pin(async move {
                let thread = shadows_core::Threads::create_executor_in(
                    conn,
                    &project,
                    "T1".into(),
                    "claude-code",
                )
                .await?;
                let scope = testing::TaskScope {
                    workflow: flow.as_str().to_string(),
                    version: 1,
                    task: 1,
                };
                let (grant, _) =
                    shadows_core::Grants::issue_executor_grant_in(conn, &project, &thread, scope)
                        .await?;
                let busy = shadows_core::Threads::create_executor_in(
                    conn,
                    &project,
                    "T2".into(),
                    "claude-code",
                )
                .await?;
                Ok((grant, busy))
            })
        })
        .await
        .unwrap();
    let context = f
        .core
        .plans()
        .task_context(&executor, Some(&workflow), 1, None)
        .await
        .unwrap();
    let mut context = serde_json::to_value(&context).unwrap();
    context["task"]["contract"] = json!({
        "files": [{"path": "seeded/a.txt", "action": "create", "purpose": "The result"}],
        "checks": [{"id": "c1", "run": ["git", "--version"], "timeout_secs": 5}],
    });
    sqlx::query(
        "INSERT INTO run_attempt_context (attempt_id,context_json,captured_at) VALUES (?,?,?)",
    )
    .bind(&attempt)
    .bind(context.to_string())
    .bind("2026-11-28T10:00:00Z")
    .execute(storage.reader())
    .await
    .unwrap();
    // T2's executor is mid-turn on its own thread.
    sqlx::query(
        "INSERT INTO run_attempts (id, project_id, workflow_id, version, task, number, thread_id,
           model, state, writes_json, started_at, command_id, fingerprint)
         VALUES ('attempt-t2', ?, ?, 1, 2, 1, ?, 'fake-large', 'running', '[\"other/**\"]',
                 '2026-11-28T10:00:00Z', 'attempt-t2', 'fixture')",
    )
    .bind(f.project.as_str())
    .bind(workflow.as_str())
    .bind(busy.as_str())
    .execute(storage.reader())
    .await
    .unwrap();
    let runtime = testing::Runtime::start(storage.clone()).await.unwrap();
    let settings = shadows_agent::TurnSettings {
        model: "fake-large".into(),
        mode: "auto".into(),
        effort: None,
    };
    let turn = testing::turn::new_turn(&busy, &runtime, "working", &settings);
    let operation = shadows_core::Turns::start_turn_for_test(
        &storage,
        &testing::turn::turn_command("busy", &busy, "working", &settings),
        turn,
    )
    .await
    .unwrap()
    .operation_id;
    let runs = f.core.runs().clone();
    let id = shadows_core::AttemptId::from_recorded(attempt.clone());
    let confirming = tokio::spawn(async move { runs.confirm_for_test(&id).await });
    let mut what = String::new();
    for _ in 0..400 {
        let state = f.external_state().await;
        what = step(&state, "task_wait")["what"]
            .as_str()
            .unwrap()
            .to_string();
        if what.contains("T2's executor") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(
        what,
        "hear the attempt's report; Shadows checks it once T2's executor has finished"
    );
    shadows_core::Turns::mark_operation_failed_for_test(
        &storage,
        &operation,
        testing::FailureStage::Prepare,
        "fixture ended",
    )
    .await
    .unwrap();
    confirming.await.unwrap().unwrap();
    storage.close().await.unwrap();
    f.close().await;
}

#[tokio::test]
async fn the_executor_step_names_task_numbers() {
    let f = Fixture::new().await;
    let (draft, outcome) = f.draft().await;
    let (workflow, revision) = f.add_task(&draft).await;
    f.link_outcome(&draft, outcome).await;
    f.core
        .plans()
        .approve("approve".into(), &workflow, revision)
        .await
        .unwrap();
    f.tool(
        &f.external,
        "project_git_init",
        json!({"project_id": f.project}),
    )
    .await;
    let unchosen = f.external_state().await;
    let set = step(&unchosen, "task_executor_set");
    assert_eq!(set["needs"]["task_numbers"], json!([1]), "{set}");
    assert!(set["needs"].get("task_number").is_none(), "{set}");
    f.close().await;
}
