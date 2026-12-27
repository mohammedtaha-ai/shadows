//! A daemon that died between two steps, and the start after it.
//!
//! The operation is held at the step and never let go; a second service over the same rows and
//! folders is the next start.
use std::path::Path;
use std::slice::from_ref;

use core_workspaces::{
    ApplyOutcome, Held, Pause, Prepared, Step, Workspace, WorkspaceState, Workspaces,
    WorkspacesError,
};

use crate::support::{World, command, exists, git, read, theirs, thread, try_git, write};

impl World {
    async fn dies_opening(&self, step: Step) -> Pause {
        let pause = self.workspaces.hold_at(step);
        let (service, project) = (self.workspaces.clone(), self.project.id.clone());
        tokio::spawn(async move { service.open(&project, &thread("one"), &[]).await });
        pause.arrived().await;
        pause
    }

    async fn dies_applying(&self, prepared: &Prepared, step: Step) -> Pause {
        let pause = self.workspaces.hold_at(step);
        let (service, id) = (self.workspaces.clone(), prepared.id.clone());
        tokio::spawn(async move { service.apply("the-command".into(), &id).await });
        pause.arrived().await;
        pause
    }

    async fn dies_deleting(&self, work: &Workspace, step: Step) -> Pause {
        let pause = self.workspaces.hold_at(step);
        let (service, id) = (self.workspaces.clone(), work.id.clone());
        tokio::spawn(async move { service.delete("the-command".into(), &id, None).await });
        pause.arrived().await;
        pause
    }
}

#[tokio::test]
async fn recovery_does_not_remove_an_ignored_file_added_after_the_work_was_kept() {
    let world = World::new().await;
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    let _dead = world.dies_deleting(&work, Step::WorkKept).await;
    write(folder, "late.log", "new work\n");
    let service = world.restarted();
    let found = service.recover().await.unwrap();
    assert_eq!(found.failed.len(), 1, "{found:?}");
    assert_eq!(read(folder, "late.log"), "new work\n");
    assert_eq!(
        service.get(&work.id).await.unwrap().state,
        WorkspaceState::Open
    );
    is_settled(&service).await;
}

/// A second start finds nothing left to do.
async fn is_settled(service: &Workspaces) {
    let found = service.recover().await.unwrap();
    assert!(found.finished.is_empty(), "{found:?}");
    assert!(found.taken_back.is_empty(), "{found:?}");
    assert!(found.failed.is_empty(), "{found:?}");
}

#[tokio::test]
async fn an_opening_that_died_is_taken_back_whole_and_the_work_opens_again() {
    for step in [Step::OpenRecorded, Step::FolderMade] {
        let world = World::new().await;
        write(&world.top, "z.txt", "my edit\n");
        let before = theirs(&world.top);
        let _dead = world.dies_opening(step).await;

        let service = world.restarted();
        let found = service.recover().await.unwrap();
        assert_eq!(found.taken_back.len(), 1, "{step:?}");
        is_settled(&service).await;
        assert!(service.list(&world.project.id).await.unwrap().is_empty());
        let branches = git(&world.top, &["branch", "--list", "shadows/*"]);
        assert_eq!(branches, "", "{step:?}");
        assert_eq!(git(&world.top, &["worktree", "list"]).lines().count(), 1);
        assert_eq!(theirs(&world.top), before, "{step:?}");
        let opened = service.open(&world.project.id, &thread("one"), &[]).await;
        assert_eq!(opened.unwrap().workspace.state, WorkspaceState::Open);
    }
}

#[tokio::test]
async fn a_folder_somebody_else_made_is_never_removed() {
    let world = World::new().await;
    let _dead = world.dies_opening(Step::OpenRecorded).await;
    let rows = world.workspaces.list(&world.project.id).await.unwrap();
    let theirs_now = Path::new(&rows[0].folder);
    write(theirs_now, "precious.txt", "not Shadows'\n");
    let service = world.restarted();
    service.recover().await.unwrap();
    is_settled(&service).await;
    assert_eq!(read(theirs_now, "precious.txt"), "not Shadows'\n");
    assert!(service.list(&world.project.id).await.unwrap().is_empty());

    // Nor one that took the place of a work's folder, a repository of its own included.
    let opened = service.open(&world.project.id, &thread("two"), &[]).await;
    let work = opened.unwrap().workspace;
    let folder = Path::new(&work.folder);
    std::fs::remove_dir_all(folder).unwrap();
    write(folder, "precious.txt", "not Shadows'\n");
    git(folder, &["init", "-q"]);
    let refused = service.delete(command(), &work.id, None).await;
    assert!(matches!(refused, Err(WorkspacesError::NotOurFolder(_))));
    assert_eq!(read(folder, "precious.txt"), "not Shadows'\n");
}

#[tokio::test]
async fn an_apply_that_died_before_the_branch_moved_waits_again() {
    let world = World::new().await;
    write(&world.top, "notes.txt", "mine\n");
    let texts = [("a.txt", "the agent's\n"), ("new/b.txt", "new\n")];
    let work = world.done("one", &[], &texts).await;
    let prepared = world.prepared(&[&work]).await;
    let before = theirs(&world.top);
    let _dead = world.dies_applying(&prepared, Step::MoveRecorded).await;
    assert_eq!(world.now(&work).await.state, WorkspaceState::Applying);

    let service = world.restarted();
    let found = service.recover().await.unwrap();
    assert_eq!(found.taken_back, from_ref(&work.id));
    is_settled(&service).await;
    let now = service.get(&work.id).await.unwrap();
    assert_eq!(now.state, WorkspaceState::Ready);
    assert!(matches!(now.reason, Some(Held::Failed { .. })));
    assert_eq!(theirs(&world.top), before);
    assert!(now.applied_commit.is_none());
}

/// What Git leaves when it is stopped while it writes: files of the merge, one cut short, one
/// taken away and not written yet, and the index already changed for some.
#[tokio::test]
async fn files_git_left_half_changed_are_put_back_and_what_is_the_persons_is_not() {
    let world = World::new().await;
    write(&world.top, "notes.txt", "mine\n");
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    let long = "the agent's line\n".repeat(200);
    for name in ["a.txt", "m.txt", "z.txt", "src/lib.rs", "new/deep/b.txt"] {
        write(folder, name, &long);
    }
    std::fs::remove_file(folder.join("old/gone.txt")).unwrap();
    let work = world.finished(&work).await;
    let prepared = world.prepared(&[&work]).await;
    let before = theirs(&world.top);
    let _dead = world.dies_applying(&prepared, Step::MoveRecorded).await;

    let top = &world.top;
    write(top, "a.txt", &long);
    let blob = git(folder, &["rev-parse", "HEAD:a.txt"]);
    let entry = format!("100644,{blob},a.txt");
    git(top, &["update-index", "--cacheinfo", &entry]);
    write(top, "m.txt", &long[..700]);
    std::fs::remove_file(top.join("z.txt")).unwrap();
    std::fs::remove_dir_all(top.join("old")).unwrap();
    write(top, "new/deep/b.txt", &long[..10]);
    // After the crash the person opened this one, and saved it.
    let mine = format!("{long}and mine\n");
    write(top, "src/lib.rs", &mine);

    // Killed with the power, Git leaves its lock behind. It may be another program's, so it is
    // named and never removed.
    let lock = top.join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    let service = world.restarted();
    let found = service.recover().await.unwrap();
    assert!(found.failed[0].1.contains("index.lock"), "{found:?}");
    let now = service.get(&work.id).await.unwrap();
    assert_eq!(now.state, WorkspaceState::Applying);
    let message = found.failed[0].1.clone();
    assert_eq!(now.reason, Some(Held::Failed { message }));
    std::fs::remove_file(&lock).unwrap();
    let found = service.recover().await.unwrap();
    assert_eq!(found.taken_back, from_ref(&work.id), "{found:?}");
    is_settled(&service).await;
    assert_eq!(read(top, "src/lib.rs"), mine);
    let now = service.get(&work.id).await.unwrap();
    let files = vec!["src/lib.rs".to_string()];
    assert_eq!(now.reason, Some(Held::YourEdits { files }));
    git(top, &["checkout", "-q", "--", "src/lib.rs"]);
    assert_eq!(theirs(top), before);
}

/// The person put something of theirs where a file has to come back: it stays.
#[tokio::test]
async fn putting_back_never_removes_what_stands_in_a_files_place() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("m.txt", "the agent's\n")]).await;
    let prepared = world.prepared(&[&work]).await;
    let _dead = world.dies_applying(&prepared, Step::MoveRecorded).await;
    std::fs::remove_file(world.top.join("m.txt")).unwrap();
    write(&world.top, "m.txt/precious.txt", "mine\n");

    let service = world.restarted();
    let found = service.recover().await.unwrap();
    assert_eq!(found.failed.len(), 1, "{found:?}");
    assert_eq!(read(&world.top, "m.txt/precious.txt"), "mine\n");
    std::fs::rename(world.top.join("m.txt"), world.top.join("kept")).unwrap();
    let found = service.recover().await.unwrap();
    assert_eq!(found.taken_back, from_ref(&work.id), "{found:?}");
    assert_eq!(read(&world.top, "m.txt"), "m.txt one\nm.txt two\n");
    assert_eq!(read(&world.top, "kept/precious.txt"), "mine\n");
}

#[tokio::test]
async fn an_apply_that_died_after_the_branch_moved_is_applied() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let prepared = world.prepared(&[&work]).await;
    let _dead = world.dies_applying(&prepared, Step::BranchMoved).await;
    let before = theirs(&world.top);

    let service = world.restarted();
    let found = service.recover().await.unwrap();
    assert_eq!(found.finished, from_ref(&work.id));
    is_settled(&service).await;
    let now = service.get(&work.id).await.unwrap();
    assert_eq!(now.state, WorkspaceState::Applied);
    assert_eq!(now.applied_commit, Some(prepared.commit.clone()));
    assert_eq!(theirs(&world.top), before);
    // The one who asked sends the same command again, and learns that it was done.
    let again = service.apply("the-command".into(), &prepared.id).await;
    let commit = prepared.commit.clone();
    let works = vec![work.id.clone()];
    assert_eq!(again.unwrap(), ApplyOutcome::Applied { commit, works });
    assert_eq!(git(&world.top, &["for-each-ref", "refs/shadows"]), "");
}

/// The person renamed their branch before the next start.
#[tokio::test]
async fn an_apply_that_died_after_the_branch_moved_is_applied_under_the_branchs_new_name() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let prepared = world.prepared(&[&work]).await;
    let _dead = world.dies_applying(&prepared, Step::BranchMoved).await;
    git(&world.top, &["branch", "-m", "trunk"]);
    let before = theirs(&world.top);

    let service = world.restarted();
    service.recover().await.unwrap();
    let now = service.get(&work.id).await.unwrap();
    assert_eq!((now.state, now.reason), (WorkspaceState::Applied, None));
    assert_eq!(theirs(&world.top), before);
}

#[tokio::test]
async fn a_prepared_folder_left_behind_goes_and_the_work_still_waits() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let prepared = world.prepared(&[&work]).await;
    let pause = world.workspaces.hold_at(Step::PreparedFolderMade);
    let (service, id) = (world.workspaces.clone(), prepared.id.clone());
    tokio::spawn(async move { service.prepared_folder(&id).await });
    pause.arrived().await;
    assert_eq!(git(&world.top, &["worktree", "list"]).lines().count(), 3);

    let service = world.restarted();
    service.recover().await.unwrap();
    is_settled(&service).await;
    assert_eq!(git(&world.top, &["worktree", "list"]).lines().count(), 2);
    assert_eq!(git(&world.top, &["for-each-ref", "refs/shadows"]), "");
    assert_eq!(world.now(&work).await.state, WorkspaceState::Ready);
    let refused = service.apply(command(), &prepared.id).await;
    assert!(matches!(refused, Err(WorkspacesError::PrepareAgain(_))));
    assert!(exists(Path::new(&work.folder), "a.txt"));
}

#[tokio::test]
async fn a_deletion_that_died_anywhere_is_finished_with_all_it_held_kept() {
    let steps = [
        Step::DeleteRecorded,
        Step::WorkKept,
        Step::FolderAside,
        Step::FolderGone,
    ];
    for step in steps {
        let world = World::new().await;
        let before = theirs(&world.top);
        let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
        write(Path::new(&work.folder), "half.txt", "typed there\n");
        let _dead = world.dies_deleting(&work, step).await;

        let service = world.restarted();
        let found = service.recover().await.unwrap();
        assert_eq!(found.finished, from_ref(&work.id), "{step:?} {found:?}");
        is_settled(&service).await;
        let now = service.get(&work.id).await.unwrap();
        assert_eq!(now.state, WorkspaceState::Deleted);
        let deleted = now.deleted.unwrap();
        assert_eq!((deleted.files, deleted.commits), (1, 1), "{step:?}");
        let kept = deleted.kept_ref.unwrap();
        let show = |path: &str| git(&world.top, &["show", &format!("{kept}:{path}")]);
        assert_eq!(show("half.txt"), "typed there", "{step:?}");
        assert_eq!(show("a.txt"), "the agent's", "{step:?}");
        assert!(!Path::new(&work.folder).exists());
        let branch = try_git(&world.top, &["rev-parse", "-q", "--verify", &work.branch]);
        assert!(branch.is_err(), "{step:?}");
        assert_eq!(theirs(&world.top), before, "{step:?}");
        let again = service.delete("the-command".into(), &work.id, None).await;
        assert_eq!(again.unwrap().files, 1);
    }
}
