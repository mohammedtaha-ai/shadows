use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use serde_json::json;
use tower::ServiceExt;

use crate::app;
use crate::listening;
use crate::plan;

#[tokio::test]
async fn a_planner_offer_opens_one_fresh_child_with_the_selected_harness() {
    let server = listening::listening_app().await;
    let project = &server.app.project;
    let parent = &server.app.thread;
    let seed = server
        .app
        .core
        .design()
        .seed_elements_for_tests(project)
        .await
        .unwrap();
    let item = |id: &str| json!([{"id":id,"text":"Login","revision":1,"approved_from":null}]);
    let vision = json!({"purpose":item("p"),"users":item("u"),"goals":item("g"),
        "boundaries":item("b"),"technical_direction":item("t")});
    sqlx::query("UPDATE design_workspace SET vision_content=? WHERE project_id=?")
        .bind(vision.to_string())
        .bind(project.as_str())
        .execute(server.app.storage.reader())
        .await
        .unwrap();
    let turn = app::start_settled(&server.app, "hang").await;
    let planner = listening::thread_client(&server, parent).await;
    let screen = listening::ok(
        &planner,
        "design_element_put",
        json!({
            "command_id": "login-screen",
            "part_id": seed.frontend,
            "outcomes": [seed.outcome],
            "content": {"kind": "screen", "name": "Login", "purpose": "Sign in"}
        }),
    )
    .await;
    let workflow = plan::draft(&server.app).await.workflow_id;
    let screen_task = |s: &serde_json::Value| {
        let mut task = plan::task(1, "Build the React login Screen");
        task.reads.clear();
        task.writes = vec!["web/Login.tsx".into()];
        task.contract=Some(serde_json::from_value(json!({
        "files":[{"path":"web/Login.tsx","action":"create","purpose":"Render the login form"}],
        "elements":[{"id":s["id"],"revision":s["revision"],
                    "action":"create","file":"web/Login.tsx"}],
        "steps":["Render the login form."]
      })).unwrap());
        task
    };
    plan::edit(
        &server.app,
        &workflow,
        0,
        &[shadows_core::PlanOp::TaskAdd {
            task: screen_task(&screen),
        }],
    )
    .await;
    let targets_url = format!("/api/projects/{project}/design-targets");
    let (_, page) = app::call(&server.app, "GET", &targets_url, None).await;
    assert_eq!(page["items"][0]["screen"]["id"], screen["id"]);
    let (invalid, _) = app::call(
        &server.app,
        "GET",
        &format!("{targets_url}?version=1"),
        None,
    )
    .await;
    assert_eq!(invalid, 422);
    assert_eq!(page["items"][0]["eligible"], true, "{page}");
    for screens in [
        json!([{"id":screen["id"],"revision":screen["revision"],
                "task":{"workflow_id":"wrong","version":1,"task":1}}]),
        json!([screen, screen]),
    ] {
        assert!(
            listening::call(
                &planner,
                "design_session_offer",
                json!({"command_id":app::fresh_command(),"screens":screens})
            )
            .await
            .0
        );
    }

    let binding = json!({"workflow_id":workflow,"version":1,"task":1});
    let offer = listening::ok(
        &planner,
        "design_session_offer",
        json!({
            "command_id": "design-login",
            "screens": [{"id": screen["id"], "revision": screen["revision"],"task":binding}]
        }),
    )
    .await;
    assert_eq!(offer["screens"][0]["task"], binding);
    assert_eq!(offer["parent_thread_id"], parent.as_str());
    let uri = format!("/api/projects/{project}/threads/{parent}/design-sessions");

    let (_, catalog) = app::call(
        &server.app,
        "GET",
        &format!(
            "/api/projects/{project}/conversation-roles?offer_id={}",
            offer["offer_id"].as_str().unwrap()
        ),
        None,
    )
    .await;
    let choices = catalog["roles"][1]["harnesses"].as_array().unwrap();
    assert!(
        choices
            .iter()
            .any(|h| h["entry_mode"] == "linked" && h["available"] == true)
    );
    assert!(
        choices
            .iter()
            .any(|h| h["entry_mode"] == "standalone" && h["available"] == true)
    );
    let (status, child) = app::post(
        &server.app,
        &uri,
        json!({"command_id":"start","offer_id":offer["offer_id"],"designer_harness":"claude-code"}),
    )
    .await;
    assert_eq!(status, 200, "{child}");
    assert_eq!(child["design_parent_thread_id"], parent.as_str());
    assert_eq!(child["agent_role"], "ui_ux");
    assert_eq!(child["design_origin"], "linked");
    assert_eq!(child["targets"][0]["screen"]["id"], screen["id"]);
    assert_eq!(child["harness"], "claude-code");
    assert_ne!(child["id"], parent.as_str());
    let entries = format!("/api/threads/{}/entries", child["id"].as_str().unwrap());
    let (status, history) = app::call(&server.app, "GET", &entries, None).await;
    assert_eq!(status, 200);
    assert_eq!(history, json!([]));
    let (status, again) = app::post(
        &server.app,
        &uri,
        json!({"command_id":"reopen","offer_id":offer["offer_id"],
                "designer_harness":"claude-code"}),
    )
    .await;
    assert_eq!(status, 200, "{again}");
    assert_eq!(again["id"], child["id"]);
    let (_, threads) = app::call(
        &server.app,
        "GET",
        &format!("/api/projects/{project}/threads"),
        None,
    )
    .await;
    assert_eq!(threads.as_array().unwrap().len(), 2);
    let child_id = shadows_core::ThreadId::from_recorded(child["id"].as_str().unwrap().into());
    let child_mcp = listening::thread_client(&server, &child_id).await;
    let inventory = child_mcp.list_all_tools().await.unwrap();
    assert!(
        inventory
            .iter()
            .any(|tool| tool.name == "design_session_report")
    );
    assert!(inventory.iter().all(|tool| tool.name != "plan_edit"));
    let mut listed: Vec<_> = inventory.iter().map(|x| x.name.as_ref()).collect();
    let mut expected =
        shadows_core::Grants::designer_tools(shadows_core::DesignOrigin::Linked).to_vec();
    listed.sort_unstable();
    expected.sort_unstable();
    assert_eq!(listed, expected);
    let dir = std::path::PathBuf::from(
        server
            .app
            .core
            .projects()
            .get(project)
            .await
            .unwrap()
            .directory
            .unwrap(),
    );
    std::fs::write(dir.join("neighbor.any"), "theme: teal\nback: /routers").unwrap();
    let read_neighbor = json!({"file":"neighbor.any","start_line":1,"line_count":2});
    let neighbor = listening::ok(&child_mcp, "code_read", read_neighbor.clone()).await;
    assert_eq!(neighbor["text"], "theme: teal\nback: /routers");
    assert!(
        listening::call(
            &child_mcp,
            "code_lsp",
            json!({"operation":"workspaceSymbol","project":"foreign","query":"theme"})
        )
        .await
        .0
    );
    // An accepted decision reaches the designer's context; one still proposed does not.
    for (command, title) in [("decide-phone", "Phone numbers"), ("decide-later", "Later")] {
        listening::ok(
            &planner,
            "decision_propose",
            json!({"command_id":command,"title":title,"decision":"9 to 15 digits.",
                   "rationale":"Any country.","source":""}),
        )
        .await;
    }
    let (status, accepted) = app::post(
        &server.app,
        &format!("/api/projects/{project}/decisions/D1/accept"),
        json!({"command_id":"accept-phone","version":1}),
    )
    .await;
    assert_eq!(status, 200, "{accepted}");
    let catalog = listening::ok(&child_mcp, "design_screens", json!({})).await;
    assert_eq!(catalog["items"][0]["selected"], true);
    let context = listening::ok(
        &child_mcp,
        "design_screen_context",
        json!({"screen":child["targets"][0]["screen"]}),
    )
    .await;
    assert!(!context["requirements"].as_array().unwrap().is_empty());
    assert!(context["source"].is_array());
    assert_eq!(
        context["decisions"],
        json!([{"id":"D1","version":1,"title":"Phone numbers","decision":"9 to 15 digits."}])
    );
    assert_eq!(context["approved_mockups"], json!([]));
    assert!(
        child_mcp
            .call_tool(rmcp::model::CallToolRequestParams::new("plan_edit"))
            .await
            .unwrap_err()
            .to_string()
            .contains("tool not found")
    );

    let follow_up = json!({
        "command_id": "clarify-copy", "child_thread_id": child_id, "message": "Use the short label."
    });
    let message = listening::ok(&planner, "design_session_follow_up", follow_up.clone()).await;
    assert_eq!(
        listening::ok(&planner, "design_session_follow_up", follow_up).await,
        message
    );
    assert_eq!(message["author"]["id"], parent.as_str());
    let entries = listening::ok(
        &planner,
        "design_session_transcript",
        json!({"child_thread_id": child_id, "limit": 10}),
    )
    .await;
    assert_eq!(entries, json!([message]));
    let report = listening::ok(
        &child_mcp,
        "design_session_report",
        json!({
            "command_id": "report", "source_ordinal": 1, "message": "Updated the label."
        }),
    )
    .await;
    assert_eq!(report["card"]["source_entry_id"], message["id"]);
    assert_eq!(report["author"]["id"], child_id.as_str());
    let targets = listening::ok(&child_mcp, "mockup_targets", json!({})).await;
    assert_eq!(targets[0]["id"], screen["id"]);
    assert_eq!(targets[0]["expected_revision"], 0);
    // The pages come from a folder the designer built in, with their readable source.
    let workspace = server
        .app
        .core
        .design()
        .design_workspace(project, &child_id)
        .unwrap();
    std::fs::create_dir_all(workspace.join("login/dist/node_modules")).unwrap();
    std::fs::create_dir_all(workspace.join("login/src")).unwrap();
    for (path, content) in [
        ("dist/index.html", "<main><h1>Login</h1></main>"),
        (
            "dist/add-error.html",
            "<button data-screen=E99>Try</button><script src='app.js'></script>",
        ),
        (
            "dist/app.js",
            "document.querySelector('button').onclick = () => false",
        ),
        ("dist/node_modules/big.js", "never saved"),
        ("src/Login.dart", "class Login {}"),
    ] {
        std::fs::write(workspace.join("login").join(path), content).unwrap();
    }
    // An edit of another task moves the draft on; it is no reason to refuse a design.
    let mut other = plan::task(2, "Write the release notes");
    other.reads.clear();
    other.writes = vec!["NOTES.md".into()];
    let edited = [shadows_core::PlanOp::TaskAdd { task: other }];
    plan::edit(&server.app, &workflow, 1, &edited).await;
    let mut input = json!({
        "command_id":"save-login",
        "mockups":[{
            "screen":screen["id"], "folder":"login/dist", "source":"login/src",
            "summary":{"purpose":"Sign in","components":["Button"]}
        }],
    });
    let mut outside = input.clone();
    outside["mockups"][0]["folder"] = "../..".into();
    assert!(listening::call(&child_mcp, "mockup_save", outside).await.0);
    let first = listening::ok(&child_mcp, "mockup_save", input.clone()).await[0].clone();
    assert_eq!(first["revision"], 1);
    assert_eq!(first["files"], 4, "{first}");
    assert!(first["warnings"].to_string().contains("E99"), "{first}");
    let mut again = input.clone();
    again["command_id"] = "save-same-login".into();
    let again = listening::ok(&child_mcp, "mockup_save", again).await;
    assert_eq!(again[0]["unchanged"], true);
    assert_eq!(again[0]["revision"], 1);
    let updated = listening::ok(&child_mcp, "mockup_targets", json!({})).await;
    assert_eq!(updated[0]["expected_revision"], 1);
    let id = first["mockup_id"].as_str().unwrap();
    let list = format!("/api/projects/{project}/mockups");
    let (_, listed) = app::call(&server.app, "GET", &list, None).await;
    assert_eq!(listed["items"].as_array().unwrap().len(), 1);
    assert_eq!(listed["items"][0]["screen_name"], "Login");
    let designer_list = listening::ok(&child_mcp, "mockup_list", json!({})).await;
    assert_eq!(designer_list[0]["draft"]["summary"]["purpose"], "Sign in");
    assert_eq!(
        designer_list[0]["draft"]["summary"]["pages"][1]["text"],
        "Login"
    );
    let (status, approved) = app::post(
        &server.app,
        &format!("{list}/{id}/revisions/1/approve"),
        json!({"command_id":"approve-login","expected_screen_revision":screen["revision"]}),
    )
    .await;
    assert_eq!(status, 200, "{approved}");
    assert!(approved["approved_at"].is_string());
    assert_eq!(
        listening::ok(&child_mcp, "mockup_save", input.clone()).await[0],
        first
    );
    let (_, child_entries) = app::call(
        &server.app,
        "GET",
        &format!("/api/threads/{child_id}/entries"),
        None,
    )
    .await;
    let cards = child_entries
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["kind"] == "MockupSaved")
        .collect::<Vec<_>>();
    assert_eq!(cards.len(), 1, "{child_entries}");
    assert_eq!(
        cards[0]["card"],
        json!({"mockup_id":id,"revision":1,"screen_id":screen["id"]})
    );

    let handoff = format!("{list}/{id}/revisions/1/handoff");
    let reference = json!({
        "command_id":"deliver",
        "destination":{"kind":"new","harness":"claude-code"},
        "note":"Match login"
    });
    let (status, delivered) = app::post(&server.app, &handoff, reference.clone()).await;
    assert_eq!(status, 200, "{delivered}");
    assert_eq!(
        app::post(&server.app, &handoff, reference).await.1,
        delivered
    );
    assert!(delivered["ask"].is_null());
    let new_id = delivered["thread_id"].as_str().unwrap();
    let (_, entries) = app::call(
        &server.app,
        "GET",
        &format!("/api/threads/{new_id}/entries"),
        None,
    )
    .await;
    assert_eq!(entries.as_array().unwrap().len(), 1);
    assert_eq!(entries[0]["kind"], "DesignHandoff");
    assert_eq!(entries[0]["card"]["revision"], 1);
    assert_eq!(entries[0]["card"]["source_thread_id"], child["id"]);
    assert_eq!(
        entries[0]["card"]["design"]["summary"]["components"],
        json!(["Button"])
    );
    let another = json!({
        "command_id":"more",
        "destination":{"kind":"existing","thread_id":new_id},
        "note":"Also review links"
    });
    assert_eq!(app::post(&server.app, &handoff, another).await.0, 200);
    for (text, expected) in [("/help", 0), ("review cards", 2), ("review again", 0)] {
        let op = app::start_on(&server.app, new_id, text, app::default_settings()).await;
        app::wait_terminal(&server.app, &op).await;
        let record = server.app.sessions.context_record(&op).await.unwrap();
        let count = record.map_or(0, |(c, heard)| {
            assert!(heard);
            c.sources
                .iter()
                .filter(|s| s.kind == "design_handoff")
                .count()
        });
        assert_eq!(count, expected, "{text}");
    }
    let mut q = app::default_settings();
    q["text"] = "Review the approved login".into();
    let ask = json!({
        "command_id":"ask",
        "destination":{"kind":"existing","thread_id":parent},
        "action":"ask","question":q
    });
    let (status, requested) = app::post(&server.app, &handoff, ask.clone()).await;
    assert_eq!(status, 200, "{requested}");
    assert_eq!(
        app::post(&server.app, &handoff, ask.clone()).await.1,
        requested
    );
    let mut idle = ask.clone();
    idle["destination"]["thread_id"] = new_id.into();
    idle["command_id"] = "ask-idle".into();
    let (status, idle) = app::post(&server.app, &handoff, idle).await;
    assert_eq!(status, 200, "{idle}");
    let idle_url = format!("/api/threads/{new_id}/queue");
    let (_, started) = app::post(&server.app, &idle_url, idle["ask"].clone()).await;
    assert_eq!(started["status"], "started", "{started}");
    assert_eq!(
        app::post(&server.app, &idle_url, idle["ask"].clone())
            .await
            .1,
        started
    );
    assert_ne!(
        app::post(&server.app, &idle_url, requested["ask"].clone())
            .await
            .0,
        202
    );
    let mut invalid = ask;
    invalid["question"]["text"] = "different".into();
    assert_eq!(
        app::post(&server.app, &handoff, invalid.clone()).await.0,
        409
    );
    invalid["command_id"] = "bad-mode".into();
    invalid["question"]["mode"] = "bad".into();
    assert_ne!(app::post(&server.app, &handoff, invalid).await.0, 200);
    let ask_body = requested["ask"].clone();
    assert!(ask_body["prompt"].as_str().unwrap().contains(id));
    let queue = format!("/api/threads/{parent}/queue");
    let (_, queued) = app::post(&server.app, &queue, ask_body.clone()).await;
    assert_eq!(queued["status"], "waiting", "{queued}");
    assert_eq!(app::post(&server.app, &queue, ask_body).await.1, queued);
    input = json!({"command_id":"save-login-2", "mockups":[{
        "screen":screen["id"], "update":true,
        "files":[{"path":"index.html","content":"<main><h1>Sign in</h1>\n</main>"}]
    }]});
    let second = listening::ok(&child_mcp, "mockup_save", input).await;
    assert_eq!(second[0]["revision"], 2);
    assert_eq!(second[0]["files"], 4, "the rest of the revision stays");
    let line = listening::ok(
        &child_mcp,
        "mockup_file",
        json!({"mockup_id":id,"revision":2,"path":"index.html","from_line":2,"to_line":2}),
    )
    .await;
    assert_eq!(line["content"], "</main>");
    assert_eq!(line["total_lines"], 2);
    let file = listening::ok(
        &planner,
        "mockup_file",
        json!({
            "mockup_id":id, "revision":1, "path":"index.html"
        }),
    )
    .await;
    assert_eq!(file["content"], "<main><h1>Login</h1></main>");
    let (_, shutdown) = tokio::sync::watch::channel(false);
    let origin = "http://localhost:5173";
    let router = shadows::cli::router(shadows_http::AppState {
        core: server.app.core.clone(),
        allowed_origins: vec![origin.into()],
        shutdown,
    });
    // A sandboxed page asks for its own files as a page of another site would.
    let ask = |path: String| {
        let request = Request::builder()
            .uri(path)
            .header(header::HOST, "127.0.0.1:4317")
            .header(header::ORIGIN, "null")
            .header("sec-fetch-site", "cross-site")
            .body(Body::empty())
            .unwrap();
        router.clone().oneshot(request)
    };
    let preview = ask(format!("/mockup/{project}/{id}/1/index.html"))
        .await
        .unwrap();
    assert_eq!(preview.status(), StatusCode::OK);
    let policy = preview.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_owned();
    assert!(policy.starts_with("sandbox allow-scripts allow-forms; default-src 'none';"));
    assert!(!policy.contains("allow-same-origin") && !policy.contains("'self'"));
    assert!(policy.contains(&format!(
        "connect-src http://127.0.0.1:4317/mockup/{project}/{id}/1/ "
    )));
    let bytes = to_bytes(preview.into_body(), 16 * 1024).await.unwrap();
    let document = std::str::from_utf8(&bytes).unwrap();
    assert!(document.starts_with("<!doctype html><script>"));
    assert!(document.ends_with("<main><h1>Login</h1></main>"));
    for (path, status) in [
        (format!("/mockup/{project}/{id}/1/app.js"), StatusCode::OK),
        (
            format!("/mockup/{project}/{id}/1/..%2Findex.html"),
            StatusCode::NOT_FOUND,
        ),
        (list.clone(), StatusCode::FORBIDDEN),
    ] {
        assert_eq!(ask(path.clone()).await.unwrap().status(), status, "{path}");
    }
    verify_task_mockup(&server, id, &screen, workflow).await;
    app::start_and_finish_on(
        &server.app,
        child_id.as_str(),
        "report",
        app::default_settings(),
    )
    .await;
    let response = app::last_agent_entry_on(&server.app, child_id.as_str()).await;
    let setup: serde_json::Value = serde_json::from_str(&response.body).unwrap();
    let prompt = setup["append"].as_str().unwrap();
    assert!(prompt.contains("## Shadows standards (structure "));
    assert!(prompt.contains("Arabic RTL and English LTR"));
    app::start_and_finish_on(
        &server.app,
        child_id.as_str(),
        "Change the login heading",
        app::default_settings(),
    )
    .await;
    let direct = listening::ok(
        &child_mcp,
        "design_session_transcript",
        json!({"child_thread_id": child_id}),
    )
    .await;
    let source = direct
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["body"] == "Change the login heading")
        .expect("direct designer message is readable");
    let direct_report = listening::ok(
        &child_mcp,
        "design_session_report",
        json!({
            "command_id":"report-direct", "source_ordinal":source["ordinal"],
            "message":"Changed the heading."
        }),
    )
    .await;
    assert_eq!(direct_report["card"]["source_entry_id"], source["id"]);

    let (_, approved_targets) = app::call(&server.app, "GET", &targets_url, None).await;
    assert_eq!(
        approved_targets["items"][0]["eligible"], true,
        "{approved_targets}"
    );
    let create_url = format!("/api/projects/{project}/threads");
    let direct_body = json!({
        "command_id":"direct","title":"Independent","harness":"claude-code",
        "agent_role":"ui_ux",
        "targets":[{"screen":{"id":screen["id"],"revision":screen["revision"]}}]
    });
    let (status, direct) = app::post(&server.app, &create_url, direct_body.clone()).await;
    assert_eq!(status, 200, "{direct}");
    assert_eq!(direct["design_origin"], "standalone");
    assert!(direct["design_parent_thread_id"].is_null());
    assert_eq!(
        app::post(&server.app, &create_url, direct_body.clone())
            .await
            .1["id"],
        direct["id"]
    );
    let direct_id = shadows_core::ThreadId::from_recorded(direct["id"].as_str().unwrap().into());
    let independent = listening::thread_client(&server, &direct_id).await;
    let tools = independent.list_all_tools().await.unwrap();
    assert!(
        tools
            .iter()
            .all(|tool| tool.name != "design_session_report" && tool.name != "plan_edit")
    );
    assert_eq!(
        listening::ok(&independent, "mockup_targets", json!({})).await[0]["expected_revision"],
        2
    );

    assert_eq!(
        listening::ok(&independent, "code_read", read_neighbor).await,
        neighbor
    );
    let design_page = listening::ok(&independent, "design_screens", json!({})).await;
    assert_eq!(design_page["items"][0]["selected"], true);
    let set_url = format!("/api/threads/{direct_id}/design-targets");
    let clear = json!({"command_id":"empty","expected_scope_revision":1,"targets":[]});
    let (status, cleared) = app::call(&server.app, "PUT", &set_url, Some(clear.clone())).await;
    assert_eq!(status, 200, "{cleared}");
    assert_eq!(cleared["scope_revision"], 2);
    assert_eq!(
        listening::ok(&independent, "mockup_targets", json!({})).await,
        json!([])
    );
    let suggest = json!({
        "command_id":"suggest-login","candidates":direct_body["targets"],
        "reason":"Match the sign-in flow"
    });
    let proposal = listening::ok(&independent, "design_target_suggest", suggest.clone()).await;
    assert_eq!(
        proposal,
        listening::ok(&independent, "design_target_suggest", suggest.clone()).await
    );
    assert_eq!(
        listening::ok(&independent, "mockup_targets", json!({})).await,
        json!([])
    );
    let mut second = suggest.clone();
    second["command_id"] = "skip-login".into();
    let skip = listening::ok(&independent, "design_target_suggest", second).await;
    let dismiss = format!(
        "/api/threads/{direct_id}/design-target-suggestions/{}/dismiss",
        skip["entry_id"].as_str().unwrap()
    );
    for _ in 0..2 {
        let (status, card) = app::post(&server.app, &dismiss, json!({"command_id":"skip"})).await;
        assert_eq!(status, 200, "{card}");
        assert_eq!(card["status"], "dismissed");
    }
    assert_eq!(
        app::post(&server.app, &dismiss, json!({"command_id":"skip-again"}))
            .await
            .0,
        404
    );
    let mut choose = json!({
        "command_id":"choose","expected_scope_revision":2,
        "targets":direct_body["targets"],"suggestion_entry_id":proposal["entry_id"]
    });
    let (status, chosen) = app::call(&server.app, "PUT", &set_url, Some(choose.clone())).await;
    assert_eq!(status, 200, "{chosen}");
    assert_eq!(chosen["scope_revision"], 3);
    assert_eq!(chosen["id"], direct["id"]);
    assert_eq!(
        listening::ok(&independent, "mockup_targets", json!({})).await[0]["expected_revision"],
        2
    );
    choose["command_id"] = "stale".into();
    assert_eq!(
        app::call(&server.app, "PUT", &set_url, Some(choose))
            .await
            .0,
        409
    );
    assert_eq!(
        app::call(&server.app, "PUT", &set_url, Some(clear)).await.1["scope_revision"],
        3
    );
    assert_ne!(
        app::call(
            &server.app,
            "PUT",
            &format!("/api/threads/{child_id}/design-targets"),
            Some(json!({"command_id":"bad","expected_scope_revision":1,"targets":[]}))
        )
        .await
        .0,
        200
    );
    independent.cancel().await.unwrap();
    let revised = listening::ok(
        &planner,
        "design_element_put",
        json!({
            "command_id":"revise-login", "id":screen["id"], "expected_revision":screen["revision"],
            "part_id":seed.frontend, "outcomes":[seed.outcome],
            "content":{"kind":"screen","name":"Login","purpose":"Sign in with email"}
        }),
    )
    .await;
    let (_, page) = app::call(&server.app, "GET", &targets_url, None).await;
    assert_eq!(page["items"][0]["eligible"], true);
    let target = json!({"id":revised["id"], "revision":revised["revision"]});
    assert_ne!(target["revision"], screen["revision"]);
    let second_draft = plan::draft_on(&server.app, parent, "second-draft").await;
    plan::edit(
        &server.app,
        &second_draft.workflow_id,
        0,
        &[shadows_core::PlanOp::TaskUpdate {
            task: screen_task(&revised),
        }],
    )
    .await;
    let mut next_target = target.clone();
    next_target["task"] = json!({"workflow_id":second_draft.workflow_id,"version":2,"task":1});
    let next_offer = listening::ok(
        &planner,
        "design_session_offer",
        json!({
            "command_id":"offer-revised-login", "screens":[next_target]
        }),
    )
    .await;
    let (status, next) = app::post(
        &server.app,
        &uri,
        json!({
            "command_id":"start-revised-login","offer_id":next_offer["offer_id"],
            "designer_harness":"claude-code"
        }),
    )
    .await;
    assert_eq!(status, 200, "{next}");
    let next_id = shadows_core::ThreadId::from_recorded(next["id"].as_str().unwrap().into());
    let designer = listening::thread_client(&server, &next_id).await;
    let targets = listening::ok(&designer, "mockup_targets", json!({})).await;
    assert_eq!(targets[0]["expected_revision"], 2);
    // The revised screen's designer reads the earlier approved mockup, never the
    // unapproved revision saved after it.
    let seen = listening::ok(&designer, "mockup_list", json!({})).await;
    assert_eq!(seen.as_array().unwrap().len(), 1, "{seen}");
    assert_eq!(seen[0]["approved"]["revision"], 1);
    assert!(seen[0]["draft"].is_null());
    let earlier = listening::ok(
        &designer,
        "mockup_file",
        json!({"mockup_id":id,"revision":1,"path":"index.html"}),
    )
    .await;
    assert!(earlier["content"].is_string(), "{earlier}");
    assert!(
        listening::call(
            &designer,
            "mockup_file",
            json!({"mockup_id":id,"revision":2,"path":"index.html"}),
        )
        .await
        .0,
        "an unapproved revision outside its offer stays hidden"
    );
    // Another conversation's design is written over only when its revision is named.
    let mut over = json!({"command_id":"save-revised-login", "mockups":[{
        "screen":target["id"], "files":[{"path":"index.html","content":"<main>Email login</main>"}]
    }]});
    assert!(
        listening::call(&designer, "mockup_save", over.clone())
            .await
            .0
    );
    over["mockups"][0]["expected_revision"] = targets[0]["expected_revision"].clone();
    let third = listening::ok(&designer, "mockup_save", over).await;
    assert_eq!(third[0]["revision"], 3);
    assert_eq!(third[0]["mockup_id"], id);
    designer.cancel().await.unwrap();

    server
        .app
        .core
        .harness()
        .close_session(&child_id)
        .await
        .unwrap();
    child_mcp.cancel().await.unwrap();

    server.app.core.turns().stop(&turn).await.unwrap();
    planner.cancel().await.unwrap();
    app::shut_down_app(server.app).await;
}

async fn verify_task_mockup(
    server: &listening::Listening,
    mockup: &str,
    screen: &serde_json::Value,
    workflow: shadows_core::WorkflowId,
) {
    let app = &server.app;

    let mut task = plan::task(1, "Build the React login Screen");
    task.reads.clear();
    task.writes = vec!["web/Login.tsx".into()];
    let contract = |revision| {
        serde_json::from_value(json!({
        "files":[{"path":"web/Login.tsx","action":"create","purpose":"Render the login form"}],
        "elements":[{"id":screen["id"],"revision":screen["revision"],
                    "action":"create","file":"web/Login.tsx"}],
        "mockups":[{"mockup_id":mockup,"revision":revision,
            "screen_id":screen["id"],"screen_revision":screen["revision"]}],
        "steps":
            ["Use the shared form fields; keep the heading and spacing from the approved design."],
    })).unwrap()
    };
    task.contract = Some(contract(2));
    let draft = [shadows_core::PlanOp::TaskUpdate { task: task.clone() }];
    let writer = shadows_core::Writer::Person;
    let refusal = app
        .core
        .plans()
        .edit_plan_for_test(
            &plan::edit_ctx(&writer, &workflow, 2, &draft),
            &writer,
            None,
            &workflow,
            2,
            &draft,
        )
        .await
        .unwrap_err();
    assert!(refusal.to_string().contains("approved mockup"), "{refusal}");

    task.contract = Some(contract(1));
    let next = plan::edit(
        app,
        &workflow,
        2,
        &[shadows_core::PlanOp::TaskUpdate { task }],
    )
    .await;
    app.core
        .plans()
        .approve_plan_for_test(
            &app::ctx("approve-mockup-plan", "PlanApprove"),
            &workflow,
            next,
        )
        .await
        .unwrap();
    let project = app.project.clone();
    let (token, context) = app
        .storage
        .write_txn_as::<_, _, shadows_core::PlansError>(move |tx| {
            Box::pin(async move {
                use shadows_core::{Grants, Plans, Threads, testing::TaskScope};
                let context = Plans::task_context_in(tx, &project, &workflow, 1, None).await?;
                let executor =
                    Threads::create_executor_in(tx, &project, "Test task".into(), "claude-code")
                        .await?;
                sqlx::query(
                    "INSERT INTO run_attempts
                 (id,project_id,workflow_id,version,task,number,thread_id,
                  model,state,writes_json,started_at,command_id,fingerprint)
                 VALUES ('mockup-attempt',?,?,1,1,1,?,'fake-large','running','[]',
                         '2026-12-11T00:00:00Z','start-mockup','fixture')",
                )
                .bind(project.as_str())
                .bind(workflow.as_str())
                .bind(executor.as_str())
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "INSERT INTO run_attempt_context(attempt_id,context_json,captured_at)
                 VALUES ('mockup-attempt',?,'2026-12-11T00:00:00Z')",
                )
                .bind(serde_json::to_string(&context).unwrap())
                .execute(&mut *tx)
                .await?;
                let (_, token) = Grants::issue_executor_grant_in(
                    tx,
                    &project,
                    &executor,
                    TaskScope {
                        workflow: workflow.to_string(),
                        version: 1,
                        task: 1,
                    },
                )
                .await?;
                Ok((token, context))
            })
        })
        .await
        .unwrap();
    assert_eq!(context.mockup_revisions[0].revision, 1);
    let executor = listening::mcp_client(&server.base, token.as_str()).await;
    let file = listening::ok(
        &executor,
        "task_mockup_file",
        json!({
            "mockup_id":mockup,"revision":1,"path":"index.html",
        }),
    )
    .await;
    assert_eq!(file["content"], "<main><h1>Login</h1></main>");
    let source = listening::ok(
        &executor,
        "task_mockup_file",
        json!({
            "mockup_id":mockup,"revision":1,"path":"source/Login.dart"
        }),
    )
    .await;
    assert_eq!(source["content"], "class Login {}");
    assert_eq!(source["encoding"], "utf8");
    for (revision, path) in [(2, "index.html"), (1, "../index.html")] {
        assert!(
            listening::call(
                &executor,
                "task_mockup_file",
                json!({
                    "mockup_id":mockup,"revision":revision,"path":path,
                })
            )
            .await
            .0
        );
    }
    executor.cancel().await.unwrap();
}

#[tokio::test]
async fn an_offer_the_plan_moved_past_says_so() {
    let server = listening::listening_app().await;
    let project = &server.app.project;
    let parent = &server.app.thread;
    let seed = server
        .app
        .core
        .design()
        .seed_elements_for_tests(project)
        .await
        .unwrap();
    let item = |id: &str| json!([{"id":id,"text":"Login","revision":1,"approved_from":null}]);
    let vision = json!({"purpose":item("p"),"users":item("u"),"goals":item("g"),
        "boundaries":item("b"),"technical_direction":item("t")});
    sqlx::query("UPDATE design_workspace SET vision_content=? WHERE project_id=?")
        .bind(vision.to_string())
        .bind(project.as_str())
        .execute(server.app.storage.reader())
        .await
        .unwrap();
    let _turn = app::start_settled(&server.app, "hang").await;
    let planner = listening::thread_client(&server, parent).await;
    let screen = listening::ok(
        &planner,
        "design_element_put",
        json!({
            "command_id": "login-screen",
            "part_id": seed.frontend,
            "outcomes": [seed.outcome],
            "content": {"kind": "screen", "name": "Login", "purpose": "Sign in"}
        }),
    )
    .await;
    let workflow = plan::draft(&server.app).await.workflow_id;
    let screen_task = |s: &serde_json::Value| {
        let mut task = plan::task(1, "Build the React login Screen");
        task.reads.clear();
        task.writes = vec!["web/Login.tsx".into()];
        task.contract=Some(serde_json::from_value(json!({
        "files":[{"path":"web/Login.tsx","action":"create","purpose":"Render the login form"}],
        "elements":[{"id":s["id"],"revision":s["revision"],
                    "action":"create","file":"web/Login.tsx"}],
        "steps":["Render the login form."]
      })).unwrap());
        task
    };
    plan::edit(
        &server.app,
        &workflow,
        0,
        &[shadows_core::PlanOp::TaskAdd {
            task: screen_task(&screen),
        }],
    )
    .await;
    let targets_url = format!("/api/projects/{project}/design-targets");
    let (_, page) = app::call(&server.app, "GET", &targets_url, None).await;
    assert_eq!(page["items"][0]["screen"]["id"], screen["id"]);
    let (invalid, _) = app::call(
        &server.app,
        "GET",
        &format!("{targets_url}?version=1"),
        None,
    )
    .await;
    assert_eq!(invalid, 422);
    assert_eq!(page["items"][0]["eligible"], true, "{page}");
    for screens in [
        json!([{"id":screen["id"],"revision":screen["revision"],
                "task":{"workflow_id":"wrong","version":1,"task":1}}]),
        json!([screen, screen]),
    ] {
        assert!(
            listening::call(
                &planner,
                "design_session_offer",
                json!({"command_id":app::fresh_command(),"screens":screens})
            )
            .await
            .0
        );
    }

    let binding = json!({"workflow_id":workflow,"version":1,"task":1});
    let offer = listening::ok(
        &planner,
        "design_session_offer",
        json!({
            "command_id": "design-login",
            "screens": [{"id": screen["id"], "revision": screen["revision"],"task":binding}]
        }),
    )
    .await;
    assert_eq!(offer["screens"][0]["task"], binding);
    assert_eq!(offer["parent_thread_id"], parent.as_str());
    // The Planner edits its draft after the offer: the offer's draft revision is gone.
    let mut more = plan::task(2, "Add the sign-up Screen");
    more.reads.clear();
    more.writes = vec!["web/SignUp.tsx".into()];
    plan::edit(
        &server.app,
        &workflow,
        1,
        &[shadows_core::PlanOp::TaskAdd { task: more }],
    )
    .await;
    let (_, catalog) = app::call(
        &server.app,
        "GET",
        &format!(
            "/api/projects/{project}/conversation-roles?offer_id={}",
            offer["offer_id"].as_str().unwrap()
        ),
        None,
    )
    .await;
    let linked: Vec<_> = catalog["roles"][1]["harnesses"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|h| h["entry_mode"] == "linked" && h["kind"] == "claude-code")
        .cloned()
        .collect();
    assert_eq!(linked.len(), 1, "{catalog}");
    assert_eq!(linked[0]["available"], false);
    assert_eq!(
        linked[0]["reason"],
        "The plan changed after this offer. Ask the Planner for a fresh offer."
    );
}
