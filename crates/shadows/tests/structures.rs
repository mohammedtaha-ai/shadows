//! A structure from the Planner's card to the map it governs and the next project.
use crate::app::{self, call, get_json, post};
use crate::listening::{self, listening_app, thread_client};
use serde_json::{Value, json};
use shadows_core::{DesignOp, PartContent, PartLayer, VisionField};

fn kiosk(name: &str, use_here: bool) -> Value {
    json!({"name":name,"about":"One screen in a shop.","note":"You asked for two layers.",
        "use_here":use_here,
        "parts":[{"name":"app","owns":"The kiosk.","holds":["table","screen"],"layers":[
            {"id":"ui","role":"What is drawn","may_use":["store"]},
            {"id":"store","role":"The data"}]}],
        "rules":[{"id":"K1","text":"Only the store reads the disk."}]})
}

fn add(kind: &str, folder: &str, layers: &[&str]) -> Value {
    let layers: Vec<_> = layers
        .iter()
        .map(|l| json!({"layer":l,"place":format!("{folder}/{l}")}))
        .collect();
    json!({"action":"add","parts":[{"key":folder,"content":{"title":folder,
        "responsibility":"it","design":"","kind":kind,"folder":folder,"layers":layers,
        "serves":["G1"],"contract":{"header":"","rules":["K1"]}}}]})
}

#[tokio::test]
async fn an_approved_structure_governs_the_map_and_serves_another_project() {
    let l = listening_app().await;
    let (app, project) = (&l.app, l.app.project.clone());
    let part = app.part.clone().unwrap();
    // A map written under Full, which the new structure will not fit.
    let layers = shadows_core::Standards::base().parts[0]
        .layers
        .iter()
        .map(|layer| PartLayer {
            layer: layer.id.clone(),
            place: format!("server/{}", layer.id),
            not_used: None,
        })
        .collect();
    let mut ops: Vec<_> = VisionField::ALL
        .into_iter()
        .map(|field| DesignOp::VisionItemAdd {
            field,
            text: "Known".into(),
        })
        .collect();
    ops.push(DesignOp::PartPut {
        id: part.clone(),
        content: PartContent {
            title: "Server".into(),
            responsibility: "Logic".into(),
            kind: Some("backend".into()),
            folder: "server".into(),
            layers,
            ..Default::default()
        },
    });
    app.core
        .plans()
        .edit_design("design".into(), &project, 0, ops)
        .await
        .unwrap();
    app::start_settled(app, "hang").await;
    let planner = thread_client(&l, &app.thread).await;

    let mut broken = kiosk("Kiosk", true);
    broken["parts"][0]["layers"][0]["may_use"] = json!(["nowhere"]);
    let refusal = listening::refused(&planner, "structure_propose", broken).await;
    assert!(refusal.contains("It has: ui, store"), "{refusal}");
    let card = listening::ok(&planner, "structure_propose", kiosk("Kiosk", true)).await;
    let structure = format!("/api/projects/{project}/structure");
    let used: Value = get_json(app, &structure).await;
    assert_eq!(
        used["structure"]["name"], "Full",
        "a card changes nothing by itself"
    );
    let waiting = format!("/api/projects/{project}/waiting");
    let waits: Value = get_json(app, &waiting).await;
    assert_eq!(waits["work"][0]["kind"], "structure", "{waits}");
    assert_eq!(waits["work"][0]["id"], card["proposal_id"]);

    let card = format!(
        "{structure}/proposals/{}",
        card["proposal_id"].as_str().unwrap()
    );
    let (status, answered) =
        post(app, &format!("{card}/approve"), json!({"command_id":"yes"})).await;
    assert_eq!(status, 200, "{answered}");
    let waits: Value = get_json(app, &waiting).await;
    assert_eq!(waits["work"], json!([]));
    let used: Value = get_json(app, &structure).await;
    assert_eq!(used["structure"]["name"], "Kiosk");
    let misfits = used["misfits"].as_array().unwrap();
    assert!(
        misfits.iter().any(|m| m["part_id"] == json!(part)),
        "the old part no longer fits: {used}"
    );

    // The next conversation's map is held to the new layers, and the old part does not block it.
    let thread = app::create_thread(app, json!({"command_id":"next","title":"Next"})).await;
    let thread = shadows_core::ThreadId::from_literal(thread["id"].as_str().unwrap());
    app::start_on(app, thread.as_str(), "hang", app::default_settings()).await;
    while app
        .core
        .operations()
        .running_for(&thread)
        .await
        .unwrap()
        .is_none()
    {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let planner = thread_client(&l, &thread).await;
    let refusal =
        listening::refused(&planner, "map_propose", add("app", "kiosk", &["domain"])).await;
    assert!(refusal.contains("unknown layer"), "{refusal}");
    listening::ok(
        &planner,
        "map_propose",
        add("app", "kiosk", &["ui", "store"]),
    )
    .await;

    // Another project takes it, and a later version changes neither.
    let id = answered["made"]["id"].as_str().unwrap().to_owned();
    let (other, _) = app::other_project(app).await;
    let elsewhere = format!("/api/projects/{other}/structure");
    let choice = json!({"command_id":"use","structure_id":id,"number":1,"enforce":"warn"});
    let (status, moved) = call(app, "PUT", &elsewhere, Some(choice)).await;
    assert_eq!(
        (status, &moved["enforce"]),
        (200, &json!("warn")),
        "{moved}"
    );
    let mut next = kiosk("Kiosk", false);
    next["base"] = json!({"id":id,"number":1});
    next["parts"][0]["layers"][0]["may_use"] = json!([]);
    let card = listening::ok(&planner, "structure_propose", next).await;
    assert_eq!(card["new_version"], true, "{card}");
    let card = card["proposal_id"].as_str().unwrap();
    let approve = format!("{structure}/proposals/{card}/approve");
    assert_eq!(
        post(app, &approve, json!({"command_id":"yes-2"})).await.0,
        200
    );
    for path in [&structure, &elsewhere] {
        let used: Value = get_json(app, path).await;
        assert_eq!((&used["number"], &used["latest"]), (&json!(1), &json!(2)));
        assert_eq!(
            used["newer"]["changes"],
            json!(["Layer app.ui may no longer use store."])
        );
    }
    let effective = app.core.standards().standards(&other).await.unwrap();
    assert_eq!(
        effective.layers("app")[0].may_use.len(),
        1,
        "still version 1"
    );
    app::shut_down_app(l.app).await;
}
