//! Non-streaming GET routes do not commit database writes.
use super::*;
use crate::app;
use crate::plan;
use serde_json::json;

/// Covers successful default reads plus required code query arguments.
/// SSE and optional-query combinations are outside this test's scope.
#[tokio::test]
async fn no_get_route_changes_state() {
    use shadows_core::{DesignOp, OutcomeContent, OutcomeId, PartContent, PartId, VisionField};
    let tmp = tempfile::tempdir().unwrap();
    let home_root = tmp.path().to_owned();
    let config = shadows_core::testing::SessionsConfig {
        aylul: Some(shadows_core::AylulConfig {
            home_root: tmp.path().to_owned(),
            project_slug: "aylul".into(),
        }),
        ..acp::test_config()
    };
    let mut a = app::test_app_with(tmp.path(), config, acp::MCP_URL)
        .await
        .owning(tmp);
    // The daemon does it as it starts, before a route is served.
    a.core.standards().ship().await.unwrap();
    a.core
        .projects()
        .ensure_assistant("aylul", "AYLUL", &home_root)
        .await
        .unwrap();
    a.core
        .providers()
        .create_provider(
            "provider".into(),
            shadows_core::ProviderInput {
                preset: None,
                label: None,
                name: Some("Test".into()),
                base_url: Some("https://example.com".into()),
                models: vec!["fake-large".into()]
                    .into_iter()
                    .map(|id| shadows_core::ProviderModelInput {
                        id,
                        context_window: None,
                    })
                    .collect(),
            },
        )
        .await
        .unwrap();
    a.core
        .agents()
        .create_agent(
            "agent".into(),
            shadows_core::AgentInput {
                character_color: None,
                description: None,
                instructions: None,
                outfit: None,
                engine: None,
                name: "AYLUL".into(),
                provider: "test-2".into(),
                default_model: "fake-large".into(),
            },
        )
        .await
        .unwrap();
    shadows_core::AppCore::design_for_tests(a.storage.clone())
        .seed_map_for_tests(&a.project)
        .await
        .unwrap();
    let mcp = a
        .core
        .extensions()
        .add_mcp(
            "read-only-mcp".into(),
            serde_json::from_value(json!({"name":"read-check","transport":{
                "type":"stdio","command":"shadows-absent-mcp-fixture","args":[],"env":[]
            }}))
            .unwrap(),
        )
        .await
        .unwrap();
    let group = a
        .core
        .messages()
        .create_group("read-only-group".into(), "Read check", &["aylul".into()])
        .await
        .unwrap();
    let part = PartId::generate();
    let outcome = OutcomeId::generate();
    let mut ops: Vec<_> = [
        VisionField::Purpose,
        VisionField::Users,
        VisionField::Goals,
        VisionField::Boundaries,
        VisionField::TechnicalDirection,
    ]
    .into_iter()
    .map(|field| DesignOp::VisionItemAdd {
        field,
        text: "Complete".into(),
    })
    .collect();
    ops.push(DesignOp::PartCreate {
        id: part.clone(),
        parent: None,
        before: None,
        content: PartContent {
            title: "Part".into(),
            responsibility: "Owns logic".into(),
            folder: "part".into(),
            ..Default::default()
        },
    });
    ops.push(DesignOp::OutcomeCreate {
        id: outcome.clone(),
        parent: None,
        before: None,
        content: OutcomeContent {
            title: "Ship".into(),
            intended_result: "Delivered".into(),
            acceptance: vec!["Works".into()],
            built_from: vec![],
        },
    });
    a.core
        .plans()
        .edit_design("seed-design".into(), &a.project, 0, ops)
        .await
        .unwrap();
    let workflow = plan::approved_v1(&a).await;
    let version = a.core.plans().get(&workflow).await.unwrap();
    let path = format!("/api/projects/{}/agreements", a.project);
    let (status, agreement) = app::post(
        &a,
        &path,
        json!({"command_id":"agreement",
        "content":{"capability":"Read","purpose":"Read","behavior":"",
        "acceptance":[],"parties":[],"openapi":{}}}),
    )
    .await;
    assert_eq!(status, 200, "{agreement}");
    let op = app::start_settled(&a, "hang").await;
    for _ in 0..200 {
        if a.handles.running_for(&a.thread).await.as_ref() == Some(&op) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let (grant, _) = shadows_core::Grants::issue_thread_grant_for_test(&a.storage, &a.thread)
        .await
        .unwrap();
    a.core
        .design()
        .propose_vision(
            &grant,
            serde_json::from_value(json!({"action":"add",
        "field":"goals","text":"Future"}))
            .unwrap(),
        )
        .await
        .unwrap();
    a.core
        .design()
        .propose_map(
            &grant,
            serde_json::from_value(json!({"action":"add",
        "parts":[{"key":"future","content":{"title":"Future","responsibility":"Future",
            "design":"","serves":["G1"],"folder":"future"}}]}))
            .unwrap(),
        )
        .await
        .unwrap();
    a.core.turns().stop(&op).await.unwrap();
    // The turn wrote the thread's first entry, for the single-entry read.
    let entry = a.core.threads().entries(&a.thread).await.unwrap()[0]
        .id
        .clone();
    let image_bytes = include_bytes!("../fixtures/red.png");
    let attachment = a
        .core
        .threads()
        .upload_attachment(
            "attachment".into(),
            &a.thread,
            "image/png",
            None,
            image_bytes.to_vec(),
        )
        .await
        .unwrap();
    // An attempt as Start records one, for the attempt reads.
    sqlx::query(
        "INSERT INTO run_attempts
           (id, project_id, workflow_id, version, task, number, thread_id, model, state,
            writes_json, started_at, ended_at, released_at, command_id, fingerprint)
         VALUES ('read-attempt', ?, ?, 1, 1, 1, ?, 'fake-large', 'failed', '[\"src/t1.rs\"]',
                 '2026-10-05T00:00:00Z', '2026-10-05T00:00:01Z', '2026-10-05T00:00:01Z',
                 'read-attempt', 'f')",
    )
    .bind(a.project.as_str())
    .bind(workflow.as_str())
    .bind(a.thread.as_str())
    .execute(a.storage.reader())
    .await
    .unwrap();
    let mut observer = shadows_core::testing::DatabaseWrites::observe(&a.storage)
        .await
        .unwrap();
    let (status, body) = app::call(&a, "GET", "/api/runtime", None).await;
    assert_eq!(status, 404, "plain Core has no desktop metadata");
    assert_eq!(body["code"], "RUNTIME_NOT_CONFIGURED");
    a.router = a
        .router
        .clone()
        .layer(axum::Extension(shadows_http::RuntimeIdentity {
            runtime_id: "00000000-0000-4000-8000-000000000303".into(),
            configuration_id: "00000000-0000-4000-8000-000000000301".into(),
        }));
    // Prove the detector sees UPDATEs with unchanged row counts.
    let before = observer.version().await.unwrap();
    sqlx::query("UPDATE project SET name='Updated' WHERE id=?")
        .bind(a.project.as_str())
        .execute(a.storage.reader())
        .await
        .unwrap();
    assert_ne!(before, observer.version().await.unwrap());
    for (template, methods) in document()["paths"].as_object().unwrap() {
        let Some(get) = methods.get("get") else {
            continue;
        };
        // `call` reads JSON; neither a stream nor a file is.
        let content = &get["responses"]["200"]["content"];
        if ["text/event-stream", "application/yaml"]
            .iter()
            .any(|kind| content.get(kind).is_some())
        {
            continue;
        }
        let mut path = template.clone();
        for parameter in get["parameters"].as_array().into_iter().flatten() {
            if parameter["in"] != "path" {
                continue;
            }
            let name = parameter["name"].as_str().unwrap();
            let value = match name {
                "id" if template.starts_with("/api/aylul/agents/") => mcp.id.clone(),
                "id" if template.starts_with("/api/projects/") => a.project.to_string(),
                "id" if template.starts_with("/api/structures/") => "small".into(),
                "id" if template.starts_with("/api/threads/") => a.thread.to_string(),
                "id" if template.starts_with("/api/workflows/") => workflow.to_string(),
                "id" if template.starts_with("/api/plans/") => version.plan_id.to_string(),
                "id" if template.starts_with("/api/groups/") => group.id.to_string(),
                "id" if template.starts_with("/api/operations/") => op.to_string(),
                "id" if template.starts_with("/api/attempts/") => "read-attempt".into(),
                "id" if template.starts_with("/api/speech/providers/") => "groq".into(),
                "workflow" => workflow.to_string(),
                "kind" if template.starts_with("/api/harnesses/") => "claude-code".into(),
                "cli" => "claude-code".into(),
                "command_id" => "unknown".into(),
                "item" => "0".repeat(64),
                "version" | "task" => "1".into(),
                "slug" if template.starts_with("/api/aylul/agents/") => "aylul".into(),
                "agreement" => agreement["agreement_id"].as_str().unwrap().to_string(),
                "attachment_id" => attachment.id.to_string(),
                "part" => part.to_string(),
                "outcome" => outcome.to_string(),
                "element" => "E1".into(),
                "recheck" => "read-recheck".into(),
                "call" => "read-call".into(),
                "command" => "never-run".into(),
                "terminal" => "missing-terminal".into(),
                "mockup_id" => "missing-mockup".into(),
                "proposal_id" => "missing-proposal".into(),
                "entry_id" => entry.to_string(),
                "revision" if template.contains("/mockups/") => "1".into(),
                _ => panic!("unseeded path parameter {name} in {template}"),
            };
            path = path.replace(&format!("{{{name}}}"), &value);
        }
        if template == "/api/extensions/native/{cli}" {
            path.push_str("?tab=marketplace");
        } else if template == "/api/speech/live/models" {
            path.push_str("?key_id=missing");
        } else if template == "/api/aylul/usage" {
            path.push_str("?from=2000-01-01T00:00:00Z&to=2100-01-01T00:00:00Z");
        } else if template.ends_with("/code-where") {
            path.push_str("?topic=users");
        } else if template == "/api/attempts/{id}/files" {
            path.push_str("?path=src/t1.rs");
        } else if template == "/api/projects/{id}/code/source" {
            let project = a.core.projects().get(&a.project).await.unwrap();
            let folder = std::path::PathBuf::from(project.directory.unwrap());
            std::fs::write(folder.join("read.txt"), "one\ntwo\n").unwrap();
            path.push_str("?path=read.txt&start=1&lines=2");
        }
        let before = observer.version().await.unwrap();
        if template.ends_with("/revisions/{revision}/preview") {
            let response = a
                .router
                .clone()
                .oneshot(Request::get(&path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND);
            assert_eq!(
                response.headers()[header::X_CONTENT_TYPE_OPTIONS],
                "nosniff"
            );
            assert!(
                response.headers()[header::CONTENT_SECURITY_POLICY]
                    .to_str()
                    .unwrap()
                    .contains("sandbox")
            );
            assert_eq!(before, observer.version().await.unwrap());
            continue;
        }
        if template.ends_with("/theme.css") {
            let request = Request::get(&path).body(Body::empty()).unwrap();
            let response = a.router.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(before, observer.version().await.unwrap());
            continue;
        }
        if template.ends_with("/attachments/{attachment_id}") {
            let response = a
                .router
                .clone()
                .oneshot(Request::get(&path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            assert_eq!(bytes.as_ref(), image_bytes);
            assert_eq!(before, observer.version().await.unwrap());
            continue;
        }
        let (status, body) = app::call(&a, "GET", &path, None).await;
        // The seeded attempt has no commit, so its file is not found; the
        // route still must not write. It has no saved context either, so its
        // brief is refused as not recorded. The project has no element, so its revisions are
        // not found. The project has had no recheck, so its batch is not found.
        let not_found = (template == "/api/attempts/{id}/files" && status == 404)
            // Neither provider has a saved speech key.
            || (template.starts_with("/api/speech/") && template.ends_with("/models")
                && status == 409 && body["code"] == "SPEECH_NOT_CONFIGURED")
            || (template.ends_with("/items/{item}") && status == 404)
            || (template.ends_with("/structure/proposals/{proposal_id}") && status == 404)
            || (template.ends_with("/changes/{command_id}") && status == 404)
            || (template == "/api/attempts/{id}/brief" && status == 409)
            || (template.ends_with("/elements/{element}/revisions") && status == 404)
            // The seeded task has one thing to do: there is no division to propose.
            || (template.ends_with("/split") && status == 409)
            || (template.starts_with("/api/rechecks/") && status == 404)
            // A command that never ran has no output, and this is no WebSocket request.
            || (template.ends_with("/runs/{command}/output") && status == 422)
            || (template.ends_with("/socket") && (status == 400 || status == 426))
            || (template.contains("/mockups/{mockup_id}/") && status == 404);
        assert!(
            (200..300).contains(&status) || not_found,
            "{path}: {status} {body}"
        );
        assert_eq!(
            observer.version().await.unwrap(),
            before,
            "GET wrote: {path}"
        );
    }
    drop(observer);
    app::shut_down_app(a).await;
}
