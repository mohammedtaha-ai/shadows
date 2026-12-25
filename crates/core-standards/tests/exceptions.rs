//! The person's exceptions to a project's structure, from the grant to their end.

use core_db::{Storage, StorageError};
use core_projects::{Project, Projects};
use core_standards::{
    ExceptionEnd, ExceptionGrant, ExceptionState, Standards, StandardsError, StructureException,
};
use std::sync::Arc;

struct Fixture {
    storage: Arc<Storage>,
    standards: Standards,
    project: Project,
    _folder: tempfile::TempDir,
}

impl Fixture {
    async fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let storage = Storage::open(&folder.path().join("exceptions.sqlite3")).await;
        let storage = Arc::new(storage.unwrap());
        let projects = Projects::new(storage.clone());
        let path = folder.path().to_str().unwrap();
        let project = projects.create("shop".into(), "shop", "shop", path);
        Self {
            project: project.await.unwrap(),
            standards: Standards::new(storage.clone(), projects),
            storage,
            _folder: folder,
        }
    }

    async fn grant(&self, command: &str, grant: ExceptionGrant) -> Result<(), StandardsError> {
        self.standards
            .grant_exception(command.into(), &self.project.id, grant)
            .await
    }

    /// Every one the person did not withdraw.
    async fn listed(&self) -> Vec<StructureException> {
        let mut conn = self.storage.reader().acquire().await.unwrap();
        Standards::exceptions_in(&mut conn, &self.project.id)
            .await
            .unwrap()
    }

    /// The paths of those the agents are told of now.
    async fn told(&self) -> Vec<String> {
        let effective = self.standards.standards(&self.project.id).await.unwrap();
        (effective.exceptions.into_iter())
            .map(|exception| exception.path)
            .collect()
    }
}

fn exception(path: &str, ends: Option<ExceptionEnd>) -> ExceptionGrant {
    ExceptionGrant {
        path: path.into(),
        to_layer: "database.schema".into(),
        reason: "The old report reads its tables until it is rewritten.".into(),
        ends,
    }
}

#[tokio::test]
async fn an_exception_is_refused_until_it_says_where_what_and_why() {
    let f = Fixture::new().await;
    let fine = || exception("legacy/report.php", None);
    let on = |day: &str| Some(ExceptionEnd::On(day.into()));
    let refused = [
        exception("/etc/passwd", None),
        exception("legacy/../../secret", None),
        exception(" ", None),
        ExceptionGrant {
            to_layer: "schema".into(),
            ..fine()
        },
        ExceptionGrant {
            to_layer: "database.none".into(),
            ..fine()
        },
        ExceptionGrant {
            reason: " ".into(),
            ..fine()
        },
        exception("legacy", on("2020-01-31")),
        exception("legacy", on("2099-02-30")),
        exception("legacy", Some(ExceptionEnd::When(" ".into()))),
    ];
    for grant in refused {
        let said = format!("{grant:?}");
        let error = f.grant("refused", grant).await.expect_err(&said);
        assert!(
            matches!(error, StandardsError::InvalidException(_)),
            "{said}"
        );
    }
    assert_eq!(f.listed().await, vec![]);

    f.grant("g1", fine()).await.unwrap();
    f.grant("g1", fine()).await.unwrap();
    let other = f.grant("g1", exception("legacy/other.php", None)).await;
    assert!(matches!(
        other,
        Err(StandardsError::Storage(StorageError::CommandConflict))
    ));
    let listed = f.listed().await;
    assert_eq!(listed.len(), 1, "a repeated command grants once");
    assert_eq!(listed[0].path, "legacy/report.php");
    assert_eq!(listed[0].granted_by, "person");
    f.storage.close().await.unwrap();
}

#[tokio::test]
async fn an_ended_exception_is_shown_and_no_longer_given() {
    let f = Fixture::new().await;
    let dated = Some(ExceptionEnd::On("2099-01-31".into()));
    let worded = Some(ExceptionEnd::When("the new report is live".into()));
    f.grant("g1", exception("legacy/a/", dated.clone()))
        .await
        .unwrap();
    f.grant("g2", exception("legacy/b", worded.clone()))
        .await
        .unwrap();
    assert_eq!(f.told().await, ["legacy/a", "legacy/b"]);

    sqlx::query("UPDATE structure_exception SET last_day='2020-01-31' WHERE last_day IS NOT NULL")
        .execute(f.storage.reader())
        .await
        .unwrap();
    assert_eq!(f.told().await, ["legacy/b"]);
    let listed = f.listed().await;
    let states: Vec<_> = listed.iter().map(|exception| exception.state).collect();
    assert_eq!(states, [ExceptionState::Expired, ExceptionState::Granted]);
    assert_eq!(listed[1].ends, worded, "only the person can say it is met");

    let withdraw = |command: &str, id: &str| {
        let (command, id) = (command.to_owned(), id.to_owned());
        let (standards, project) = (f.standards.clone(), f.project.id.clone());
        async move { standards.withdraw_exception(command, &project, &id).await }
    };
    withdraw("w1", &listed[1].id).await.unwrap();
    withdraw("w1", &listed[1].id).await.unwrap();
    assert_eq!(f.told().await, Vec::<String>::new());
    assert_eq!(f.listed().await.len(), 1);
    assert!(matches!(
        withdraw("w2", "none").await,
        Err(StandardsError::Storage(StorageError::NotFound(_)))
    ));
    f.storage.close().await.unwrap();
}
