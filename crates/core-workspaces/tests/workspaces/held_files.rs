//! Files another program holds open, as an editor, a server or a virus scanner does on Windows.
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use core_workspaces::{ApplyOutcome, Held, Step, UndoOutcome, WorkspaceState, WorkspacesError};

use crate::support::{World, command, commit_all, git, read, theirs, write};

const READ: u32 = 1;
const READ_WRITE: u32 = 3;

/// Opens the file as a program that lets nobody remove it.
fn hold(folder: &Path, path: &str, share: u32) -> File {
    let at = folder.join(path);
    let options = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(share)
        .open(at);
    options.unwrap()
}

fn in_use(files: &[&str]) -> Held {
    let files = files.iter().map(|file| file.to_string()).collect();
    Held::FilesInUse { files }
}

/// A work that changes, adds and removes files around `m.txt`, in the order Git writes them.
async fn wide(world: &World) -> core_workspaces::Workspace {
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    for name in ["a.txt", "m.txt", "z.txt", "new/deep/file.txt", "src/lib.rs"] {
        write(folder, name, "the agent's\n");
    }
    std::fs::remove_file(folder.join("old/gone.txt")).unwrap();
    world.finished(&work).await
}

#[tokio::test]
async fn an_apply_refuses_before_anything_changes_and_works_once_the_file_is_free() {
    let world = World::new().await;
    let work = wide(&world).await;
    let prepared = world.prepared(&[&work]).await;
    let before = theirs(&world.top);
    for share in [READ, READ_WRITE] {
        let held = hold(&world.top, "m.txt", share);
        let reason = in_use(&["m.txt"]);
        assert_eq!(world.apply(&prepared).await, ApplyOutcome::Held { reason });
        drop(held);
        assert_eq!(theirs(&world.top), before);
    }
    let now = world.now(&work).await;
    assert_eq!(now.state, WorkspaceState::Ready);
    assert_eq!(now.reason, Some(in_use(&["m.txt"])));

    let applied = world.apply(&prepared).await;
    assert!(
        matches!(applied, ApplyOutcome::Applied { .. }),
        "{applied:?}"
    );
    assert_eq!(read(&world.top, "m.txt"), "the agent's\n");
    let now = world.now(&work).await;
    assert_eq!((now.state, now.reason), (WorkspaceState::Applied, None));
}

#[tokio::test]
async fn when_git_stops_half_way_every_file_is_put_back_and_no_other_is_touched() {
    // With the person's own line ends too, which Git changes when it writes a file.
    for line_ends in ["false", "true"] {
        let world = World::new().await;
        git(&world.top, &["config", "core.autocrlf", line_ends]);
        write(&world.top, "notes.txt", "mine\n");
        write(&world.top, "old/x.log", "mine\n");
        write(&world.top, "target/new/out.bin", "mine\n");
        git(&world.top, &["config", "user.nickname", "me"]);
        let work = wide(&world).await;
        let prepared = world.prepared(&[&work]).await;
        let before = theirs(&world.top);

        // The hold comes after every file was found free.
        let pause = world.workspaces.hold_at(Step::MoveRecorded);
        let service = world.workspaces.clone();
        let id = prepared.id.clone();
        let applying = tokio::spawn(async move { service.apply(command(), &id).await });
        pause.arrived().await;
        let held = hold(&world.top, "m.txt", READ);
        pause.go();
        let outcome = applying.await.unwrap().unwrap();
        let reason = in_use(&["m.txt"]);
        assert_eq!(outcome, ApplyOutcome::Held { reason });
        drop(held);
        if line_ends == "false" {
            assert_eq!(theirs(&world.top), before);
        }
        let status = git(&world.top, &["status", "--porcelain", "-uall"]);
        assert_eq!(status, "?? notes.txt");
        assert_eq!(world.head(), prepared.head);
        assert_eq!(world.now(&work).await.state, WorkspaceState::Ready);

        let applied = world.apply(&prepared).await;
        assert!(
            matches!(applied, ApplyOutcome::Applied { .. }),
            "{applied:?}"
        );
        assert_eq!(read(&world.top, "notes.txt"), "mine\n");
        assert_eq!(read(&world.top, "old/x.log"), "mine\n");
    }
}

/// Half way through, a file is already a folder, a folder already a file, and a name has lost
/// the case it had.
#[tokio::test]
async fn names_that_change_their_kind_or_case_are_put_back_too() {
    let world = World::new().await;
    write(&world.top, "dir/one.txt", "one\n");
    write(&world.top, "Name.txt", "name\n");
    commit_all(&world.top, "more");
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    std::fs::remove_file(folder.join("a.txt")).unwrap();
    write(folder, "a.txt/inside.txt", "inside\n");
    std::fs::remove_dir_all(folder.join("dir")).unwrap();
    write(folder, "dir", "a file now\n");
    git(folder, &["mv", "Name.txt", "name.txt"]);
    write(folder, "name.txt", "name changed\n");
    write(folder, "m.txt", "the agent's\n");
    let work = world.finished(&work).await;
    let prepared = world.prepared(&[&work]).await;
    let before = theirs(&world.top);

    let pause = world.workspaces.hold_at(Step::MoveRecorded);
    let (service, id) = (world.workspaces.clone(), prepared.id.clone());
    let applying = tokio::spawn(async move { service.apply(command(), &id).await });
    pause.arrived().await;
    let held = hold(&world.top, "m.txt", READ);
    pause.go();
    let reason = in_use(&["m.txt"]);
    let outcome = applying.await.unwrap().unwrap();
    assert_eq!(outcome, ApplyOutcome::Held { reason });
    drop(held);
    assert_eq!(theirs(&world.top), before);

    let applied = world.apply(&prepared).await;
    assert!(
        matches!(applied, ApplyOutcome::Applied { .. }),
        "{applied:?}"
    );
    assert_eq!(read(&world.top, "a.txt/inside.txt"), "inside\n");
}

#[tokio::test]
async fn an_undo_that_stops_half_way_is_put_back_too() {
    let world = World::new().await;
    let work = wide(&world).await;
    world.applied(&work).await;
    write(&world.top, "notes.txt", "mine\n");
    let before = theirs(&world.top);
    let pause = world.workspaces.hold_at(Step::MoveRecorded);
    let (service, id) = (world.workspaces.clone(), work.id.clone());
    let undoing = tokio::spawn(async move { service.undo(command(), &id).await });
    pause.arrived().await;
    let held = hold(&world.top, "m.txt", READ);
    pause.go();
    let reason = in_use(&["m.txt"]);
    let outcome = undoing.await.unwrap().unwrap();
    assert_eq!(outcome, UndoOutcome::Held { reason });
    drop(held);
    assert_eq!(theirs(&world.top), before);
    let now = world.now(&work).await;
    assert_eq!((now.state, now.reason), (WorkspaceState::Applied, None));
    let undone = world.workspaces.undo(command(), &work.id).await.unwrap();
    assert!(matches!(undone, UndoOutcome::Undone { .. }));
}

/// The file Git did change is held before it can be put back: the work says so, and the next
/// step puts it back.
#[tokio::test]
async fn a_file_that_cannot_be_put_back_yet_is_named_and_put_back_later() {
    let world = World::new().await;
    let work = wide(&world).await;
    let prepared = world.prepared(&[&work]).await;
    let before = theirs(&world.top);
    let pause = world.workspaces.hold_at(Step::MoveRecorded);
    let (service, id) = (world.workspaces.clone(), prepared.id.clone());
    tokio::spawn(async move { service.apply(command(), &id).await });
    pause.arrived().await;
    // The daemon died there, with Git part of the way through.
    write(&world.top, "a.txt", "the agent's\n");
    let held = hold(&world.top, "a.txt", READ);

    let service = world.restarted();
    let found = service.recover().await.unwrap();
    assert_eq!(found.failed.len(), 1);
    assert!(found.failed[0].1.contains("a.txt"), "{found:?}");
    let now = service.get(&work.id).await.unwrap();
    assert_eq!(now.state, WorkspaceState::Applying);
    let refused = service.apply(command(), &prepared.id).await;
    assert!(matches!(refused, Err(WorkspacesError::Unfinished { .. })));

    drop(held);
    let applied = service.apply(command(), &prepared.id).await.unwrap();
    assert!(
        matches!(applied, ApplyOutcome::Applied { .. }),
        "{applied:?}"
    );
    assert_ne!(theirs(&world.top), before);
}

#[tokio::test]
async fn a_program_working_in_the_folder_stops_its_deletion_whole() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let folder = Path::new(&work.folder);
    write(folder, "half.txt", "typed there\n");
    let before = theirs(folder);
    let held = hold(folder, "a.txt", READ);
    let refused = world.workspaces.delete(command(), &work.id, false).await;
    assert!(matches!(refused, Err(WorkspacesError::FolderInUse(_))));
    drop(held);
    assert_eq!(theirs(folder), before);
    assert_eq!(world.now(&work).await.state, WorkspaceState::Ready);
    let deleted = world.workspaces.delete(command(), &work.id, false).await;
    let deleted = deleted.unwrap();
    assert_eq!((deleted.files, deleted.commits), (1, 1));
}
