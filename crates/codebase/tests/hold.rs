//! What a hold reports: the project's own files that changed while it lived,
//! on a real folder under real git, with the project's watcher running.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use codebase::{
    ActiveHold, Asker, Changes, Codebase, CodebaseConfig, FileContent, FileSave, SaveOutcome,
};
use core_db::Storage;
use core_projects::{ProjectId, Projects};

/// A git repository with an ignore file and two committed files, as a
/// project whose worker has listed it once; the temporary folders come last.
async fn listed_project() -> (Codebase, ProjectId, tempfile::TempDir, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    std::fs::write(
        d.join(".gitignore"),
        "__pycache__/\n.pytest_cache/\n/out/*.exe\n",
    )
    .unwrap();
    std::fs::write(d.join("tracked.txt"), "one\n").unwrap();
    std::fs::write(d.join("gone.txt"), "soon gone\n").unwrap();
    std::fs::create_dir(d.join("report")).unwrap();
    std::fs::write(d.join("report/kept.txt"), "kept\n").unwrap();
    git(d, &["init", "-q"]);
    git(d, &["add", "."]);
    git(
        d,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            "init",
        ],
    );
    let (code, project, db) = listed_at(d).await;
    (code, project, dir, db)
}

/// The project of the folder `d`, listed once.
async fn listed_at(d: &Path) -> (Codebase, ProjectId, tempfile::TempDir) {
    let db = tempfile::tempdir().unwrap();
    let storage = Arc::new(
        Storage::open(&db.path().join("code.sqlite3"))
            .await
            .unwrap(),
    );
    let projects = Projects::new(storage.clone());
    let project = projects
        .create("hold".into(), "hold", "Hold", d.to_str().unwrap())
        .await
        .unwrap()
        .id;
    let code = Codebase::new(storage, projects);
    let config = CodebaseConfig::default();
    code.start(config).await.unwrap();
    code.refresh_inventory(Asker::Person(&project))
        .await
        .unwrap();
    (code, project, db)
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn write(dir: &Path, path: &str, text: &str) {
    let full = dir.join(path);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(full, text).unwrap();
}

/// Waits until `hold` reports every path of `want`, then a little longer so
/// a path that should be left out has had its chance to arrive.
async fn settled(hold: &ActiveHold, want: &[&str]) -> Vec<String> {
    let start = Instant::now();
    loop {
        let changed = hold.changed().await;
        if want.iter().all(|w| changed.iter().any(|c| c == w)) {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "{changed:?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    hold.changed().await
}

/// A tracked file modified, one deleted; next to them an ignored file, an
/// ignored folder, a created folder, and a file made and removed at once.
fn changes(d: &Path) {
    write(d, "tracked.txt", "two\n");
    std::fs::remove_file(d.join("gone.txt")).unwrap();
    write(d, "__pycache__/m.cpython-313.pyc", "\0");
    write(d, ".pytest_cache/v/cache/nodeids", "[]");
    write(d, "out/water.exe", "\0");
    std::fs::create_dir(d.join("made")).unwrap();
    write(d, "temp.txt", "brief");
    std::fs::remove_file(d.join("temp.txt")).unwrap();
}

#[tokio::test]
async fn a_hold_reports_only_project_files() {
    let (code, project, dir, _db) = listed_project().await;
    let hold = code.hold(&project).await;
    changes(dir.path());
    let changed = settled(&hold, &["gone.txt", "tracked.txt"]).await;
    assert_eq!(changed, ["gone.txt", "tracked.txt"]);
    drop(hold);
    code.shut_down_for_test().await;
}

#[tokio::test]
async fn every_reported_path_is_one_a_note_accepts() {
    let (code, project, dir, _db) = listed_project().await;
    let hold = code.hold(&project).await;
    changes(dir.path());
    write(dir.path(), "new/fresh.txt", "new\n");
    let changed = settled(&hold, &["gone.txt", "new/fresh.txt", "tracked.txt"]).await;
    assert!(!changed.is_empty());
    for path in &changed {
        let accepted = code.project_file(&project, path).await;
        assert!(accepted.is_ok(), "{path}: {accepted:?}");
    }
    drop(hold);
    code.shut_down_for_test().await;
}

#[tokio::test]
async fn a_claimed_path_goes_to_its_claiming_hold_only() {
    let (code, project, dir, _db) = listed_project().await;
    let planner = code.hold(&project).await;
    let executor = code
        .hold_claiming(&project, |path| path.starts_with("report/"))
        .await;
    write(dir.path(), "report/kept.txt", "changed\n");
    write(dir.path(), "outside.txt", "out of scope\n");
    let theirs = settled(&executor, &["outside.txt", "report/kept.txt"]).await;
    assert_eq!(theirs, ["outside.txt", "report/kept.txt"]);
    let ours = settled(&planner, &["outside.txt"]).await;
    assert_eq!(ours, ["outside.txt"]);
    drop((planner, executor));
    code.shut_down_for_test().await;
}

#[tokio::test]
async fn a_comparing_hold_leaves_out_a_file_rewritten_with_the_same_bytes() {
    let (code, project, dir, _db) = listed_project().await;
    let hold = code.hold_comparing(&project).await;
    // Rewritten with what it held: a regenerator that changed nothing.
    write(dir.path(), "report/kept.txt", "kept\n");
    write(dir.path(), "tracked.txt", "two\n");
    let changed = settled(&hold, &["tracked.txt"]).await;
    assert_eq!(changed, ["tracked.txt"]);
    drop(hold);
    code.shut_down_for_test().await;
}

#[tokio::test]
async fn a_change_is_the_owners_only_when_it_says_so() {
    let (code, project, dir, _db) = listed_project().await;
    let one = code.hold_comparing(&project).await;
    let two = code.hold_comparing(&project).await;
    write(dir.path(), "report/kept.txt", "changed\n");
    one.wrote(&[if cfg!(windows) {
        "Report/KEPT.txt".into()
    } else {
        "report/kept.txt".into()
    }]);
    // Rewritten by its owner with what it held.
    write(dir.path(), "gone.txt", "soon gone\n");
    one.wrote(&["gone.txt".into()]);
    let saved = FileSave {
        path: "person.txt".into(),
        base: None,
        text: "typed in the editor\n".into(),
    };
    code.save_file("save".into(), Asker::Person(&project), saved)
        .await
        .unwrap();
    write(dir.path(), "tracked.txt", "two\n");
    settled(&one, &["tracked.txt"]).await;

    let ours = one.changes(true).await;
    assert_eq!(ours.own, ["report/kept.txt"]);
    assert_eq!(ours.unknown, ["tracked.txt"]);
    let theirs = two.changes(true).await;
    assert_eq!(theirs.own, Vec::<String>::new());
    assert_eq!(theirs.unknown, ["tracked.txt"]);
    // It ran nothing that could have written a file without naming it.
    assert_eq!(two.changes(false).await, Changes::default());
    drop((one, two));
    code.shut_down_for_test().await;
}

/// The person saves `text` in the editor over what `path` holds now.
async fn saved_by_the_person(code: &Codebase, project: &ProjectId, path: &str, text: &str) {
    let opened = code.file(project, path).await.unwrap();
    let FileContent::Text { hash, .. } = opened.content else {
        panic!("{opened:?}");
    };
    let save = FileSave {
        path: path.into(),
        base: Some(hash),
        text: text.into(),
    };
    let saved = code.save_file(path.into(), Asker::Person(project), save);
    let saved = saved.await.unwrap();
    assert!(matches!(saved, SaveOutcome::Saved { .. }), "{saved:?}");
}

#[tokio::test]
async fn a_file_the_person_saved_too_is_not_the_owners_alone() {
    let (code, project, dir, _db) = listed_project().await;
    let hold = code.hold_comparing(&project).await;
    write(dir.path(), "tracked.txt", "the agent's\n");
    hold.wrote(&["tracked.txt".into()]);
    assert_eq!(hold.changes(false).await.own, ["tracked.txt"]);
    saved_by_the_person(&code, &project, "tracked.txt", "the person's\n").await;
    // Whoever of the two came first.
    saved_by_the_person(&code, &project, "gone.txt", "the person's\n").await;
    write(dir.path(), "gone.txt", "the agent's\n");
    hold.wrote(&["gone.txt".into()]);

    let changes = hold.changes(false).await;
    assert_eq!(changes.own, Vec::<String>::new());
    assert_eq!(changes.unknown, ["gone.txt", "tracked.txt"]);
    drop(hold);
    code.shut_down_for_test().await;
}

#[tokio::test]
async fn a_file_too_large_to_compare_is_nobodys_change() {
    let (code, project, dir, _db) = listed_project().await;
    let large = "x".repeat(1_100_000);
    write(dir.path(), "large.txt", &large);
    let hold = code.hold_comparing(&project).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    write(dir.path(), "large.txt", &large.replace('x', "y"));
    hold.wrote(&["large.txt".into()]);
    let changes = hold.changes(false).await;
    assert_eq!(changes.own, Vec::<String>::new());
    assert_eq!(changes.unknown, ["large.txt"]);
    drop(hold);
    code.shut_down_for_test().await;
}

#[tokio::test]
async fn a_file_ignored_by_the_repository_around_the_project_is_no_change() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    write(dir.path(), ".gitignore", "cache/\n");
    write(dir.path(), "app/main.txt", "one\n");
    let app = dir.path().join("app");
    let (code, project, _db) = listed_at(&app).await;
    let hold = code.hold_comparing(&project).await;
    write(&app, "cache/entry.txt", "made by a check\n");
    write(&app, "main.txt", "two\n");
    assert_eq!(settled(&hold, &["main.txt"]).await, ["main.txt"]);
    drop(hold);
    code.shut_down_for_test().await;
}

#[tokio::test]
async fn a_plain_hold_still_reports_a_same_bytes_rewrite() {
    let (code, project, dir, _db) = listed_project().await;
    let hold = code.hold(&project).await;
    write(dir.path(), "report/kept.txt", "kept\n");
    let changed = settled(&hold, &["report/kept.txt"]).await;
    assert_eq!(changed, ["report/kept.txt"]);
    drop(hold);
    code.shut_down_for_test().await;
}
