//! Opening a work's folder, in every kind of place a project can be.
use std::path::Path;

use core_workspaces::{WorkOwner, WorkspaceState, WorkspacesError, Writer};
use tempfile::TempDir;

use crate::support::{
    World, command, commit_all, exists, files, git, init, read, theirs, thread, try_git, write,
};

#[tokio::test]
async fn a_work_gets_its_own_folder_and_the_person_is_told_what_is_not_in_it() {
    let world = World::new().await;
    write(&world.top, "a.txt", "an edit of mine\n");
    write(&world.top, "notes.txt", "not known to git\n");
    write(&world.top, ".env", "SECRET=1\n");
    write(&world.top, "local.log", "x\n");
    write(&world.top, "target/out.bin", "x\n");
    let carry = vec![".env".to_string(), "a.txt".into(), "nowhere".into()];
    let service = &world.workspaces;
    let set = service.set_carry(command(), &world.project.id, carry);
    set.await.unwrap();
    let before = theirs(&world.top);

    let owner = thread("one");
    let opened = service.open(&world.project.id, &owner, &[]).await.unwrap();
    let work = opened.workspace;
    let folder = Path::new(&work.folder);

    assert_eq!(work.state, WorkspaceState::Open);
    assert_eq!(work.base, world.head());
    assert!(folder.starts_with(world.root()), "{}", folder.display());
    // An agent's program names its transcript after this text, so one more separator loses it.
    assert!(!work.folder.ends_with(['/', '\\']), "{}", work.folder);
    assert_eq!(read(folder, "a.txt"), "a.txt one\na.txt two\n");
    // Copied because the person named it and Git ignores it; `a.txt` is not ignored.
    assert_eq!(read(folder, ".env"), "SECRET=1\n");
    assert_eq!(opened.unseen, ["a.txt", "notes.txt"]);
    assert_eq!(opened.missing, ["local.log", "target/"]);
    assert_eq!(theirs(&world.top), before);

    // The same work is the same folder, whoever asks and however often.
    let again = service.open(&world.project.id, &owner, &[]).await.unwrap();
    assert_eq!(again.workspace.id, work.id);
    let found = service.folder_of(&owner).await.unwrap().unwrap();
    assert_eq!(found, folder);
    assert_eq!(service.folder_of(&thread("other")).await.unwrap(), None);
    assert_eq!(service.list(&world.project.id).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_folder_that_is_gone_is_an_error_and_never_the_persons_folder() {
    let world = World::new().await;
    let work = world.work("one", &[]).await;
    std::fs::remove_dir_all(&work.folder).unwrap();
    let found = world.workspaces.folder_of(&work.owner).await;
    assert!(matches!(found, Err(WorkspacesError::FolderGone(_))));
    let again = world.workspaces.open(&world.project.id, &work.owner, &[]);
    assert!(matches!(again.await, Err(WorkspacesError::FolderGone(_))));
}

#[tokio::test]
async fn a_project_without_git_or_without_a_commit_is_refused_and_left_alone() {
    let tmp = TempDir::new().unwrap();
    let plain = dunce::canonicalize(tmp.path()).unwrap().join("plain");
    write(&plain, "a.txt", "mine\n");
    let world = World::open(tmp, plain, "").await;
    let refused = world.open_work("one", &[]).await;
    assert!(matches!(refused, Err(WorkspacesError::NotGit)));
    let refused = world.workspaces.cannot_carry(&world.project.id, &[]).await;
    assert!(matches!(refused, Err(WorkspacesError::NotGit)));
    assert_eq!(files(&world.top).len(), 1);

    let world = World::with("empty", "", |top| write(top, "a.txt", "mine\n")).await;
    let before = theirs(&world.top);
    let refused = world.open_work("one", &[]).await;
    assert!(matches!(refused, Err(WorkspacesError::NoCommit)));
    let refused = world.workspaces.cannot_carry(&world.project.id, &[]).await;
    assert!(matches!(refused, Err(WorkspacesError::NoCommit)));
    assert_eq!(theirs(&world.top), before);
    assert!(
        world
            .workspaces
            .list(&world.project.id)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn no_work_opens_inside_the_project_itself() {
    let world = World::new().await;
    let inside = World::service(&world.storage, world.top.join("target/data"));
    let opened = inside.open(&world.project.id, &thread("one"), &[]).await;
    assert!(matches!(opened, Err(WorkspacesError::CannotOpen(_))));
    assert!(inside.list(&world.project.id).await.unwrap().is_empty());
    assert_eq!(git(&world.top, &["worktree", "list"]).lines().count(), 1);
}

#[tokio::test]
async fn a_project_in_a_subfolder_works_in_that_subfolder() {
    let world = World::with("mono", "apps/web", |top| {
        write(top, "root.txt", "root\n");
        write(top, "apps/web/page.txt", "page\n");
        commit_all(top, "first");
    })
    .await;
    write(&world.top, "apps/web/page.txt", "my edit\n");
    write(&world.top, "root.txt", "outside the project\n");
    let owner = thread("one");
    let opened = world.workspaces.open(&world.project.id, &owner, &[]).await;
    let opened = opened.unwrap();
    let work = opened.workspace;
    assert_eq!(work.prefix, "apps/web/");
    assert!(Path::new(&work.folder).ends_with("apps/web"));
    assert_eq!(read(Path::new(&work.folder), "page.txt"), "page\n");
    // The project's own files, named as the project names them.
    assert_eq!(opened.unseen, ["page.txt"]);
    let asked = ["page.txt", "root.txt"].map(String::from);
    let cannot = world.workspaces.cannot_carry(&world.project.id, &asked);
    assert_eq!(cannot.await.unwrap().unsaved, ["page.txt"]);

    write(Path::new(&work.folder), "new.txt", "new\n");
    let work = world.finished(&work).await;
    world.applied(&work).await;
    assert_eq!(read(&world.top, "apps/web/new.txt"), "new\n");
    assert_eq!(read(&world.top, "apps/web/page.txt"), "my edit\n");
    assert_eq!(read(&world.top, "root.txt"), "outside the project\n");
}

#[tokio::test]
async fn a_project_that_is_itself_a_worktree_moves_only_its_own_branch() {
    let tmp = TempDir::new().unwrap();
    let base = dunce::canonicalize(tmp.path()).unwrap();
    let main = base.join("main");
    init(&main);
    write(&main, "a.txt", "one\n");
    let first = commit_all(&main, "first");
    let side = base.join("side");
    let text = side.to_str().unwrap();
    git(&main, &["worktree", "add", "-q", "-b", "side", text]);
    let world = World::open(tmp, side, "").await;
    let work = world.done("one", &[], &[("a.txt", "two\n")]).await;
    let commit = world.applied(&work).await;
    assert_eq!(git(&main, &["rev-parse", "side"]), commit);
    assert_eq!(git(&main, &["rev-parse", "main"]), first);
    assert_eq!(read(&main, "a.txt"), "one\n");
    assert_eq!(read(&world.top, "a.txt"), "two\n");

    let deleted = world.workspaces.delete(command(), &work.id, false).await;
    assert_eq!(deleted.unwrap().commits, 0);
    // The person's own worktree is not one of Shadows'.
    assert!(git(&main, &["worktree", "list"]).lines().count() == 2);
}

#[tokio::test]
async fn letters_of_any_language_spaces_and_long_paths_work() {
    let name = "مشروع رشاد الجديد";
    let deep = format!("{}/ملف طويل.txt", ["folder-of-some-length"; 5].join("/"));
    let world = World::with(name, "", |top| {
        write(top, &deep, "one\n");
        commit_all(top, "الأول");
    })
    .await;
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    write(folder, &deep, "two\n");
    write(folder, "إضافة جديدة.txt", "جديد\n");
    let work = world.finished(&work).await;
    let files = world.workspaces.changes(&work.id).await.unwrap().files;
    assert_eq!(files.len(), 2);
    world.applied(&work).await;
    assert_eq!(read(&world.top, &deep), "two\n");
    assert_eq!(read(&world.top, "إضافة جديدة.txt"), "جديد\n");
}

/// Git for Windows cannot check out a path over 260 letters unless the person allows it.
#[cfg(windows)]
#[tokio::test]
async fn a_path_too_long_for_git_refuses_the_work_and_leaves_nothing() {
    let part = "a-folder-with-a-rather-long-name-indeed";
    let deep = format!("{}/file.txt", [part; 5].join("/"));
    let world = World::with("r", "", |top| {
        git(top, &["config", "core.longpaths", "true"]);
        let at = format!("\\\\?\\{}", top.join(&deep).display()).replace('/', "\\");
        std::fs::create_dir_all(Path::new(&at).parent().unwrap()).unwrap();
        std::fs::write(at, "one\n").unwrap();
        commit_all(top, "first");
        git(top, &["config", "core.longpaths", "false"]);
    })
    .await;
    let refused = world.open_work("one", &[]).await;
    assert!(
        matches!(refused, Err(WorkspacesError::CannotOpen(_))),
        "{refused:?}"
    );
    let branches = git(&world.top, &["branch", "--list", "shadows/*"]);
    assert_eq!(branches, "");
    assert_eq!(git(&world.top, &["worktree", "list"]).lines().count(), 1);
    assert!(
        world
            .workspaces
            .list(&world.project.id)
            .await
            .unwrap()
            .is_empty()
    );
    let left = files(&world.root())
        .into_iter()
        .filter(|(_, f)| f.is_some());
    assert_eq!(left.count(), 0);

    // Allowed, the same project works from end to end.
    git(&world.top, &["config", "core.longpaths", "true"]);
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    assert!(folder.join(&deep).as_os_str().len() > 260);
    write(folder, &deep, "two\n");
    let work = world.finished(&work).await;
    world.applied(&work).await;
    assert_eq!(read(&world.top, &deep), "two\n");
    assert_eq!(git(&world.top, &["status", "--porcelain"]), "");
    let deleted = world.workspaces.delete(command(), &work.id, false).await;
    assert!(deleted.is_ok(), "{deleted:?}");
    assert!(!folder.exists());
}

#[tokio::test]
async fn on_a_detached_head_a_work_opens_but_there_is_no_branch_to_apply_to() {
    let world = World::new().await;
    git(&world.top, &["checkout", "-q", "--detach"]);
    let work = world.done("one", &[], &[("a.txt", "two\n")]).await;
    let ids = [work.id.clone()];
    let refused = world.workspaces.prepare(&world.project.id, &ids).await;
    assert!(matches!(refused, Err(WorkspacesError::NoBranch)));
    git(&world.top, &["checkout", "-q", "main"]);
    world.applied(&work).await;
    assert_eq!(read(&world.top, "a.txt"), "two\n");
}

#[tokio::test]
async fn submodules_are_named_as_empty_in_the_new_folder() {
    let tmp = TempDir::new().unwrap();
    let base = dunce::canonicalize(tmp.path()).unwrap();
    let (inner, top) = (base.join("inner"), base.join("outer"));
    init(&inner);
    write(&inner, "lib.txt", "lib\n");
    commit_all(&inner, "lib");
    init(&top);
    write(&top, "a.txt", "one\n");
    let allow = ["-c", "protocol.file.allow=always"];
    let add = ["submodule", "add", "-q", "../inner", "vendor/lib"];
    git(&top, &[&allow[..], &add[..]].concat());
    commit_all(&top, "first");
    let world = World::open(tmp, top, "").await;
    let opened = world.open_work("one", &[]).await.unwrap();
    assert_eq!(opened.submodules, ["vendor/lib"]);
    let folder = Path::new(&opened.workspace.folder).to_path_buf();
    assert!(!exists(&folder, "vendor/lib/lib.txt"));

    write(&folder, "a.txt", "two\n");
    let work = world.finished(&opened.workspace).await;
    world.applied(&work).await;
    assert_eq!(read(&world.top, "a.txt"), "two\n");
    // Cloned by Git itself, with the line ends of the machine.
    assert_eq!(read(&world.top, "vendor/lib/lib.txt").trim_end(), "lib");
    let deleted = world.workspaces.delete(command(), &work.id, false).await;
    assert!(deleted.is_ok(), "{deleted:?}");
}

#[tokio::test]
async fn who_wrote_each_commit_is_known_though_git_names_one_person() {
    let world = World::new().await;
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    let service = &world.workspaces;
    // The agent commits some itself, under the person's Git name, and leaves the rest.
    write(folder, "a.txt", "by the agent\n");
    git(folder, &["commit", "-qam", "agent's own commit"]);
    write(folder, "left.txt", "by the agent\n");
    let kept = service.keep_agent_work(&work.id, "Codex").await.unwrap();
    assert!(kept.is_some());
    assert_eq!(
        service.keep_agent_work(&work.id, "Codex").await.unwrap(),
        None
    );
    // The person then edits by hand in the same folder.
    write(folder, "a.txt", "by me\n");
    let mine = service.keep_person_work(&work.id).await.unwrap().unwrap();

    let commits = service.changes(&work.id).await.unwrap().commits;
    let writers: Vec<_> = commits.iter().map(|c| c.writer.clone()).collect();
    let name = "Codex".to_string();
    let agent = Writer::Agent { name };
    assert_eq!(writers, [agent.clone(), agent, Writer::Person]);
    let author = |commit: &str| git(folder, &["log", "-1", "--format=%an", commit]);
    assert_eq!(author(&kept.unwrap()), "Codex");
    assert_eq!(author(&mine), "Test Person");
    assert_eq!(git(folder, &["status", "--porcelain"]), "");
}

#[tokio::test]
async fn what_a_work_would_not_have_is_named_before_one_is_opened() {
    let world = World::with("asked", "", |top| {
        write(top, ".gitignore", "*.log\ntarget/\n");
        write(top, "same.txt", "one\n");
        write(top, "typed.txt", "one\n");
        commit_all(top, "first");
    })
    .await;
    write(&world.top, "typed.txt", "mine\n");
    write(&world.top, "new/deep.txt", "mine\n");
    write(&world.top, "a.log", "x\n");
    write(&world.top, "target/deep/b.txt", "x\n");
    let asked = [
        "same.txt",
        "typed.txt",
        "new/deep.txt",
        "a.log",
        "target/deep/b.txt",
        "nowhere.txt",
    ];
    let asked = asked.map(String::from);
    let cannot = world.workspaces.cannot_carry(&world.project.id, &asked);
    let cannot = cannot.await.unwrap();
    assert_eq!(cannot.unsaved, ["typed.txt", "new/deep.txt"]);
    assert_eq!(cannot.ignored, ["a.log", "target/deep/b.txt"]);
    let works = world.workspaces.list(&world.project.id).await;
    assert!(works.unwrap().is_empty());
}

/// A conversation's session is told of its folder before any work is there.
#[tokio::test]
async fn the_works_of_a_conversation_are_all_in_the_folder_it_was_told_of() {
    let world = World::new().await;
    let (service, project) = (&world.workspaces, &world.project.id);
    let told = service.thread_folder(project, "one").unwrap();
    let before_it = core_workspaces::Workspaces::thread_folder_in(&world.root(), project, "one");
    assert_eq!(before_it.unwrap(), told);
    assert_eq!(std::fs::read_dir(&told).unwrap().count(), 0);
    let first = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    world.applied(&first).await;
    let second = world.work("one", &[]).await;
    for work in [&first, &second] {
        assert_eq!(Path::new(&work.folder).parent(), Some(told.as_path()));
    }

    let other = world.work("two", &[]).await;
    assert!(!Path::new(&other.folder).starts_with(&told));
    let task = WorkOwner::Task {
        workflow_id: "one".into(),
        version: 1,
        task: 1,
    };
    let task = service.open(project, &task, &[]).await.unwrap().workspace;
    assert_eq!(Path::new(&task.folder).parent(), told.parent());
    for bad in ["", "..", "a/b", "C:\\x"] {
        let refused = service.thread_folder(project, bad);
        assert!(matches!(refused, Err(WorkspacesError::Invalid(_))), "{bad}");
    }
}

#[tokio::test]
async fn a_result_must_be_a_commit_of_the_works_own_branch_that_changes_something() {
    let world = World::new().await;
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    let service = &world.workspaces;
    let empty = service.send_ready(&work.id, &work.base).await;
    assert!(matches!(empty, Err(WorkspacesError::EmptyResult)));
    write(&world.top, "a.txt", "on main\n");
    let foreign = commit_all(&world.top, "mine");
    for bad in [foreign.as_str(), "main", "HEAD", "--all", "", "0000000"] {
        let refused = service.send_ready(&work.id, bad).await;
        assert!(
            matches!(refused, Err(WorkspacesError::UnknownResult(_))),
            "{bad}"
        );
    }
    git(folder, &["checkout", "-q", "-b", "elsewhere"]);
    write(folder, "a.txt", "off its branch\n");
    let off = service.keep_agent_work(&work.id, "Codex").await;
    assert!(matches!(off, Err(WorkspacesError::OffBranch(_))));
    assert_eq!(read(folder, "a.txt"), "off its branch\n");
    assert!(try_git(folder, &["rev-parse", "elsewhere"]).is_ok());
}
