//! A folder's own Git settings can name programs Git starts on a plain look at a file. None runs
//! in Shadows' calls before the person accepted it, whoever put it there and whenever.
use std::collections::BTreeMap;
use std::path::Path;

use core_projects::Projects;
use core_workspaces::{ApplyOutcome, Held, WorkspaceState, WorkspacesError};

use crate::support::{World, command, commit_all, exists, files, git, read, theirs, write};

/// Sets `key` to a program that leaves a trace and passes the text on.
fn plant(world: &World, key: &str) {
    let tmp = world.tmp.path().display().to_string().replace('\\', "/");
    let run = format!("sh -c 'echo {key} >> \"{tmp}/trace.txt\"; cat'");
    git(&world.top, &["config", key, &run]);
}

fn trace(world: &World) -> String {
    match exists(world.tmp.path(), "trace.txt") {
        true => read(world.tmp.path(), "trace.txt"),
        false => String::new(),
    }
}

/// The person's own Git runs it too.
fn forget(world: &World) {
    let _ = std::fs::remove_file(world.tmp.path().join("trace.txt"));
}

/// The person says yes to what the project's page lists.
async fn accept(world: &World) {
    let projects = Projects::new(world.storage.clone());
    let found = projects.repository_settings(&world.project.id).await;
    let digest = found.unwrap().git.digest;
    assert!(digest.is_some());
    let answer = projects.accept_repository_settings(command(), &world.project.id, digest);
    answer.await.unwrap();
}

/// The person takes the yes back.
async fn take_back(world: &World) {
    let projects = Projects::new(world.storage.clone());
    let answer = projects.accept_repository_settings(command(), &world.project.id, None);
    answer.await.unwrap();
}

fn assert_waits<T: std::fmt::Debug>(answer: Result<T, WorkspacesError>, step: &str) {
    match answer {
        Err(WorkspacesError::GitPrograms { files }) => {
            assert_eq!(files, ["filter.x.clean (.git/config)"], "{step}");
        }
        other => panic!("{step}: {other:?}"),
    }
}

async fn filtered() -> World {
    World::with("repo", "", |top| {
        write(top, ".gitattributes", "*.txt filter=x merge=m\n");
        write(top, "a.txt", "one\ntwo\nthree\n");
        write(top, "b.txt", "one\n");
        commit_all(top, "first");
    })
    .await
}

#[tokio::test]
async fn a_program_the_folder_brought_starts_no_work_before_the_persons_yes() {
    let world = filtered().await;
    plant(&world, "filter.x.clean");
    let before = theirs(&world.top);
    forget(&world);
    assert_waits(world.open_work("one", &[]).await, "open");
    assert_eq!(trace(&world), "");
    assert_eq!(theirs(&world.top), before);
    forget(&world);

    accept(&world).await;
    let work = world.work("one", &[]).await;
    write(Path::new(&work.folder), "a.txt", "one\n2\nthree\n");
    let work = world.finished(&work).await;
    world.applied(&work).await;
    assert!(trace(&world).contains("filter.x.clean"));

    // One letter more is another program.
    let run = git(&world.top, &["config", "filter.x.clean"]);
    git(
        &world.top,
        &["config", "filter.x.clean", &format!("{run} ")],
    );
    let undone = world.workspaces.undo(command(), &work.id).await;
    assert_waits(undone, "undo");
}

#[tokio::test]
async fn a_yes_taken_back_holds_the_next_step() {
    let world = filtered().await;
    plant(&world, "filter.x.clean");
    accept(&world).await;
    let work = world.work("one", &[]).await;
    write(Path::new(&work.folder), "a.txt", "one\n2\nthree\n");
    take_back(&world).await;
    forget(&world);
    let kept = world.workspaces.keep_agent_work(&work.id, "Codex").await;
    assert_waits(kept, "keep_agent_work");
    assert_waits(world.open_work("two", &[]).await, "open");
    assert_eq!(trace(&world), "");
    // Nothing of the work was lost to the wait.
    accept(&world).await;
    let work = world.finished(&work).await;
    world.applied(&work).await;
    assert_eq!(read(&world.top, "a.txt"), "one\n2\nthree\n");
}

#[tokio::test]
async fn a_run_without_a_works_files_waits_too() {
    let world = filtered().await;
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    write(folder, "a.txt", "one\n2\nthree\n");
    let work = world.finished(&work).await;
    let before = files(folder);
    let loan = world.workspaces.lend(&work.id).await.unwrap().unwrap();
    plant(&world, "filter.x.clean");
    let out = BTreeMap::from([("a.txt".to_string(), None)]);
    let commit = work.result.clone().unwrap();
    let ran = loan.without(&commit, out, |_| async {});
    match ran.await {
        Err(WorkspacesError::GitPrograms { files }) => {
            assert_eq!(files, ["filter.x.clean (.git/config)"]);
        }
        Err(other) => panic!("{other}"),
        Ok(_) => panic!("Git looked at the folder's files"),
    }
    assert_eq!(trace(&world), "");
    assert_eq!(files(folder), before);
}

#[tokio::test]
async fn settings_git_cannot_read_hold_the_work_and_say_so() {
    let world = filtered().await;
    let before = files(&world.top);
    write(&world.top, ".git/config", "[filter \"x\"\n");
    match world.open_work("one", &[]).await {
        Err(WorkspacesError::GitPrograms { files }) => assert_eq!(files, [".git/config"]),
        other => panic!("{other:?}"),
    }
    assert_eq!(files(&world.top), before);
    assert_eq!(read(&world.top, ".git/config"), "[filter \"x\"\n");
}

#[tokio::test]
async fn a_program_planted_during_a_work_runs_in_no_later_step() {
    let world = filtered().await;
    let (one, two) = (world.work("one", &[]).await, world.work("two", &[]).await);
    for work in [&one, &two] {
        write(Path::new(&work.folder), "a.txt", "one\n2\nthree\n");
    }
    let two = world.finished(&two).await;
    let prepared = world.prepared(&[&two]).await;
    plant(&world, "filter.x.clean");
    let head = world.head();

    let service = &world.workspaces;
    let kept = service.keep_agent_work(&one.id, "Codex").await;
    assert_waits(kept, "keep_agent_work");
    assert_waits(service.changes(&one.id).await, "changes");
    let project = &world.project.id;
    let works = [two.id.clone()];
    assert_waits(service.prepare(project, &works).await, "prepare");
    let applied = service.apply(command(), &prepared.id).await;
    assert_waits(applied, "apply");
    // Nothing came to the branch since, so this one looks at no file.
    let back = service.send_back(command(), &two.id).await;
    assert_eq!(back.unwrap().state, WorkspaceState::Open);
    assert_eq!(trace(&world), "");
    assert_eq!(world.head(), head);
    assert_eq!(read(&world.top, "a.txt"), "one\ntwo\nthree\n");
}

#[tokio::test]
async fn a_merge_driver_of_the_folder_waits_where_two_versions_meet() {
    let world = filtered().await;
    let work = world.work("one", &[]).await;
    write(Path::new(&work.folder), "a.txt", "1\ntwo\nthree\n");
    let work = world.finished(&work).await;
    write(&world.top, "a.txt", "one\ntwo\n3\n");
    commit_all(&world.top, "the person's");
    plant(&world, "merge.m.driver");
    let works = [work.id.clone()];
    match world.workspaces.prepare(&world.project.id, &works).await {
        Err(WorkspacesError::GitPrograms { files }) => {
            assert_eq!(files, ["merge.m.driver (.git/config)"]);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(trace(&world), "");
}

/// What `git lfs install --local` writes is known, and asks nothing.
#[tokio::test]
async fn git_lfs_in_the_folders_own_settings_holds_no_work() {
    let world = World::new().await;
    for (key, value) in [
        ("filter.lfs.clean", "git-lfs clean -- %f"),
        ("filter.lfs.smudge", "git-lfs smudge -- %f"),
        ("filter.lfs.process", "git-lfs filter-process"),
        ("filter.lfs.required", "true"),
    ] {
        git(&world.top, &["config", key, value]);
    }
    let work = world.work("one", &[]).await;
    write(Path::new(&work.folder), "a.txt", "the agent's\n");
    let work = world.finished(&work).await;
    world.applied(&work).await;
}

#[tokio::test]
async fn a_rule_that_only_signed_commits_come_in_stands() {
    let world = World::new().await;
    let work = world.work("one", &[]).await;
    write(Path::new(&work.folder), "a.txt", "the agent's\n");
    let work = world.finished(&work).await;
    let prepared = world.prepared(&[&work]).await;
    git(&world.top, &["config", "merge.verifySignatures", "true"]);
    let before = theirs(&world.top);
    match world.apply(&prepared).await {
        ApplyOutcome::Held {
            reason: Held::Failed { message },
        } => assert!(message.contains("merge.verifySignatures"), "{message}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(theirs(&world.top), before);
}
