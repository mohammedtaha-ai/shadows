//! The library of structures, and which version of which one a project uses.

use core_db::{Storage, StorageError};
use core_projects::{Project, Projects};
use core_standards::{
    AdditionalPart, Standards, StandardsAdditions, StandardsError, StructureVersion,
};
use std::sync::Arc;

struct Fixture {
    storage: Arc<Storage>,
    projects: Projects,
    standards: Standards,
    folder: tempfile::TempDir,
}

impl Fixture {
    async fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let storage = Arc::new(
            Storage::open(&folder.path().join("structures.sqlite3"))
                .await
                .unwrap(),
        );
        let projects = Projects::new(storage.clone());
        Self {
            standards: Standards::new(storage.clone(), projects.clone()),
            storage,
            projects,
            folder,
        }
    }

    async fn project(&self, slug: &str) -> Project {
        let folder = self.folder.path().to_str().unwrap();
        self.projects
            .create(slug.into(), slug, slug, folder)
            .await
            .unwrap()
    }

    async fn sql(&self, statement: &'static str) {
        sqlx::query(statement)
            .execute(self.storage.reader())
            .await
            .unwrap();
    }

    async fn uses(&self, project: &Project) -> StructureVersion {
        let effective = self.standards.standards(&project.id).await.unwrap();
        effective.version()
    }

    async fn close(self) {
        self.storage.close().await.unwrap();
    }
}

fn version(id: &str, number: i64) -> StructureVersion {
    StructureVersion {
        id: id.into(),
        number,
    }
}

const NEWER_REACT: &str = "INSERT INTO structure_version
    (structure_id,number,note,content_json,created_at)
    SELECT 'react', 2, 'Pages come first.',
           json_set(content_json, '$.parts[0].presence', 'waivable',
                    '$.rules[0].text', 'Another text.'),
           '2027-01-01T00:00:00Z'
      FROM structure_version WHERE structure_id='react' AND number=1";

#[tokio::test]
async fn a_project_keeps_its_version_when_a_newer_one_ships() {
    let f = Fixture::new().await;
    f.standards.start().await.unwrap();
    let project = f.project("site").await;
    f.standards
        .choose_structure("choose".into(), &project.id, "react".into(), 1)
        .await
        .unwrap();
    let before = f.standards.standards(&project.id).await.unwrap();
    f.sql(NEWER_REACT).await;

    assert_eq!(f.standards.standards(&project.id).await.unwrap(), before);
    let mut conn = f.storage.reader().begin().await.unwrap();
    let choice = Standards::choice_in(&mut conn, &project.id).await.unwrap();
    conn.commit().await.unwrap();
    assert_eq!((choice.number, choice.latest), (1, 2));
    let newer = choice.newer.unwrap();
    assert_eq!(newer.number, 2);
    assert_eq!(newer.changes.len(), 2, "{:?}", newer.changes);
    assert!(newer.changes[0].contains("frontend"), "{:?}", newer.changes);
    assert!(newer.changes[1].contains("S3"), "{:?}", newer.changes);
    f.close().await;
}

#[tokio::test]
async fn a_start_leaves_a_project_that_chose_nothing_on_the_version_it_used() {
    let f = Fixture::new().await;
    let before = f.project("before").await;
    // The library as an older program left it.
    f.sql("INSERT INTO structure VALUES ('full','Full','Older words.')")
        .await;
    f.sql(
        "INSERT INTO structure_version VALUES
         ('full',3,'Older.','{\"parts\":[],\"rules\":[]}','2026-01-01T00:00:00Z')",
    )
    .await;
    assert_eq!(f.uses(&before).await, version("full", 3));

    f.standards.start().await.unwrap();
    let after = f.project("after").await;
    let shipped = Standards::base().version;
    assert_eq!(f.uses(&before).await, version("full", 3));
    assert_eq!(f.uses(&after).await, version("full", shipped));
    let kept = f.standards.standards(&before.id).await.unwrap();
    assert!(
        kept.base.parts.is_empty(),
        "an old version is not rewritten"
    );
    f.standards.start().await.unwrap();
    assert_eq!(f.uses(&after).await, version("full", shipped));
    f.close().await;
}

#[tokio::test]
async fn a_choice_is_one_command_and_names_a_version_that_exists() {
    let f = Fixture::new().await;
    f.standards.start().await.unwrap();
    let project = f.project("site").await;
    let choose = |command: &str, id: &str, number| {
        f.standards
            .choose_structure(command.into(), &project.id, id.into(), number)
    };
    choose("a", "react", 1).await.unwrap();
    choose("b", "small", 1).await.unwrap();
    choose("a", "react", 1).await.unwrap();
    assert_eq!(
        f.uses(&project).await,
        version("small", 1),
        "a repeated command does not choose again"
    );
    assert!(matches!(
        choose("a", "laravel", 1).await,
        Err(StandardsError::Storage(StorageError::CommandConflict))
    ));
    for (command, id, number) in [("c", "react", 9), ("d", "absent", 1)] {
        assert!(matches!(
            choose(command, id, number).await,
            Err(StandardsError::Storage(StorageError::NotFound(_)))
        ));
    }
    assert_eq!(f.uses(&project).await, version("small", 1));
    f.close().await;
}

#[tokio::test]
async fn the_library_says_which_projects_use_each_structure() {
    let f = Fixture::new().await;
    f.standards.start().await.unwrap();
    let site = f.project("site").await;
    let other = f.project("other").await;
    f.standards
        .choose_structure("choose".into(), &site.id, "react".into(), 1)
        .await
        .unwrap();
    let library = f.standards.structures().await.unwrap();
    assert_eq!(library[0].id, "full", "the default comes first");
    let users = |id: &str| -> Vec<_> {
        let entry = library.iter().find(|entry| entry.id == id).unwrap();
        entry
            .used_by
            .iter()
            .map(|user| (user.project_id.clone(), user.number))
            .collect()
    };
    assert_eq!(users("react"), [(site.id, 1)]);
    assert_eq!(users("full"), [(other.id, Standards::base().version)]);
    assert!(users("small").is_empty());

    let react = f.standards.structure("react", None).await.unwrap();
    assert_eq!(react.number, 1);
    assert!(matches!(
        f.standards.structure("react", Some(2)).await,
        Err(StandardsError::Storage(StorageError::NotFound(_)))
    ));
    f.close().await;
}

#[tokio::test]
async fn additions_are_checked_against_the_projects_own_structure() {
    let f = Fixture::new().await;
    f.standards.start().await.unwrap();
    let project = f.project("site").await;
    f.standards
        .choose_structure("choose".into(), &project.id, "react".into(), 1)
        .await
        .unwrap();
    let part = |name: &str| StandardsAdditions {
        parts: vec![AdditionalPart {
            name: name.into(),
            owns: "Its own work.".into(),
        }],
        ..Default::default()
    };
    // `backend` is a part of Full and not of React.
    f.standards
        .save_standards_additions("own".into(), &project.id, part("backend"))
        .await
        .unwrap();
    assert!(matches!(
        f.standards
            .save_standards_additions("twice".into(), &project.id, part("frontend"))
            .await,
        Err(StandardsError::InvalidAdditions(_))
    ));
    let effective = f.standards.standards(&project.id).await.unwrap();
    assert_eq!(effective.mandatory_parts(), ["frontend", "backend"]);
    f.close().await;
}

#[tokio::test]
async fn every_may_use_points_at_a_known_layer() {
    let f = Fixture::new().await;
    f.standards.start().await.unwrap();
    for entry in f.standards.structures().await.unwrap() {
        let parts = f.standards.structure(&entry.id, None).await.unwrap();
        let parts = parts.content.parts;
        for (part, layer) in parts
            .iter()
            .flat_map(|part| part.layers.iter().map(move |layer| (part, layer)))
        {
            for used in &layer.may_use {
                let kind = used.part_kind.as_ref().unwrap_or(&part.name);
                assert!(
                    parts.iter().any(|other| other.name == *kind
                        && other.layers.iter().any(|l| l.id == used.layer)),
                    "{}: {}.{} names the unknown layer {kind}.{}",
                    entry.id,
                    part.name,
                    layer.id,
                    used.layer
                );
            }
        }
    }
    f.close().await;
}
