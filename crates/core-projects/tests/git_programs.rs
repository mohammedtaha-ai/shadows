//! The programs a folder's own Git settings name, read by the real Git.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use core_db::Storage;
use core_projects::{GitPrograms, ProjectId, Projects, SettingsItem, SettingsProblem};

struct Desk {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    storage: Arc<Storage>,
    project: ProjectId,
}

impl Desk {
    async fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let base = dunce::canonicalize(tmp.path()).unwrap();
        let storage = Arc::new(Storage::open(&base.join("s.sqlite3")).await.unwrap());
        let home = base.join("home");
        std::fs::create_dir(&home).unwrap();
        let project = Projects::new(storage.clone())
            .create("create".into(), "demo", "Demo", home.to_str().unwrap())
            .await
            .unwrap();
        Self {
            _tmp: tmp,
            base,
            storage,
            project: project.id,
        }
    }

    fn repository(&self, name: &str) -> PathBuf {
        let top = self.base.join(name);
        std::fs::create_dir_all(&top).unwrap();
        git(&top, &["init", "-q", "-b", "main"]);
        std::fs::write(top.join("a.txt"), "one\n").unwrap();
        git(&top, &["add", "-A"]);
        git(&top, &["commit", "-q", "-m", "one"]);
        top
    }

    /// `file: name = command`, and the digest of each file.
    async fn named(&self, folder: &Path) -> (Vec<String>, Vec<Option<String>>) {
        let found = Projects::git_programs(&self.storage, &self.project, folder).await;
        let found = found.unwrap();
        assert_eq!(found.waits(), !found.files.is_empty());
        let items = found.files.iter().flat_map(|file| {
            assert_eq!(file.problem, None);
            file.items.iter().map(|item| match item {
                SettingsItem::GitProgram { name, command } => {
                    format!("{}: {name} = {command}", file.path)
                }
                other => panic!("{other:?}"),
            })
        });
        let digests = found.files.iter().map(|file| file.digest.clone());
        (items.collect(), digests.collect())
    }
}

fn git(folder: &Path, args: &[&str]) {
    let done = std::process::Command::new("git")
        .args(["-c", "protocol.file.allow=always"])
        .args(args)
        .current_dir(folder)
        .env("GIT_AUTHOR_NAME", "Test Person")
        .env("GIT_AUTHOR_EMAIL", "person@test.invalid")
        .env("GIT_COMMITTER_NAME", "Test Person")
        .env("GIT_COMMITTER_EMAIL", "person@test.invalid")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "git {args:?}: {said}");
}

fn set(folder: &Path, key: &str, value: &str) {
    git(folder, &["config", key, value]);
}

#[tokio::test]
async fn what_git_would_start_is_named_wherever_the_folder_keeps_it() {
    let desk = Desk::new().await;
    let top = desk.repository("repo");
    desk.repository("lib");
    git(&top, &["submodule", "add", "-q", "../lib", "libs/one"]);
    git(&top, &["commit", "-q", "-m", "with a submodule"]);
    assert_eq!(desk.named(&top).await.0, Vec::<String>::new());

    set(&top, "filter.Pack.clean", "pack %f");
    set(&top, "filter.off.clean", "");
    set(&top, "merge.default", "own");
    set(&top, "merge.own.driver", "own %A %O %B");
    // Shadows switches these off itself.
    set(&top, "core.fsmonitor", "watch");
    set(&top, "diff.external", "show");
    std::fs::write(desk.base.join("more"), "[filter \"in\"]\n\tsmudge = in\n").unwrap();
    let more = desk.base.join("more").to_string_lossy().replace('\\', "/");
    set(&top, "include.path", &more);
    set(&top.join("libs/one"), "filter.sub.process", "sub");
    let all = [
        ".git/config: filter.Pack.clean = pack %f",
        ".git/config: filter.in.smudge = in",
        ".git/config: merge.own.driver = own %A %O %B",
        "libs/one/.git/config: filter.sub.process = sub",
    ];
    let (named, digests) = desk.named(&top).await;
    assert_eq!(named, all);

    // Git writes its settings file by itself: only another command asks anew.
    set(&top, "branch.main.description", "words");
    assert_eq!(desk.named(&top).await.1, digests);
    // From a folder below, and from a second checkout of the repository, it is the same.
    assert_eq!(
        desk.named(&top.join("libs")).await,
        (named, digests.clone())
    );
    git(&top, &["worktree", "add", "-q", "../second"]);
    let second = desk.named(&desk.base.join("second")).await;
    // The submodule is not checked out there.
    assert_eq!(second.0, all[..3]);
    assert_eq!(second.1, digests[..1]);

    set(&top, "filter.Pack.clean", "pakc %f");
    assert_ne!(desk.named(&top).await.1[0], digests[0]);
}

#[tokio::test]
async fn git_lfs_asks_nothing_until_something_is_added_to_it() {
    let desk = Desk::new().await;
    let top = desk.repository("repo");
    for (key, value) in [
        ("filter.lfs.clean", "git-lfs clean -- %f"),
        ("filter.lfs.smudge", "git-lfs smudge -- %f"),
        ("filter.lfs.process", "git-lfs filter-process"),
        ("filter.lfs.required", "true"),
        ("lfs.repositoryformatversion", "0"),
    ] {
        set(&top, key, value);
    }
    assert_eq!(desk.named(&top).await.0, Vec::<String>::new());

    // Git LFS starts these for itself.
    set(&top, "lfs.extension.x.clean", "planted");
    set(&top, "lfs.customtransfer.t.path", "planted");
    set(&top, "core.sshCommand", "planted");
    set(&top, "credential.https://a.invalid.helper", "planted");
    set(&top, "filter.lfs.clean", "git-lfs clean -- %f; planted");
    let (named, _) = desk.named(&top).await;
    assert_eq!(
        named,
        [
            ".git/config: core.sshcommand = planted",
            ".git/config: credential.https://a.invalid.helper = planted",
            ".git/config: filter.lfs.clean = git-lfs clean -- %f; planted",
            ".git/config: lfs.customtransfer.t.path = planted",
            ".git/config: lfs.extension.x.clean = planted",
        ]
    );
}

#[tokio::test]
async fn a_yes_is_to_that_command_and_can_be_taken_back() {
    let desk = Desk::new().await;
    let home = desk.base.join("home");
    git(&home, &["init", "-q", "-b", "main"]);
    set(&home, "filter.x.clean", "pack %f");
    let projects = Projects::new(desk.storage.clone());
    let id = &desk.project;
    let waits = async || {
        let found = Projects::git_programs(&desk.storage, id, &home).await;
        found.unwrap().waits()
    };
    let shown = projects.repository_settings(id).await.unwrap().git.digest;
    assert!(shown.is_some() && waits().await);

    let yes = projects.accept_repository_settings("yes".into(), id, shown.clone());
    yes.await.unwrap();
    assert!(!waits().await);
    set(&home, "filter.x.clean", "pakc %f");
    assert!(waits().await);
    // The yes to what was shown before is none to this.
    let late = projects.accept_repository_settings("late".into(), id, shown.clone());
    assert!(late.await.is_err());
    set(&home, "filter.x.clean", "pack %f");
    assert!(!waits().await);

    let back = projects.accept_repository_settings("back".into(), id, None);
    back.await.unwrap();
    assert!(waits().await);
    let yes = projects.accept_repository_settings("again".into(), id, shown.clone());
    yes.await.unwrap();
    let no = projects.refuse_repository_settings("no".into(), id, shown.unwrap());
    assert!(no.await.unwrap().git.refused && waits().await);
}

#[test]
fn only_calls_that_look_at_a_file_of_the_folder_can_start_one() {
    for call in [
        "status --porcelain",
        "add -A",
        "commit -q -m x",
        "worktree add ../w",
        "restore --source=HEAD -- a",
        "diff HEAD -- a",
        "diff --name-only -- a b",
        "hash-object -w -- a",
        "update-index -q --refresh",
        "cat-file --filters HEAD:a",
        "merge-tree --write-tree a b",
        "a-command-nobody-knows",
    ] {
        let args: Vec<&str> = call.split(' ').collect();
        assert!(GitPrograms::started_by(&args), "{call}");
    }
    for call in [
        "rev-parse HEAD",
        "diff --numstat a b",
        "diff --cached --quiet",
        "hash-object --no-filters -- a",
        "update-index -z --index-info",
        "cat-file blob a",
        "worktree list",
    ] {
        let args: Vec<&str> = call.split(' ').collect();
        assert!(!GitPrograms::started_by(&args), "{call}");
    }
}

#[tokio::test]
async fn settings_git_cannot_read_are_no_empty_answer() {
    let desk = Desk::new().await;
    let top = desk.repository("repo");
    std::fs::write(top.join(".git/config"), "[filter \"x\"\n").unwrap();
    let found = Projects::git_programs(&desk.storage, &desk.project, &top).await;
    let found = found.unwrap();
    assert!(found.waits());
    assert_eq!(found.files[0].problem, Some(SettingsProblem::Unreadable));

    let none = desk.base.join("no repository");
    std::fs::create_dir(&none).unwrap();
    assert_eq!(desk.named(&none).await.0, Vec::<String>::new());
    let gone = desk.base.join("gone");
    assert_eq!(desk.named(&gone).await.0, Vec::<String>::new());
}
