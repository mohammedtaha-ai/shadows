//! Where a project's folder and one of its files stand in git, on real
//! repositories.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use codebase::{
    Codebase, FileDifference, FolderGit, GitChange, GitChangeKind, GitTrouble, HunkOp, UnderWay,
    Upstream,
};
use core_db::Storage;
use core_projects::{ProjectId, Projects};

/// Runs git as the person would, and answers what it said, failed or not.
fn try_git(dir: &Path, args: &[&str]) -> (bool, String) {
    let done = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&done.stdout).trim().to_string();
    (done.status.success(), said)
}

fn git(dir: &Path, args: &[&str]) -> String {
    let (done, said) = try_git(dir, args);
    assert!(done, "git {args:?}");
    said
}

fn write(dir: &Path, path: &str, text: &str) {
    let full = dir.join(path);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(full, text).unwrap();
}

fn commit(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", message]);
}

/// A repository on `main` with one commit of the files given.
fn repository(dir: &Path, files: &[(&str, &str)]) {
    git(dir, &["init", "-q"]);
    for (path, text) in files {
        write(dir, path, text);
    }
    commit(dir, "first");
}

/// The code service on projects in these folders.
struct Desk {
    code: Codebase,
    projects: Projects,
    db: tempfile::TempDir,
}

impl Desk {
    async fn new() -> Self {
        let db = tempfile::tempdir().unwrap();
        let file = db.path().join("code.sqlite3");
        let storage = Arc::new(Storage::open(&file).await.unwrap());
        let projects = Projects::new(storage.clone());
        Self {
            code: Codebase::new(storage, projects.clone()),
            projects,
            db,
        }
    }

    async fn on(&self, slug: &str, dir: &Path) -> ProjectId {
        let folder = dir.to_str().unwrap();
        let made = self.projects.create(slug.into(), slug, slug, folder).await;
        made.unwrap().id
    }

    async fn read(&self, project: &ProjectId) -> Read {
        match self.code.folder_git(project).await.unwrap() {
            FolderGit::Repository {
                branch,
                commit,
                upstream,
                under_way,
                subfolder,
                changes,
                more,
            } => Read {
                branch,
                commit,
                upstream,
                under_way,
                subfolder,
                changes,
                more,
            },
            other => panic!("not a repository: {other:?}"),
        }
    }

    async fn difference(&self, project: &ProjectId, path: &str) -> FileDifference {
        self.code.file_difference(project, path).await.unwrap()
    }
}

struct Read {
    branch: Option<String>,
    commit: Option<String>,
    upstream: Option<Upstream>,
    under_way: Option<UnderWay>,
    subfolder: Option<String>,
    changes: Vec<GitChange>,
    more: u32,
}

impl Read {
    fn kinds(&self) -> Vec<(&str, GitChangeKind)> {
        let changes = self.changes.iter();
        changes.map(|c| (c.path.as_str(), c.kind)).collect()
    }
}

use GitChangeKind::{Added, Conflicted, Deleted, Modified, Renamed, Untracked};

#[tokio::test]
async fn each_file_not_committed_is_named_with_what_happened_to_it() {
    let desk = Desk::new().await;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let long = "a line that stays\n".repeat(10);
    repository(
        d,
        &[
            ("مجلد/ملف معدل.txt", "one\n"),
            ("staged.txt", "one\n"),
            ("gone.txt", "one\n"),
            ("old name.txt", &long),
            (".gitignore", "ignored/\n"),
        ],
    );
    let project = desk.on("kinds", d).await;
    let clean = desk.read(&project).await;
    assert_eq!(clean.branch.as_deref(), Some("main"));
    assert_eq!(clean.commit, Some(git(d, &["rev-parse", "HEAD"])));
    assert_eq!((clean.upstream, clean.under_way), (None, None));
    assert_eq!((clean.subfolder, clean.more), (None, 0));
    assert!(clean.changes.is_empty());

    write(d, "مجلد/ملف معدل.txt", "two\n");
    write(d, "staged.txt", "two\n");
    git(d, &["add", "staged.txt"]);
    std::fs::remove_file(d.join("gone.txt")).unwrap();
    git(d, &["mv", "old name.txt", "اسم جديد.txt"]);
    write(d, "added.txt", "new\n");
    git(d, &["add", "added.txt"]);
    write(d, "ملفات/غير متتبع.txt", "new\n");
    write(d, "ignored/a.txt", "x");
    let state = desk.read(&project).await;
    assert_eq!(
        state.kinds(),
        [
            ("added.txt", Added),
            ("gone.txt", Deleted),
            ("staged.txt", Modified),
            ("اسم جديد.txt", Renamed),
            ("مجلد/ملف معدل.txt", Modified),
            ("ملفات/غير متتبع.txt", Untracked),
        ]
    );
    let renamed = state.changes.iter().find(|c| c.kind == Renamed).unwrap();
    assert_eq!(renamed.from.as_deref(), Some("old name.txt"));

    // One commit checked out by itself has no branch.
    git(d, &["checkout", "-q", "--detach"]);
    let detached = desk.read(&project).await;
    assert_eq!(detached.branch, None);
    assert_eq!(detached.commit, clean.commit);
}

#[tokio::test]
async fn a_conflict_is_named_first_with_the_step_under_way() {
    let desk = Desk::new().await;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    repository(d, &[("a.txt", "one\n"), ("z.txt", "one\n")]);
    git(d, &["checkout", "-qb", "side"]);
    write(d, "z.txt", "side\n");
    write(d, "b.txt", "side\n");
    commit(d, "side");
    git(d, &["checkout", "-q", "main"]);
    write(d, "z.txt", "main\n");
    commit(d, "main");
    let project = desk.on("conflict", d).await;

    assert!(!try_git(d, &["merge", "side"]).0);
    let merging = desk.read(&project).await;
    assert_eq!(merging.under_way, Some(UnderWay::Merge));
    assert_eq!(merging.branch.as_deref(), Some("main"));
    assert_eq!(merging.kinds(), [("z.txt", Conflicted), ("b.txt", Added)]);
    let FileDifference::Changed { hunks, .. } = desk.difference(&project, "z.txt").await else {
        panic!("a conflict shows what the folder holds");
    };
    let lines = hunks.iter().flat_map(|hunk| &hunk.lines);
    assert!(lines.clone().any(|line| line.text.starts_with("<<<<<<<")));

    git(d, &["merge", "--abort"]);
    assert!(!try_git(d, &["rebase", "side"]).0);
    let rebasing = desk.read(&project).await;
    assert_eq!(rebasing.under_way, Some(UnderWay::Rebase));
    assert_eq!(rebasing.branch, None);
    assert_eq!(rebasing.kinds(), [("z.txt", Conflicted)]);
}

/// Commits all of `dir` at `time`, in Unix seconds.
fn commit_at(dir: &Path, time: i64) {
    git(dir, &["add", "-A"]);
    let done = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["commit", "-qm", "later"])
        .env("GIT_COMMITTER_DATE", format!("@{time} +0300"))
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(done.status.success(), "{done:?}");
}

#[tokio::test]
async fn a_note_is_told_which_of_its_files_changed_after_it() {
    let desk = Desk::new().await;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    repository(d, &[("top.txt", "one\n")]);
    // 17:46:40 on that day.
    let at = 1_900_000_000;
    let asked = |paths: &[&str]| paths.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    let all = asked(&["ملف أ.txt", "b.txt", "c.txt", "none.txt", "../top.txt", ""]);
    for name in ["ملف أ.txt", "b.txt", "c.txt"] {
        write(d, &format!("in/{name}"), "one\n");
    }
    commit_at(d, at - 10);
    let project = desk.on("after", &d.join("in")).await;
    let (one, none) = (asked(&["ملف أ.txt"]), asked(&[]));
    let notes = [
        ("2030-03-17T17:46:40Z", &all[..]),
        ("2030-03-17T20:46:47.900+03:00", &all[..]),
        ("2030-03-17T17:46:49Z", &all[..]),
        ("2030-03-17T17:46:40Z", &none[..]),
    ];
    let read = desk.code.changed_since(&project, &notes).await.unwrap();
    assert_eq!(read, [&none[..]; 4]);

    for (time, text) in [(at + 5, "two\n"), (at + 9, "three\n")] {
        write(d, "in/ملف أ.txt", text);
        write(d, "top.txt", text);
        commit_at(d, time);
    }
    // In no commit yet.
    write(d, "in/b.txt", "two\n");
    let read = desk.code.changed_since(&project, &notes).await.unwrap();
    assert_eq!(read, [&one[..], &one[..], &none[..], &none[..]]);

    let bare = tempfile::tempdir().unwrap();
    let elsewhere = desk.on("bare", bare.path()).await;
    assert_eq!(desk.code.changed_since(&elsewhere, &notes).await, None);
}

#[tokio::test]
async fn ahead_and_behind_are_as_the_last_fetch_left_them() {
    let desk = Desk::new().await;
    let (dir, far) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let d = dir.path();
    repository(d, &[("a.txt", "one\n")]);
    git(far.path(), &["init", "-q", "--bare"]);
    git(
        d,
        &["remote", "add", "origin", far.path().to_str().unwrap()],
    );
    git(d, &["push", "-q", "-u", "origin", "main"]);
    let project = desk.on("upstream", d).await;
    let counts = |ahead, behind| {
        Some(Upstream {
            name: "origin/main".into(),
            ahead,
            behind,
        })
    };
    let level = desk.read(&project).await;
    assert_eq!(level.upstream, counts(Some(0), Some(0)));

    // Another machine pushes two commits this one has not fetched.
    let other = tempfile::tempdir().unwrap();
    let from = far.path().to_str().unwrap();
    git(other.path(), &["clone", "-q", from, "copy"]);
    let copy = other.path().join("copy");
    for name in ["b.txt", "c.txt"] {
        write(&copy, name, "x\n");
        commit(&copy, name);
    }
    git(&copy, &["push", "-q", "origin", "HEAD:main"]);
    write(d, "d.txt", "x\n");
    commit(d, "mine");
    let unfetched = desk.read(&project).await;
    assert_eq!(unfetched.upstream, counts(Some(1), Some(0)));
    git(d, &["fetch", "-q"]);
    let fetched = desk.read(&project).await;
    assert_eq!(fetched.upstream, counts(Some(1), Some(2)));
    git(d, &["update-ref", "-d", "refs/remotes/origin/main"]);
    assert_eq!(desk.read(&project).await.upstream, counts(None, None));
}

#[tokio::test]
async fn a_folder_with_no_repository_or_no_commit_says_so() {
    let desk = Desk::new().await;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    write(d, "a.txt", "one\ntwo");
    let project = desk.on("bare", d).await;
    let none = desk.code.folder_git(&project).await.unwrap();
    assert_eq!(none, FolderGit::NoRepository);
    let alone = desk.difference(&project, "a.txt").await;
    assert_eq!(alone, FileDifference::NoRepository);

    git(d, &["init", "-q"]);
    let begun = desk.read(&project).await;
    assert_eq!(begun.branch.as_deref(), Some("main"));
    assert_eq!(begun.commit, None);
    assert_eq!(begun.kinds(), [("a.txt", Untracked)]);
    let whole = desk.difference(&project, "a.txt").await;
    assert_eq!(shown(&whole), ["+one", "+two"]);

    std::fs::remove_dir_all(d.join(".git")).unwrap();
    std::fs::remove_file(d.join("a.txt")).unwrap();
    std::fs::remove_dir(d).unwrap();
    let gone = desk.code.folder_git(&project).await.unwrap();
    assert_eq!(gone, FolderGit::NoFolder);
    std::fs::create_dir(d).unwrap();
}

#[tokio::test]
async fn a_subfolder_names_only_its_own_files_and_a_worktree_its_own_branch() {
    let desk = Desk::new().await;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().join("repo");
    std::fs::create_dir(&d).unwrap();
    repository(&d, &[("تطبيق/a.txt", "one\n"), ("top.txt", "one\n")]);
    let sub = desk.on("sub", &d.join("تطبيق")).await;
    write(&d, "تطبيق/a.txt", "two\n");
    write(&d, "تطبيق/b.txt", "new\n");
    write(&d, "top.txt", "two\n");
    let state = desk.read(&sub).await;
    assert_eq!(state.subfolder.as_deref(), Some("تطبيق"));
    assert_eq!(state.kinds(), [("a.txt", Modified), ("b.txt", Untracked)]);
    assert_eq!(
        shown(&desk.difference(&sub, "a.txt").await),
        ["-one", "+two"]
    );

    let tree = dir.path().join("tree");
    let at = tree.to_str().unwrap();
    git(&d, &["worktree", "add", "-q", "-b", "work", at]);
    let worktree = desk.on("tree", &tree).await;
    write(&tree, "top.txt", "theirs\n");
    let state = desk.read(&worktree).await;
    assert_eq!(state.branch.as_deref(), Some("work"));
    assert_eq!(state.kinds(), [("top.txt", Modified)]);
    git(&d, &["checkout", "-q", "--", "top.txt"]);
    write(&tree, "top.txt", "work\n");
    commit(&tree, "work");
    write(&d, "top.txt", "main\n");
    git(&d, &["commit", "-qm", "main", "--", "top.txt"]);
    assert!(!try_git(&tree, &["merge", "main"]).0);
    // The step is the worktree's own; the repository it came from has none.
    assert_eq!(desk.read(&worktree).await.under_way, Some(UnderWay::Merge));
    assert_eq!(desk.read(&sub).await.under_way, None);
}

#[tokio::test]
async fn past_the_bound_the_rest_is_counted_and_a_conflict_still_shown() {
    let desk = Desk::new().await;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    repository(d, &[("z.txt", "one\n")]);
    git(d, &["checkout", "-qb", "side"]);
    write(d, "z.txt", "side\n");
    commit(d, "side");
    git(d, &["checkout", "-q", "main"]);
    write(d, "z.txt", "main\n");
    commit(d, "main");
    assert!(!try_git(d, &["merge", "side"]).0);
    for n in 0..620 {
        write(d, &format!("new/{n:03}.txt"), "x");
    }
    let project = desk.on("many", d).await;
    let state = desk.read(&project).await;
    assert_eq!(state.changes.len(), 500);
    assert_eq!(state.more, 121);
    assert_eq!(state.changes[0].kind, Conflicted);
}

/// The lines of a difference as a patch writes them.
fn shown(difference: &FileDifference) -> Vec<String> {
    let FileDifference::Changed { hunks, .. } = difference else {
        panic!("no lines: {difference:?}");
    };
    hunks
        .iter()
        .flat_map(|hunk| &hunk.lines)
        .map(|line| {
            let mark = match line.op {
                HunkOp::Context => ' ',
                HunkOp::Add => '+',
                HunkOp::Remove => '-',
            };
            format!("{mark}{}", line.text)
        })
        .collect()
}

#[tokio::test]
async fn one_file_is_compared_with_the_last_commit() {
    let desk = Desk::new().await;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let numbered: String = (1..=20).map(|n| format!("line {n}\n")).collect();
    repository(
        d,
        &[
            ("ملف.txt", &numbered),
            ("same.txt", "same\n"),
            ("gone.txt", "bye\n"),
            ("image.png", "\u{0}one"),
            ("server.key", "SECRET_CANARY one\n"),
        ],
    );
    let project = desk.on("diff", d).await;
    write(d, "ملف.txt", &numbered.replace("line 10\n", "عاشر\n"));
    write(d, "image.png", "\u{0}two");
    write(d, "server.key", "SECRET_CANARY two\n");
    std::fs::remove_file(d.join("gone.txt")).unwrap();
    write(d, "staged.txt", "new\n");
    git(d, &["add", "staged.txt"]);
    write(d, "loose.txt", "a\r\nb\r\n");

    let changed = desk.difference(&project, "ملف.txt").await;
    let around = [
        " line 7",
        " line 8",
        " line 9",
        "-line 10",
        "+عاشر",
        " line 11",
        " line 12",
        " line 13",
    ];
    assert_eq!(shown(&changed), around);
    let FileDifference::Changed {
        added,
        removed,
        hunks,
        cut,
    } = &changed
    else {
        unreachable!();
    };
    assert_eq!((*added, *removed, *cut), (1, 1, false));
    assert_eq!((hunks[0].old_start, hunks[0].new_start), (7, 7));

    let lines = |path: &'static str| desk.difference(&project, path);
    assert_eq!(lines("same.txt").await, FileDifference::Unchanged);
    assert_eq!(shown(&lines("gone.txt").await), ["-bye"]);
    assert_eq!(shown(&lines("staged.txt").await), ["+new"]);
    assert_eq!(shown(&lines("loose.txt").await), ["+a", "+b"]);
    assert_eq!(lines("image.png").await, FileDifference::Binary);
    assert_eq!(lines("server.key").await, FileDifference::HoldsSecrets);
    assert_eq!(lines("never.txt").await, FileDifference::Missing);

    let many: String = (0..3000).map(|n| format!("{n}\n")).collect();
    write(d, "ملف.txt", &many);
    let FileDifference::Changed {
        added, hunks, cut, ..
    } = lines("ملف.txt").await
    else {
        panic!("not compared");
    };
    let kept: usize = hunks.iter().map(|hunk| hunk.lines.len()).sum();
    assert_eq!((added, kept, cut), (3000, 2000, true));
}

/// A repository names programs for git to run: none of them runs because a
/// page asked how the folder stands.
#[tokio::test]
async fn asking_runs_none_of_the_repositorys_own_programs() {
    let desk = Desk::new().await;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    repository(
        d,
        &[
            ("a.txt", "one\n"),
            (".gitattributes", "*.txt diff=planted\n"),
        ],
    );
    let ran = desk.db.path().join("ran");
    let mark = ran.to_str().unwrap().replace('\\', "/");
    let plant = |name: &str| format!("sh -c 'echo {name} >> \"{mark}\"; cat \"$1\"' x");
    write(
        d,
        ".git/hooks/post-index-change",
        &format!("#!/bin/sh\necho hook >> \"{mark}\"\n"),
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let hook = d.join(".git/hooks/post-index-change");
        std::fs::set_permissions(hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    git(d, &["config", "core.fsmonitor", &plant("watcher")]);
    git(d, &["config", "diff.external", &plant("external")]);
    git(d, &["config", "diff.planted.textconv", &plant("textconv")]);
    let project = desk.on("planted", d).await;
    write(d, "a.txt", "two\n");
    // The person's own git runs them, or this test proves nothing.
    try_git(d, &["status"]);
    try_git(d, &["diff", "HEAD"]);
    try_git(d, &["diff", "--no-ext-diff", "HEAD"]);
    let person = std::fs::read_to_string(&ran).unwrap_or_default();
    for name in ["watcher", "external", "textconv"] {
        assert!(person.contains(name), "{name} is not planted: {person:?}");
    }

    std::fs::remove_file(&ran).unwrap();
    assert_eq!(desk.read(&project).await.kinds(), [("a.txt", Modified)]);
    assert_eq!(
        shown(&desk.difference(&project, "a.txt").await),
        ["-one", "+two"]
    );
    let left = std::fs::read_to_string(&ran).ok();
    assert_eq!(left, None, "ran because a page asked");

    // Without a filter git answers wrongly, so one is not left out: it waits for the person.
    write(d, ".gitattributes", "*.txt filter=planted\n");
    git(d, &["config", "filter.planted.clean", &plant("filter")]);
    write(d, "a.txt", "three\n");
    let folder = desk.code.folder_git(&project).await.unwrap();
    let file = desk.difference(&project, "a.txt").await;
    let waiting = GitTrouble::ProgramsWaiting;
    assert!(matches!(folder, FolderGit::Unread { reason, .. } if reason == waiting));
    assert!(matches!(file, FileDifference::Unread { reason, .. } if reason == waiting));
    assert!(!ran.exists(), "ran before the person's yes");

    let shown = desk.projects.repository_settings(&project).await.unwrap();
    let yes = desk.projects.accept_repository_settings(
        "accept".into(),
        &project,
        shown.git.digest.clone(),
    );
    yes.await.unwrap();
    assert!(
        desk.read(&project)
            .await
            .kinds()
            .contains(&("a.txt", Modified))
    );
    desk.difference(&project, "a.txt").await;
    let ran = std::fs::read_to_string(&ran).unwrap_or_default();
    assert!(
        ran.contains("filter"),
        "accepted, and still kept from running"
    );
}
