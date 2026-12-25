//! A file no language server will answer for: the question ends at once, and
//! what the file defines is read from it as it stands.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use codebase::{
    AddedServer, Asker, Codebase, CodebaseConfig, LspAnswer, LspOperation, LspQuestion, ServerState,
};
use core_db::Storage;
use core_projects::{ProjectId, Projects};

/// The project on `dir`, its worker listing it once; its database's folder comes last.
async fn project_on(dir: &Path) -> (Codebase, ProjectId, tempfile::TempDir) {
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
    let code = Codebase::new(storage, projects);
    code.start(CodebaseConfig::default()).await.unwrap();
    (code, project, db)
}

/// How a question about `a.zed` stands, and how long it took.
async fn asked(code: &Codebase, project: &ProjectId) -> (Option<ServerState>, Duration) {
    let began = Instant::now();
    let question = LspQuestion {
        operation: LspOperation::DocumentSymbol,
        file: Some("a.zed".into()),
        line: None,
        character: None,
        query: None,
        project: None,
    };
    let answer = code.lsp(Asker::Person(project), question).await.unwrap();
    let LspAnswer::NoServer { state, .. } = answer else {
        panic!("{answer:?}");
    };
    (state, began.elapsed())
}

/// A wait for a server that never comes held a task's contract check for 20 s a file.
#[tokio::test]
async fn a_server_that_will_not_start_is_not_waited_for() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.zed"), "x\n").unwrap();
    let (code, project, _db) = project_on(dir.path()).await;
    // This program is on any machine that runs the test, so only the switch stops it.
    let here = std::env::current_exe().unwrap();
    for (id, command, off, state) in [
        (
            "absent",
            "no-such-server-here",
            false,
            ServerState::NotInstalled,
        ),
        ("switched", here.to_str().unwrap(), true, ServerState::Off),
    ] {
        let server = AddedServer {
            id: id.into(),
            command: command.into(),
            args: Vec::new(),
            extensions: vec![".zed".into()],
        };
        if off {
            // Its extension belongs to the switched one alone.
            code.remove_server("gone".into(), "absent").await.unwrap();
        }
        code.add_server(format!("add {id}"), server).await.unwrap();
        code.set_server_off(format!("switch {id}"), id, off)
            .await
            .unwrap();
        code.refresh_inventory(Asker::Person(&project))
            .await
            .unwrap();
        let (found, took) = asked(&code, &project).await;
        assert_eq!(found, Some(state), "{id}");
        assert!(took < Duration::from_secs(10), "{id}: {took:?}");
    }
    code.shut_down_for_test().await;
}

#[tokio::test]
async fn a_files_definitions_are_read_as_it_stands_now() {
    let dir = tempfile::tempdir().unwrap();
    let (code, p, _db) = project_on(dir.path()).await;
    let write = |path: &str, text: &str| std::fs::write(dir.path().join(path), text).unwrap();
    write("orders.js", "export const add = () => 1\nconst LIMIT = 5\n");
    // Just written: no scan has stored it.
    let found = code.definitions(&p, "orders.js").await.unwrap().unwrap();
    let found: Vec<_> = found
        .iter()
        .map(|s| (s.kind.as_str(), s.name.as_str()))
        .collect();
    assert_eq!(found, [("function", "add"), ("constant", "LIMIT")]);
    write("big.js", &"function a() {}\n".repeat(70_000));
    write("notes.md", "# add\n");
    write("page.css", ".card { color: red }\n");
    write("bytes.js", "function a() {}\0");
    for path in ["big.js", "notes.md", "page.css", "bytes.js", "gone.js"] {
        assert_eq!(code.definitions(&p, path).await.unwrap(), None, "{path}");
    }
    assert!(code.definitions(&p, "../orders.js").await.is_err());
    code.shut_down_for_test().await;
}
