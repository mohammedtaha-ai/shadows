//! A project nobody read is not planned, and a reading that breaks off costs nothing twice.
use std::sync::Arc;

use core_db::{CommandContext, Storage};
use core_intake::{
    AreaReport, Begin, IntakeChoice, IntakeError, IntakeRecord, IntakeReport, IntakeState,
    ReaderChoice, ReadingState, Settled,
};
use core_projects::{ProjectId, Projects};

struct Fixture {
    storage: Arc<Storage>,
    record: IntakeRecord,
    project: ProjectId,
    _tmp: tempfile::TempDir,
}

fn command(id: &str) -> CommandContext {
    CommandContext::user(id.into(), "test", serde_json::json!({}))
}

impl Fixture {
    /// A project whose index holds `files` source files in each of three folders.
    async fn with(files: usize) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Arc::new(Storage::open(&tmp.path().join("s.db")).await.unwrap());
        let folder = tmp.path().to_str().unwrap();
        let project = Projects::new(storage.clone())
            .create("p".into(), "old", "Old", folder)
            .await
            .unwrap()
            .id;
        let id = project.as_str().to_string();
        storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    for at in 0..files * 3 {
                        let path = format!("{}/f{at}.py", ["api", "jobs", "web"][at % 3]);
                        sqlx::query(
                            "INSERT INTO code_file
                               (project_id, path_key, path, size, modified_ms, language)
                             VALUES (?, ?, ?, 4000, 1, 'python')",
                        )
                        .bind(&id)
                        .bind(&path)
                        .bind(&path)
                        .execute(&mut *conn)
                        .await?;
                    }
                    Ok(())
                })
            })
            .await
            .unwrap();
        Self {
            record: IntakeRecord::new(storage.clone()),
            storage,
            project,
            _tmp: tmp,
        }
    }

    async fn state(&self) -> IntakeState {
        self.record.view(&self.project, false).await.unwrap().state
    }

    async fn may_plan(&self, planned: bool) -> bool {
        let mut conn = self.storage.reader().acquire().await.unwrap();
        match IntakeRecord::require_known_in(&mut conn, &self.project, planned).await {
            Ok(()) => true,
            Err(IntakeError::NotYet(_)) => false,
            Err(error) => panic!("{error}"),
        }
    }

    async fn begin(&self, id: &str) {
        let reader = ReaderChoice {
            harness: "claude-code".into(),
            model: "small".into(),
            effort: None,
        };
        let begin = Begin {
            reader,
            thread: None,
        };
        self.record
            .begin(command(id), &self.project, begin, false)
            .await
            .unwrap();
    }
}

fn found(purpose: &str) -> AreaReport {
    serde_json::from_value(serde_json::json!({ "purpose": purpose })).unwrap()
}

#[tokio::test]
async fn a_new_project_and_a_planned_one_owe_nothing() {
    let new = Fixture::with(2).await;
    assert_eq!(new.state().await, IntakeState::Known);
    assert!(new.may_plan(false).await);

    let old = Fixture::with(20).await;
    assert_eq!(old.state().await, IntakeState::Offered);
    assert!(!old.may_plan(false).await);
    assert!(old.may_plan(true).await, "a plan of ours means we know it");
    let skip = old.record.skip(command("s"), &old.project, false).await;
    assert!(skip.unwrap().is_empty());
    assert!(old.may_plan(false).await);
}

#[tokio::test]
async fn a_reading_that_breaks_off_goes_on_with_only_what_is_left() {
    let f = Fixture::with(20).await;
    f.begin("one").await;
    let first = f.record.claim(&f.project, 2).await.unwrap().unwrap();
    let second = f.record.claim(&f.project, 2).await.unwrap().unwrap();
    assert!(f.record.claim(&f.project, 2).await.unwrap().is_none());

    f.record
        .keep_area_report(&first.thread, &found("the api"))
        .await
        .unwrap();
    let settled = f.record.settle(&f.project, &first.thread, None).await;
    assert_eq!(settled.unwrap(), Settled::More);

    // The daemon ends here with the second in a reader's hands.
    f.record.recover().await.unwrap();
    assert_eq!(f.state().await, IntakeState::Stopped);
    assert!(!f.may_plan(false).await);
    let late = f.record.settle(&f.project, &second.thread, None).await;
    assert_eq!(late.unwrap(), Settled::Gone);

    f.begin("two").await;
    let mut last = Settled::More;
    while let Some(claimed) = f.record.claim(&f.project, 1).await.unwrap() {
        assert_ne!(
            claimed.number, first.number,
            "what was read is not read again"
        );
        let why = Some("it broke".to_string());
        last = f
            .record
            .settle(&f.project, &claimed.thread, why)
            .await
            .unwrap();
    }
    assert!(matches!(last, Settled::Last { told: 1, .. }));
    let view = f.record.view(&f.project, false).await.unwrap();
    assert_eq!(view.state, IntakeState::Report);
    assert_eq!(view.areas[0].state, ReadingState::Read);
    assert_eq!(view.areas[1].reason.as_deref(), Some("it broke"));

    let report = IntakeReport {
        what_it_is: "An old thing".into(),
        how_it_is_divided: "By folder".into(),
        good: vec![],
        wrong: vec![],
        fits: None,
        advises: None,
        candidates: vec![],
        written_at: Storage::now(),
    };
    f.record
        .keep_report(command("r"), &f.project, &report)
        .await
        .unwrap();
    assert_eq!(f.state().await, IntakeState::Choice);
    assert!(!f.may_plan(false).await);
    f.record
        .choose(command("c"), &f.project, IntakeChoice::Keep)
        .await
        .unwrap();
    assert_eq!(f.state().await, IntakeState::Recording);
    assert!(f.may_plan(false).await);
}
