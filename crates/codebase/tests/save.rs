//! Opening one file of a project and saving it, on real folders.

use std::path::Path;
use std::sync::Arc;

use codebase::{
    Asker, Codebase, CodebaseError, FileContent, FileSave, LineEndings, MAX_FILE_BYTES, NotSaved,
    ProjectFile, SaveOutcome,
};
use core_db::{Storage, StorageError};
use core_projects::{ProjectId, Projects};

struct Desk {
    dir: tempfile::TempDir,
    code: Codebase,
    project: ProjectId,
    _db: tempfile::TempDir,
}

impl Desk {
    async fn new() -> Self {
        let (dir, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let file = db.path().join("code.sqlite3");
        let storage = Arc::new(Storage::open(&file).await.unwrap());
        let projects = Projects::new(storage.clone());
        let folder = dir.path().to_str().unwrap();
        let made = projects.create("demo".into(), "demo", "Demo", folder).await;
        Self {
            project: made.unwrap().id,
            code: Codebase::new(storage, projects),
            dir,
            _db: db,
        }
    }

    fn put(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let full = self.dir.path().join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, bytes).unwrap();
    }

    fn bytes(&self, path: &str) -> Vec<u8> {
        std::fs::read(self.dir.path().join(path)).unwrap()
    }

    async fn open(&self, path: &str) -> ProjectFile {
        self.code.file(&self.project, path).await.unwrap()
    }

    /// The text and the digest of a file that opens as text.
    async fn text(&self, path: &str) -> (String, String) {
        match self.open(path).await.content {
            FileContent::Text { text, hash, .. } => (text, hash),
            other => panic!("{path} is {other:?}"),
        }
    }

    async fn save(
        &self,
        id: &str,
        path: &str,
        base: Option<&str>,
        text: &str,
    ) -> Result<SaveOutcome, CodebaseError> {
        let save = FileSave {
            path: path.into(),
            base: base.map(String::from),
            text: text.into(),
        };
        let me = Asker::Person(&self.project);
        self.code.save_file(id.into(), me, save).await
    }
}

/// What a refused save says.
fn reason(outcome: SaveOutcome) -> NotSaved {
    match outcome {
        SaveOutcome::NotSaved { reason, .. } => reason,
        other => panic!("saved or changed: {other:?}"),
    }
}

/// What a folder holds: a draft a save left would be among it.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn a_saved_line_leaves_every_other_byte_as_it_was() {
    let desk = Desk::new().await;
    let cases = [
        ("lf.txt", "one\nold\nthree\n"),
        ("crlf.txt", "one\r\nold\r\nthree"),
        ("src/مجلد جديد/ملف نصي.txt", "\u{feff}واحد\r\nold\r\nثلاثة"),
        ("mixed.txt", "one\r\nold\nthree\r\n\n\rlast"),
        ("one.txt", "old"),
    ];
    for (path, before) in cases {
        desk.put(path, before);
        let (text, hash) = desk.text(path).await;
        assert!(!text.contains(['\r', '\u{feff}']), "{path}: {text:?}");
        let edited = text.replace("old", "جديد");
        let saved = desk.save(path, path, Some(&hash), &edited).await.unwrap();
        let after = before.replace("old", "جديد");
        assert_eq!(desk.bytes(path), after.as_bytes(), "{path}");
        // The answer is the base of the next save.
        let (_, hash) = desk.text(path).await;
        assert_eq!(saved, SaveOutcome::Saved { hash }, "{path}");
    }
    let FileContent::Text {
        line_endings,
        bom,
        final_newline,
        ..
    } = desk.open("src/مجلد جديد/ملف نصي.txt").await.content
    else {
        panic!("not text");
    };
    assert_eq!(
        (line_endings, bom, final_newline),
        (LineEndings::Crlf, true, false)
    );
}

#[tokio::test]
async fn a_save_over_a_newer_file_writes_nothing_and_answers_it() {
    let desk = Desk::new().await;
    desk.put("a.txt", "one\n");
    let (_, hash) = desk.text("a.txt").await;
    desk.put("a.txt", "theirs\n");
    let changed = desk.save("1", "a.txt", Some(&hash), "mine\n").await;
    let current = desk.open("a.txt").await;
    assert_eq!(changed.unwrap(), SaveOutcome::Changed { current });
    assert_eq!(desk.bytes("a.txt"), b"theirs\n");

    // A new file does not cover one that is there.
    let made = desk.save("2", "a.txt", None, "mine\n").await.unwrap();
    assert!(matches!(made, SaveOutcome::Changed { .. }), "{made:?}");
    assert_eq!(desk.bytes("a.txt"), b"theirs\n");

    // Nor is one deleted meanwhile brought back unasked.
    std::fs::remove_file(desk.dir.path().join("a.txt")).unwrap();
    let gone = desk.save("3", "a.txt", Some(&hash), "mine\n").await;
    let SaveOutcome::Changed { current } = gone.unwrap() else {
        panic!("a deleted file was written");
    };
    assert_eq!(current.content, FileContent::Missing);
    assert!(names(desk.dir.path()).is_empty());
}

#[tokio::test]
async fn of_two_saves_at_once_one_is_kept_and_the_other_told() {
    let desk = Desk::new().await;
    desk.put("a.txt", "one\n");
    for round in 0..20 {
        let (_, base) = desk.text("a.txt").await;
        let (left, right) = (format!("left {round}\n"), format!("right {round}\n"));
        let ids = (format!("l{round}"), format!("r{round}"));
        let (l, r) = tokio::join!(
            desk.save(&ids.0, "a.txt", Some(&base), &left),
            desk.save(&ids.1, "a.txt", Some(&base), &right),
        );
        let (kept, told) = match (l.unwrap(), r.unwrap()) {
            (SaveOutcome::Saved { .. }, SaveOutcome::Changed { current }) => (left, current),
            (SaveOutcome::Changed { current }, SaveOutcome::Saved { .. }) => (right, current),
            both => panic!("{both:?}"),
        };
        assert_eq!(desk.bytes("a.txt"), kept.as_bytes());
        assert_eq!(told, desk.open("a.txt").await);
    }
}

#[tokio::test]
async fn the_same_save_again_is_the_same_save() {
    let desk = Desk::new().await;
    desk.put("a.txt", "one\n");
    let (_, base) = desk.text("a.txt").await;
    let first = desk.save("1", "a.txt", Some(&base), "two\n").await.unwrap();
    desk.put("a.txt", "three\n");
    let again = desk.save("1", "a.txt", Some(&base), "two\n").await.unwrap();
    assert_eq!(first, again);
    assert_eq!(desk.bytes("a.txt"), b"three\n", "nothing was written again");
    let other = desk.save("1", "a.txt", Some(&base), "four\n").await;
    assert!(matches!(
        other,
        Err(CodebaseError::Storage(StorageError::CommandConflict))
    ));

    // A save whose record was lost finds its own text there.
    desk.put("a.txt", "two\n");
    let lost = desk.save("2", "a.txt", Some(&base), "two\n").await.unwrap();
    assert_eq!(first, lost);
}

#[tokio::test]
async fn a_new_file_is_made_with_its_folders() {
    let desk = Desk::new().await;
    let path = "وثائق/خطة جديدة.md";
    let made = desk.save("1", path, None, "أول\r\nثان").await;
    assert!(matches!(made.unwrap(), SaveOutcome::Saved { .. }));
    assert_eq!(desk.bytes(path), "أول\r\nثان".as_bytes(), "as given");
    let below = desk.save("2", &format!("{path}/a.txt"), None, "x").await;
    assert_eq!(reason(below.unwrap()), NotSaved::NotAFolder);
}

#[tokio::test]
async fn a_path_out_of_the_project_or_into_git_is_refused() {
    let desk = Desk::new().await;
    desk.put("a.txt", "one\n");
    desk.put(".git/config", "[core]\n");
    desk.put("sub/.git/HEAD", "ref: x\n");
    let outside = desk.dir.path().join("a.txt");
    let mut refused = vec![
        "",
        ".",
        "..",
        "../a.txt",
        "sub/../../a.txt",
        "..\\a.txt",
        "/etc/passwd",
        "\\\\host\\share\\a.txt",
        "\\\\?\\C:\\a.txt",
        "C:a.txt",
        "a.txt:x",
        "a.txt::$DATA",
        ".git/config",
        ".GIT/config",
        ".Git\\config",
        "./.git/new",
        ".git./config",
        ".git /config",
        ".git::$INDEX_ALLOCATION/config",
        "GIT~1/config",
        "sub/.git/HEAD",
        "a\0.txt",
        "a\n.txt",
        outside.to_str().unwrap(),
    ];
    if cfg!(windows) {
        refused.extend([
            "NUL",
            "con.txt",
            "sub/AUX",
            "com1.log",
            "LPT9",
            "COM¹",
            "nul .txt",
            "CONOUT$",
            "a.txt.",
            "a.txt ",
            "sub /a.txt",
            "a?.txt",
            "a*.txt",
            "...",
        ]);
    }
    for path in refused {
        let read = desk.code.file(&desk.project, path).await;
        assert!(
            matches!(read, Err(CodebaseError::InvalidCommand(_))),
            "{path:?} read: {read:?}"
        );
        let saved = desk.save(path, path, None, "x").await;
        assert!(
            matches!(saved, Err(CodebaseError::InvalidCommand(_))),
            "{path:?} saved: {saved:?}"
        );
        let differs = desk.code.file_difference(&desk.project, path).await;
        assert!(differs.is_err(), "{path:?} compared: {differs:?}");
    }
    assert_eq!(desk.bytes(".git/config"), b"[core]\n");
    assert_eq!(names(desk.dir.path()), [".git", "a.txt", "sub"]);
}

/// A folder link: a junction on Windows, which needs no right to make.
fn link(to: &Path, at: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap();
    #[cfg(windows)]
    {
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([at, to])
            .output()
            .unwrap();
        assert!(made.status.success());
    }
}

#[tokio::test]
async fn nothing_is_read_or_written_through_a_link() {
    let desk = Desk::new().await;
    let away = tempfile::tempdir().unwrap();
    std::fs::write(away.path().join("a.txt"), "away\n").unwrap();
    link(away.path(), &desk.dir.path().join("out"));
    desk.put(".git/config", "[core]\n");
    link(&desk.dir.path().join(".git"), &desk.dir.path().join("in"));
    let hash = "0".repeat(64);
    for path in ["out/a.txt", "out/new.txt", "out/new/b.txt", "in/config"] {
        let read = desk.code.file(&desk.project, path).await;
        assert!(read.is_err(), "{path}: {read:?}");
        for base in [None, Some(hash.as_str())] {
            let saved = desk.save(path, path, base, "x").await;
            assert!(saved.is_err(), "{path}: {saved:?}");
        }
    }
    assert_eq!(names(away.path()), ["a.txt"]);
    assert_eq!(desk.bytes("out/a.txt"), b"away\n");
}

#[tokio::test]
async fn what_is_not_text_says_what_it_is_and_is_not_saved() {
    let desk = Desk::new().await;
    desk.put("image.png", b"\x89PNG\0\0");
    desk.put("utf16.txt", b"\xff\xfeh\0i\0");
    desk.put("arabic.txt", b"\xe3\xd1\xcd\xc8\xc7");
    desk.put("folder/a.txt", "a");
    let limit = MAX_FILE_BYTES;
    desk.put("large.txt", "x".repeat(limit as usize + 1));
    desk.put("full.txt", "x".repeat(limit as usize));
    for name in [
        ".env",
        ".env.local",
        ".envrc",
        "server.pem",
        "id_rsa_work",
        "aws/credentials",
        "credentials.json",
    ] {
        desk.put(name, "SECRET_CANARY");
        let file = desk.open(name).await;
        assert_eq!(file.content, FileContent::HoldsSecrets, "{name}");
        let saved = desk.save(name, name, None, "x").await.unwrap();
        assert_eq!(reason(saved), NotSaved::HoldsSecrets, "{name}");
        assert_eq!(desk.bytes(name), b"SECRET_CANARY");
    }
    for name in [".env.example", "credentials.rs", "id_list.py", "id_rsa.pub"] {
        desk.put(name, "open\n");
        assert_eq!(desk.text(name).await.0, "open\n", "{name}");
    }
    let binary = FileContent::Binary { size: 6 };
    assert_eq!(desk.open("image.png").await.content, binary);
    let utf_16 = FileContent::OtherEncoding { size: 6 };
    assert_eq!(desk.open("utf16.txt").await.content, utf_16);
    let windows_1256 = FileContent::OtherEncoding { size: 5 };
    assert_eq!(desk.open("arabic.txt").await.content, windows_1256);
    assert_eq!(desk.open("folder").await.content, FileContent::Folder);
    assert_eq!(desk.open("gone.txt").await.content, FileContent::Missing);
    let size = limit + 1;
    assert_eq!(
        desk.open("large.txt").await.content,
        FileContent::TooLarge { size, limit }
    );
    let (full, hash) = desk.text("full.txt").await;
    let over = full + "y";
    let grown = desk.save("grown", "full.txt", Some(&hash), &over).await;
    assert_eq!(reason(grown.unwrap()), NotSaved::TooLarge);
    let covered = desk.save("covered", "image.png", None, "x").await.unwrap();
    assert!(matches!(covered, SaveOutcome::Changed { .. }));
    assert_eq!(desk.bytes("image.png"), b"\x89PNG\0\0");
}

#[tokio::test]
async fn an_agent_saves_nothing_here() {
    let desk = Desk::new().await;
    for asker in [Asker::Grant(&desk.project), Asker::External(&desk.project)] {
        let save = FileSave {
            path: "a.txt".into(),
            base: None,
            text: "x".into(),
        };
        let refused = desk.code.save_file("1".into(), asker, save).await;
        assert!(matches!(refused, Err(CodebaseError::GrantScope(_))));
    }
    assert!(names(desk.dir.path()).is_empty());
}

#[tokio::test]
async fn a_read_only_file_is_left_as_it_is() {
    let desk = Desk::new().await;
    desk.put("a.txt", "one\n");
    let file = desk.dir.path().join("a.txt");
    let before = std::fs::metadata(&file).unwrap().permissions();
    let mut read_only = before.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&file, read_only).unwrap();
    let (_, hash) = desk.text("a.txt").await;
    let saved = desk.save("1", "a.txt", Some(&hash), "two\n").await.unwrap();
    assert_eq!(reason(saved), NotSaved::ReadOnly);
    assert_eq!(desk.bytes("a.txt"), b"one\n");
    // So the temporary folder can go.
    std::fs::set_permissions(&file, before).unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn a_saved_file_keeps_its_mode() {
    use std::os::unix::fs::PermissionsExt;
    let desk = Desk::new().await;
    desk.put("run.sh", "old\n");
    let file = desk.dir.path().join("run.sh");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o750)).unwrap();
    let (_, hash) = desk.text("run.sh").await;
    let saved = desk.save("1", "run.sh", Some(&hash), "new\n").await;
    assert!(matches!(saved.unwrap(), SaveOutcome::Saved { .. }));
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o750);
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};

    fn icacls(file: &Path, args: &[&str]) -> String {
        let told = std::process::Command::new("icacls")
            .arg(file)
            .args(args)
            .output()
            .unwrap();
        assert!(told.status.success(), "icacls {args:?}");
        String::from_utf8_lossy(&told.stdout).into_owned()
    }

    /// Opens `file` as another program would, sharing only what `share` says.
    fn hold(file: &Path, share: u32) -> std::fs::File {
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(share)
            .open(file)
            .unwrap()
    }

    #[tokio::test]
    async fn a_file_another_program_holds_open_is_named_and_left() {
        let desk = Desk::new().await;
        desk.put("a.txt", "one\n");
        let (_, hash) = desk.text("a.txt").await;
        let file = desk.dir.path().join("a.txt");
        const READ: u32 = 1;
        const READ_WRITE: u32 = 3;
        for share in [READ, READ_WRITE] {
            let held = hold(&file, share);
            let saved = desk.save("1", "a.txt", Some(&hash), "two\n").await.unwrap();
            assert_eq!(reason(saved), NotSaved::InUse, "share {share}");
            drop(held);
            assert_eq!(desk.bytes("a.txt"), b"one\n");
        }
        // Held so that nobody may even read it.
        let held = hold(&file, 0);
        let read = desk.open("a.txt").await.content;
        let in_use = codebase::AccessTrouble::InUse;
        assert!(
            matches!(&read, FileContent::Unreadable { reason, .. } if *reason == in_use),
            "{read:?}"
        );
        drop(held);
        assert_eq!(names(desk.dir.path()), ["a.txt"]);
        // Let go, the same save is made.
        let saved = desk.save("1", "a.txt", Some(&hash), "two\n").await.unwrap();
        assert!(matches!(saved, SaveOutcome::Saved { .. }), "{saved:?}");
    }

    #[tokio::test]
    async fn a_saved_file_keeps_its_attributes_its_streams_and_who_may_use_it() {
        let desk = Desk::new().await;
        desk.put("a.txt", "old\n");
        let file = desk.dir.path().join("a.txt");
        std::fs::write(desk.dir.path().join("a.txt:note"), "kept").unwrap();
        // Everyone may read this one file, which its folder does not say.
        icacls(&file, &["/grant", "*S-1-1-0:(R)"]);
        let hide = std::process::Command::new("attrib")
            .arg("+H")
            .arg(&file)
            .status()
            .unwrap();
        assert!(hide.success());
        let facts = || {
            let meta = std::fs::metadata(&file).unwrap();
            (icacls(&file, &[]), meta.file_attributes())
        };
        let before = facts();
        let (_, hash) = desk.text("a.txt").await;
        let saved = desk.save("1", "a.txt", Some(&hash), "new\n").await.unwrap();
        assert!(matches!(saved, SaveOutcome::Saved { .. }), "{saved:?}");
        assert_eq!(before, facts());
        assert_eq!(desk.bytes("a.txt"), b"new\n");
        assert_eq!(desk.bytes("a.txt:note"), b"kept");
    }

    #[tokio::test]
    async fn a_name_in_another_case_saves_the_same_file() {
        let desk = Desk::new().await;
        desk.put("Src/Main.rs", "old\n");
        assert_eq!(desk.open("src/main.RS").await.path, "Src/Main.rs");
        let (_, hash) = desk.text("src/main.RS").await;
        let saved = desk.save("1", "src/main.RS", Some(&hash), "new\n").await;
        assert!(matches!(saved.unwrap(), SaveOutcome::Saved { .. }));
        assert_eq!(names(&desk.dir.path().join("Src")), ["Main.rs"]);
        assert_eq!(desk.bytes("Src/Main.rs"), b"new\n");
    }

    #[tokio::test]
    async fn a_path_past_260_characters_is_opened_and_saved() {
        let desk = Desk::new().await;
        let deep = format!("{}/ملف.txt", vec!["مجلد طويل الاسم جدا"; 14].join("/"));
        assert!(desk.dir.path().join(&deep).as_os_str().len() > 260);
        let made = desk.save("1", &deep, None, "old\n").await.unwrap();
        assert!(matches!(made, SaveOutcome::Saved { .. }), "{made:?}");
        let (_, hash) = desk.text(&deep).await;
        let saved = desk.save("2", &deep, Some(&hash), "new\n").await.unwrap();
        assert!(matches!(saved, SaveOutcome::Saved { .. }), "{saved:?}");
        assert_eq!(desk.text(&deep).await.0, "new\n");
    }
}
