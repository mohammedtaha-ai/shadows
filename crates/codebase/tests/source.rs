use std::path::Path;
use std::sync::Arc;

use codebase::Codebase;
use core_db::Storage;
use core_projects::{ProjectId, Projects};

/// A project on `dir` with its own database in a temporary folder, returned last.
async fn project_on(dir: &Path) -> (Arc<Storage>, Codebase, ProjectId, tempfile::TempDir) {
    let db = tempfile::tempdir().unwrap();
    let storage = Arc::new(
        Storage::open(&db.path().join("code.sqlite3"))
            .await
            .unwrap(),
    );
    let projects = Projects::new(storage.clone());
    let project = projects
        .create("demo".into(), "demo", "Demo", dir.to_str().unwrap())
        .await
        .unwrap()
        .id;
    let code = Codebase::new(storage.clone(), projects);
    (storage, code, project, db)
}

fn write(dir: &Path, path: &str, text: &str) {
    let full = dir.join(path);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(full, text).unwrap();
}

#[tokio::test]
async fn no_server_still_reads_source() {
    let dir = tempfile::tempdir().unwrap();
    let (_, code, p, _db) = project_on(dir.path()).await;
    write(dir.path(), "shared.unknown", "theme\nمرحبا\nback");
    let result = code.read_source(&p, "shared.unknown", 2, 1).await.unwrap();
    assert_eq!(result["text"], "مرحبا\n");
    assert_eq!(result["truncated"], true);
    write(dir.path(), "shared.unknown", "theme\nchanged");
    let next = code.read_source(&p, "shared.unknown", 2, 1).await.unwrap();
    assert_ne!(result["digest"], next["digest"]);
    assert_eq!(next["truncated"], false);
    write(dir.path(), "large", &"✨".repeat(20000));
    let r = code.read_source(&p, "large", 1, 10).await.unwrap();
    assert!(r["text"].as_str().unwrap().len() <= 32768);
    assert_eq!(r["truncated"], true);
    write(dir.path(), ".ignore", "hidden\n");
    for path in [".env", "node_modules/a", "hidden", "cert.pem", "binary"] {
        write(dir.path(), path, "a\0");
    }
    write(dir.path(), "hidden", "ignored");
    for path in [
        "../bad",
        ".env",
        "node_modules/a",
        "hidden",
        "cert.pem",
        "binary",
        "missing",
    ] {
        assert!(code.read_source(&p, path, 1, 1).await.is_err(), "{path}");
    }
    assert!(code.read_source(&p, "large", 0, 1).await.is_err());
    assert!(code.read_source(&p, "large", 1, 201).await.is_err());
}
