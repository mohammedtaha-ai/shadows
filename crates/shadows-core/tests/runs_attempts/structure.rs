//! A report held to the project's structure: `web/` is a frontend whose screens
//! may use its features and nothing of its data access.
use super::*;
use shadows_core::{
    DesignOp, Enforce, ExceptionInput, ExceptionState, PartContent, PartId, PartLayer,
    StructureChoice, StructureContent, StructureCreate, VersionRef, WaitingItem,
};

const HOME: &str = "web/screens/home.js";

/// The fixture with that frontend on its map, and a screen that broke the
/// structure before any attempt.
async fn layered() -> Fixture {
    let f = fixture().await;
    f.core
        .design()
        .seed_map_for_tests(&f.project)
        .await
        .unwrap();
    let layers = ["screens", "features", "data_access"]
        .map(|id| PartLayer {
            layer: id.into(),
            place: format!("web/{}", if id == "data_access" { "data" } else { id }),
            not_used: None,
        })
        .into();
    let part = DesignOp::PartCreate {
        id: PartId::generate(),
        parent: None,
        before: None,
        content: PartContent {
            title: "Web".into(),
            kind: Some("frontend".into()),
            folder: "web".into(),
            layers,
            ..Default::default()
        },
    };
    f.core
        .plans()
        .edit_design("map".into(), &f.project, 0, vec![part])
        .await
        .unwrap();
    f.put("web/data/api.js", "export const get = 1\n");
    f.put(
        "web/features/list.js",
        "import { get } from '../data/api.js'\n",
    );
    f.put(HOME, "import '../features/list.js'\n");
    f.put(
        "web/screens/old.js",
        "import { get } from '../data/api.js'\n",
    );
    f.commit(&["web"], "before");
    f.core.codebase().scan_for_test(&f.project).await.unwrap();
    f
}

async fn refused(f: &Fixture, grant: &shadows_core::Grant, sha: &str) -> String {
    let error = f.report(grant, sha).await.unwrap_err();
    assert_eq!(error.code(), "breaks_structure", "{error}");
    error.to_string()
}

#[tokio::test]
async fn an_import_the_layer_may_not_have_is_refused_until_it_is_fixed() {
    let f = layered().await;
    let (attempt, grant) = f.begin(5).await;
    // Names that stand for no file here, and what the project broke before, stop nothing.
    f.put(
        "web/screens/old.js",
        "// touched\nimport { get } from '../data/api.js'\nimport 'react'\nimport './gone.js'\n",
    );
    f.put(
        HOME,
        "import '../features/list.js'\nimport { get } from '../data/api.js'\n",
    );
    let sha = f.commit(&["web"], "breaks");
    let said = refused(&f, &grant, &sha).await;
    assert!(said.contains("web/screens/home.js:2"), "{said}");
    assert!(said.contains("frontend.screens"), "{said}");
    assert!(
        said.contains("frontend.features, frontend.design_system"),
        "{said}"
    );
    assert!(!said.contains("old.js"), "{said}");
    f.still_running(&attempt).await;

    f.put(HOME, "import '../features/list.js'\n// fixed\n");
    let sha = f.commit(&[HOME], "fixed");
    let done = f.report(&grant, &sha).await.unwrap();
    assert_eq!(done.state, AttemptState::Committed);

    let broken = f.core.code_record().violations(&f.project).await.unwrap();
    assert_eq!((broken.count, broken.found.len()), (1, 1));
    assert_eq!(broken.found[0].path, "web/screens/old.js");
    f.finish().await;
}

#[tokio::test]
async fn an_exception_lets_the_place_through_and_taking_it_back_ends_it() {
    let f = layered().await;
    let standards = f.core.standards();
    let input = ExceptionInput {
        path: "web/screens".into(),
        to_layer: "frontend.data_access".into(),
        reason: "A prototype".into(),
    };
    let granted = standards
        .allow_exception("allow".into(), &f.project, input.clone())
        .await
        .unwrap();
    let again = standards.allow_exception("allow".into(), &f.project, input);
    assert_eq!(again.await.unwrap(), granted);
    let count = async || {
        let read = f.core.code_record().violations(&f.project).await.unwrap();
        (read.count, read.found.len())
    };
    assert_eq!(count().await, (0, 1));
    standards
        .withdraw_exception(&f.project, &granted.id)
        .await
        .unwrap();
    assert_eq!(count().await, (1, 1));
    f.finish().await;
}

#[tokio::test]
async fn a_third_refusal_asks_the_person_and_the_work_goes_on() {
    let f = layered().await;
    let (_, grant) = f.begin(5).await;
    f.put(HOME, "import { get } from '../data/api.js'\n");
    let sha = f.commit(&[HOME], "breaks");
    let exceptions = || f.core.standards().exceptions(&f.project);
    for _ in 0..2 {
        refused(&f, &grant, &sha).await;
        assert!(exceptions().await.unwrap().is_empty());
    }
    assert!(refused(&f, &grant, &sha).await.contains("asked the person"));
    let waiting = f.core.design().waiting(&f.project).await.unwrap();
    let Some(WaitingItem::Exception(asked)) = waiting.items.last() else {
        panic!("{waiting:?}");
    };
    assert_eq!(asked.path, HOME);
    let done = f.report(&grant, &sha).await.unwrap();
    assert_eq!(done.state, AttemptState::Committed);

    let answered = f
        .core
        .standards()
        .answer_exception("no".into(), &f.project, &asked.id, false)
        .await
        .unwrap();
    assert_eq!(answered.state, ExceptionState::Declined);
    assert_eq!(
        f.core
            .code_record()
            .violations(&f.project)
            .await
            .unwrap()
            .count,
        2
    );
    f.finish().await;
}

/// A project that warns takes the report and still lists the import. Its structure may be swapped
/// until the first task starts; from then on another is refused, and a copy of its own is taken.
#[tokio::test]
async fn a_warning_project_takes_the_report_and_a_started_one_keeps_its_structure() {
    let f = layered().await;
    let (standards, runs) = (f.core.standards(), f.core.runs());
    let choose = async |command: &str, id: &str, number, enforce| {
        let choice = StructureChoice {
            structure_id: id.into(),
            number,
            enforce,
        };
        let settled = runs.structure_settled(&f.project).await.unwrap();
        standards
            .choose_structure(command.into(), &f.project, choice, settled)
            .await
    };
    choose("structure-1", "small", 1, Enforce::Refuse)
        .await
        .unwrap();
    // The map still names the old layers: nobody judges by them until it is corrected.
    let broken = f.core.code_record().violations(&f.project).await.unwrap();
    assert_eq!(broken.count, 0);
    choose("structure-2", "full", 3, Enforce::Warn)
        .await
        .unwrap();

    let (_, grant) = f.begin(5).await;
    let small = choose("structure-3", "small", 1, Enforce::Warn)
        .await
        .unwrap_err();
    assert!(small.to_string().contains("being built on Full"), "{small}");
    f.put(HOME, "import { get } from '../data/api.js'\n");
    let sha = f.commit(&["web"], "breaks");
    let done = f.report(&grant, &sha).await.unwrap();
    assert_eq!(done.state, AttemptState::Committed);
    // A project that warns reads nothing at the report: its watcher does.
    f.core.codebase().scan_for_test(&f.project).await.unwrap();
    let broken = f.core.code_record().violations(&f.project).await.unwrap();
    assert_eq!(broken.count, 2);

    // A structure that would allow it is judged at the same places; one without them, by none.
    let mut content = standards.structure("full", None).await.unwrap().content;
    let small = standards.structure("small", None).await.unwrap().content;
    let web = content.parts.iter_mut().find(|p| p.name == "frontend");
    let screens = web.unwrap().layers.iter_mut().find(|l| l.id == "screens");
    screens
        .unwrap()
        .may_use
        .push(serde_json::from_value(serde_json::json!("data_access")).unwrap());
    let under = async |content: &StructureContent| {
        let read = f.core.code_record().violations_under(&f.project, content);
        read.await.unwrap().map(|found| found.len())
    };
    assert_eq!(under(&content).await, Some(0));
    assert_eq!(under(&small).await, None);
    let mine = StructureCreate {
        name: "Mine".into(),
        about: String::new(),
        content,
        from: Some(VersionRef {
            id: "full".into(),
            number: 3,
        }),
    };
    let mine = standards
        .create_structure("mine".into(), mine)
        .await
        .unwrap();
    choose("structure-4", &mine.id, 1, Enforce::Refuse)
        .await
        .unwrap();
    f.finish().await;
}
