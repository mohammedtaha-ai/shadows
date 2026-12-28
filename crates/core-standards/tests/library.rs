use core_db::Storage;
use core_standards::{Standards, StandardsError, StructureSave};
use std::sync::Arc;

const FILE: &str = "
name: Kiosk
about: One screen in a shop.
parts:
  - name: app
    owns: The kiosk.
    holds: [table, screen]
    layers:
      - {id: ui, role: What is drawn, required: true, may_use: [store]}
      - {id: store, role: The data, required: true}
rules:
  - {id: K1, text: Only the store reads the disk.}
";

#[tokio::test]
async fn a_file_joins_the_library_and_comes_back_the_same() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.db")).await.unwrap());
    let standards = Standards::new(storage.clone());
    let made = standards.import_structure("a".into(), FILE).await.unwrap();
    assert_eq!((made.name.as_str(), made.number), ("Kiosk", 1));
    let (_, yaml) = standards.export_structure(&made.id, None).await.unwrap();
    let again = standards.import_structure("b".into(), &yaml).await.unwrap();
    assert_eq!(again.content, made.content);
    assert_eq!(again.name, "Kiosk 2", "a taken name does not lose the file");

    let small = standards.structure("small", None).await.unwrap();
    let mut content = small.content;
    content.rules.pop();
    let save = StructureSave {
        expected_latest: 1,
        note: "Shorter".into(),
        content,
    };
    let copy = standards
        .save_structure_version("c".into(), "small", save.clone())
        .await
        .unwrap();
    assert_eq!((copy.shipped, copy.name.as_str()), (false, "My Small"));
    assert_eq!(copy.made_from.unwrap().id, "small");
    assert_eq!(
        standards
            .structure("small", None)
            .await
            .unwrap()
            .versions
            .len(),
        1
    );
    let replay = standards
        .save_structure_version("c".into(), "small", save)
        .await
        .unwrap();
    assert_eq!(
        replay.id, copy.id,
        "a repeated command makes no second copy"
    );
    storage.close().await.unwrap();
}

#[tokio::test]
async fn a_broken_file_is_refused_with_everything_to_fix_and_saves_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.db")).await.unwrap());
    let standards = Standards::new(storage.clone());
    let refused = async |yaml: String| match standards.import_structure("x".into(), &yaml).await {
        Err(StandardsError::Invalid(message)) => message,
        other => panic!("{other:?}"),
    };
    let message = refused(
        FILE.replace("may_use: [store]", "may_use: [stroe, web.pages]")
            .replace("id: K1", "id: P1"),
    )
    .await;
    assert!(
        message.contains("part app has no such layer. It has: ui, store"),
        "{message}"
    );
    assert!(message.contains("no part is named web"), "{message}");
    assert!(message.contains("P1"), "{message}");
    assert!(
        refused(FILE.replace("layers:", "layres:"))
            .await
            .contains("layres")
    );
    assert!(
        refused(FILE.replace("name: Kiosk\n", ""))
            .await
            .contains("name")
    );
    assert!(
        refused("- just\n- a list".into())
            .await
            .contains("not a structure")
    );
    assert_eq!(
        standards.structures().await.unwrap().len(),
        4,
        "only the shipped ones"
    );
    storage.close().await.unwrap();
}
