//! A run on a work's folder without the work's changes, and the folder after it: whole, whatever
//! happened meanwhile.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use core_workspaces::{STANDS_IN, StaysIn, Step, Without, Workspace};
use tokio::sync::Notify;

use crate::support::{World, commit_all, exists, files, git, read, thread, write};

/// What a run puts in place of `src/new/made.js`.
fn stand_in() -> String {
    format!("// {STANDS_IN}\nexport const made = nothing;\n")
}

/// What the work changed, with what stands in for it when that is not the base's; its test is
/// never named for a run.
fn changed() -> BTreeMap<String, Option<String>> {
    let plain = ["a.txt", "old/gone.txt", "src/lib.rs", "src/new/one.txt"];
    let mut changed: BTreeMap<_, _> = plain.map(|path| (path.to_string(), None)).into();
    changed.insert("src/new/made.js".into(), Some(stand_in()));
    changed
}

impl World {
    /// A work whose agent changed two files, removed one with its folder, made two in a new
    /// folder, and wrote a test; all of it committed.
    async fn built(&self) -> (Workspace, String) {
        let owner = thread("one");
        let opened = self.workspaces.open(&self.project.id, &owner, &[]);
        let work = opened.await.unwrap().workspace;
        let folder = Path::new(&work.folder);
        write(folder, "a.txt", "a.txt one\na.txt two, by the work\n");
        // Line ends as the agent left them, which Git would not write.
        write(folder, "src/lib.rs", "one by the work\r\ntwo\n");
        write(folder, "src/new/one.txt", "new\n");
        write(folder, "src/new/made.js", "export const made = 1;\n");
        write(folder, "src/lib_test.rs", "a test\n");
        std::fs::remove_dir_all(folder.join("old")).unwrap();
        let commit = commit_all(folder, "the work");
        self.workspaces
            .keep_agent_work(&work.id, "Agent")
            .await
            .unwrap();
        // Ignored, and nobody's to touch.
        write(folder, "target/built.txt", "installed\n");
        (work, commit)
    }

    /// Runs `meanwhile` on the folder while the work's changes are out of it.
    async fn without(
        &self,
        work: &Workspace,
        commit: &str,
        meanwhile: impl FnOnce(&Path) + Send + 'static,
    ) -> Without<()> {
        let folder = work.folder.clone();
        let loan = self.workspaces.lend(&work.id).await.unwrap().unwrap();
        let ran = loan.without(commit, changed(), move |_| async move {
            meanwhile(Path::new(&folder));
        });
        ran.await.unwrap()
    }
}

/// Where the work's own files wait meanwhile.
fn aside(work: &Workspace) -> PathBuf {
    PathBuf::from(format!("{}.without", work.folder))
}

#[tokio::test]
async fn a_run_sees_the_base_beside_the_tests_and_the_folder_is_whole_after_it() {
    let world = World::new().await;
    let (work, commit) = world.built().await;
    let folder = Path::new(&work.folder);
    let before = files(folder);
    let ran = world.without(&work, &commit, |folder| {
        assert_eq!(read(folder, "a.txt"), "a.txt one\na.txt two\n");
        assert_eq!(
            read(folder, "src/lib.rs"),
            "src/lib.rs one\nsrc/lib.rs two\n"
        );
        assert_eq!(read(folder, "old/gone.txt"), "to be removed\n");
        assert!(!exists(folder, "src/new/one.txt"));
        assert_eq!(read(folder, "src/new/made.js"), stand_in());
        assert_eq!(read(folder, "src/lib_test.rs"), "a test\n");
        assert_eq!(read(folder, "target/built.txt"), "installed\n");
    });
    let changed = Vec::new();
    assert_eq!(ran.await, Without::Ran { said: (), changed });
    assert_eq!(files(folder), before);
    assert_eq!(git(folder, &["status", "--porcelain"]), "");
    assert!(!aside(&work).exists());
}

#[tokio::test]
async fn what_the_person_writes_meanwhile_stays_and_the_works_change_comes_back_to_it() {
    let lines = |second: &str, last: &str| format!("1\n{second}\n3\n4\n5\n6\n7\n{last}\n");
    let world = World::with("repo", "", |top| {
        write(top, "a.txt", &lines("2", "8"));
        write(top, "src/lib.rs", "one\n");
        write(top, "old/gone.txt", "to be removed\n");
        commit_all(top, "first");
    });
    let world = world.await;
    let (work, _) = world.built().await;
    let folder = Path::new(&work.folder);
    write(folder, "a.txt", &lines("2 by the work", "8"));
    let commit = commit_all(folder, "more of the work");

    let person = lines("2", "8 by the person");
    let ran = world.without(&work, &commit, move |folder| {
        write(folder, "a.txt", &person);
        write(folder, "src/lib.rs", "one by the person\n");
        write(folder, "old/gone.txt", "kept by the person\n");
        write(folder, "note.txt", "the person's\n");
    });
    let changed = ["a.txt", "old/gone.txt", "src/lib.rs"].map(String::from);
    let changed = changed.to_vec();
    assert_eq!(ran.await, Without::Ran { said: (), changed });
    // Both changes of one file, where Git can combine them.
    let both = lines("2 by the work", "8 by the person");
    assert_eq!(read(folder, "a.txt"), both);
    // Where it cannot, what the person wrote: the work's version is in its commit.
    assert_eq!(read(folder, "src/lib.rs"), "one by the person\n");
    assert_eq!(read(folder, "old/gone.txt"), "kept by the person\n");
    assert_eq!(read(folder, "note.txt"), "the person's\n");
    assert_eq!(read(folder, "src/new/one.txt"), "new\n");
    let of_work = git(folder, &["show", &format!("{commit}:src/lib.rs")]);
    assert!(of_work.starts_with("one by the work"));
}

#[tokio::test]
async fn whoever_wants_the_folder_gets_it_whole_and_no_file_of_the_base_becomes_work() {
    let world = World::new().await;
    let (work, commit) = world.built().await;
    let folder = Path::new(&work.folder);
    let before = files(folder);
    let loan = world.workspaces.lend(&work.id).await.unwrap().unwrap();
    assert!(world.workspaces.lend(&work.id).await.unwrap().is_none());
    let out = Arc::new(Notify::new());
    let told = out.clone();
    let commit_of_run = commit.clone();
    let run = tokio::spawn(async move {
        let run = loan.without(&commit_of_run, changed(), move |mut asked| async move {
            told.notify_one();
            asked.wait().await;
            asked.is_asked()
        });
        run.await.unwrap()
    });
    out.notified().await;
    assert!(!exists(folder, "src/new/one.txt"));
    // To the person's own look at the work, nothing is changed.
    let seen = world.workspaces.changes(&work.id).await.unwrap();
    assert_eq!(seen.uncommitted, Vec::<String>::new());

    let made = world.workspaces.keep_person_work(&work.id).await.unwrap();
    assert_eq!(made, None);
    let changed = Vec::new();
    assert_eq!(
        run.await.unwrap(),
        Without::Ran {
            said: true,
            changed
        }
    );
    assert_eq!(files(folder), before);
    assert_eq!(git(folder, &["rev-parse", "HEAD"]), commit);
}

#[tokio::test]
async fn a_daemon_that_died_in_the_middle_leaves_a_folder_the_next_start_makes_whole() {
    // In the middle of the move, in the run, and in a run whose files somebody deleted since.
    for (in_the_run, lost) in [(false, false), (true, false), (true, true)] {
        let world = World::new().await;
        let (work, commit) = world.built().await;
        let folder = Path::new(&work.folder);
        let mut before = files(folder);
        let loan = world.workspaces.lend(&work.id).await.unwrap().unwrap();
        if in_the_run {
            let out = Arc::new(Notify::new());
            let told = out.clone();
            tokio::spawn(async move {
                let run = loan.without(&commit, changed(), move |_| async move {
                    told.notify_one();
                    std::future::pending::<()>().await;
                });
                run.await
            });
            out.notified().await;
            assert_eq!(read(folder, "a.txt"), "a.txt one\na.txt two\n");
        } else {
            let pause = world.workspaces.hold_at(Step::ChangesOut);
            tokio::spawn(async move { loan.without(&commit, changed(), |_| async {}).await });
            pause.arrived().await;
            assert!(!exists(folder, "a.txt"));
        }
        if lost {
            std::fs::remove_dir_all(aside(&work)).unwrap();
        }
        // The person writes in it before Shadows is started again.
        write(folder, "note.txt", "the person's\n");
        before.insert("note.txt".into(), Some(b"the person's\n".to_vec()));

        let service = world.restarted();
        let found = service.recover().await.unwrap();
        assert_eq!(
            found.taken_back,
            std::slice::from_ref(&work.id),
            "{found:?}"
        );
        assert!(found.failed.is_empty(), "{found:?}");
        assert_eq!(files(folder), before);
        assert!(!aside(&work).exists());
        let again = service.recover().await.unwrap();
        assert!(again.taken_back.is_empty() && again.finished.is_empty());
    }
}

#[tokio::test]
async fn the_changes_stay_where_taking_them_out_could_cost_somebody_something() {
    let world = World::new().await;
    let (work, commit) = world.built().await;
    let folder = Path::new(&work.folder);
    let stays = |why, files: &[&str]| Without::Stays {
        why,
        files: files.iter().map(|file| file.to_string()).collect(),
    };
    let nothing = |_: &Path| unreachable!("it does not run");

    write(folder, "a.txt", "not committed\n");
    let before = files(folder);
    let ran = world.without(&work, &commit, nothing).await;
    assert_eq!(ran, stays(StaysIn::Unsaved, &["a.txt"]));
    git(folder, &["checkout", "-q", "--", "a.txt"]);

    let earlier = git(folder, &["rev-parse", "HEAD~1"]);
    let ran = world.without(&work, &earlier, nothing).await;
    assert_eq!(ran, stays(StaysIn::Moved, &[]));

    let taken = world.workspaces.take_over("mine".into(), &work.id).await;
    taken.unwrap();
    let ran = world.without(&work, &commit, nothing).await;
    assert_eq!(ran, stays(StaysIn::NotWorkedOn, &[]));
    assert_eq!(files(folder).len(), before.len());
}

/// The work took a file out of Git and ignores it since, as one does with a file of secrets.
#[tokio::test]
async fn a_file_that_git_no_longer_knows_is_not_written_over() {
    let world = World::new().await;
    let (work, _) = world.built().await;
    let folder = Path::new(&work.folder);
    write(folder, ".gitignore", "*.log\n.env\ntarget/\nold/\n");
    write(folder, "old/gone.txt", "in no commit\n");
    let commit = commit_all(folder, "no longer in Git");
    let before = files(folder);
    let ran = world.without(&work, &commit, |_| unreachable!("it does not run"));
    let stays = Without::Stays {
        why: StaysIn::Unsaved,
        files: vec!["old/gone.txt".into()],
    };
    assert_eq!(ran.await, stays);
    assert_eq!(files(folder), before);
}

#[tokio::test]
async fn what_somebody_saves_as_the_files_are_taken_is_not_written_over() {
    let world = World::new().await;
    let (work, commit) = world.built().await;
    let folder = Path::new(&work.folder);
    let loan = world.workspaces.lend(&work.id).await.unwrap().unwrap();
    let pause = world.workspaces.hold_at(Step::ChangesOut);
    let run = async move {
        let ran = loan.without(&commit, changed(), |_| async {
            unreachable!("it does not run")
        });
        ran.await
    };
    let ran: tokio::task::JoinHandle<Result<Without<()>, _>> = tokio::spawn(run);
    pause.arrived().await;
    write(folder, "a.txt", "saved by the person\n");
    pause.go();
    let ran = ran.await.unwrap().unwrap();
    assert!(matches!(ran, Without::Stays { .. }), "{ran:?}");
    assert_eq!(read(folder, "a.txt"), "saved by the person\n");
    assert_eq!(read(folder, "src/new/one.txt"), "new\n");
}

#[tokio::test]
async fn a_file_removed_during_a_run_comes_back_and_is_named() {
    let world = World::new().await;
    let (work, commit) = world.built().await;
    let folder = Path::new(&work.folder);
    let before = files(folder);
    // One that the run saw, and one of the work's own where it waits.
    let waits = aside(&work).join("work/src/new/one.txt");
    let ran = world.without(&work, &commit, move |folder| {
        std::fs::remove_file(folder.join("a.txt")).unwrap();
        std::fs::remove_file(waits).unwrap();
    });
    let changed = vec!["a.txt".to_string()];
    assert_eq!(ran.await, Without::Ran { said: (), changed });
    assert_eq!(files(folder), before);
}

#[tokio::test]
async fn a_stop_once_the_files_are_back_undoes_nothing_the_person_did_since() {
    let world = World::new().await;
    let (work, commit) = world.built().await;
    let folder = Path::new(&work.folder);
    let loan = world.workspaces.lend(&work.id).await.unwrap().unwrap();
    let pause = world.workspaces.hold_at(Step::ChangesBack);
    tokio::spawn(async move { loan.without(&commit, changed(), |_| async {}).await });
    pause.arrived().await;
    // The person puts the earlier text back, and removes a file of the work.
    write(folder, "a.txt", "a.txt one\na.txt two\n");
    std::fs::remove_file(folder.join("src/new/one.txt")).unwrap();
    let before = files(folder);
    let found = world.restarted().recover().await.unwrap();
    assert!(found.failed.is_empty(), "{found:?}");
    assert_eq!(files(folder), before);
}

/// A program that holds a file for a moment, as an editor or a scanner does.
#[cfg(windows)]
#[tokio::test]
async fn a_file_a_program_holds_comes_back_once_it_is_free() {
    use std::os::windows::fs::OpenOptionsExt;
    let world = World::new().await;
    let (work, commit) = world.built().await;
    let folder = Path::new(&work.folder);
    let before = files(folder);
    let ran = world.without(&work, &commit, |folder| {
        let mut open = std::fs::File::options();
        let held = open.read(true).share_mode(1).open(folder.join("a.txt"));
        let held = held.unwrap();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(900));
            drop(held);
        });
    });
    let changed = Vec::new();
    assert_eq!(ran.await, Without::Ran { said: (), changed });
    assert_eq!(files(folder), before);
}
