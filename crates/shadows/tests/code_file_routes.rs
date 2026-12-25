//! The person's editor over HTTP: a file opened, saved, and met again after another program
//! wrote it. What a save keeps of a file is `codebase`'s to test.

use serde_json::{Value, json};

use crate::app;

use app::{App, call, fresh_command, shut_down_app, test_app_at};

async fn save(app: &App, command: &str, base: &Value, text: &str) -> (u16, Value) {
    let path = format!("/api/projects/{}/code/file", app.project);
    let body = json!({ "command_id": command, "path": "notes.txt", "base": base, "text": text });
    call(app, "PUT", &path, Some(body)).await
}

#[tokio::test]
async fn the_person_opens_a_file_saves_it_and_meets_a_newer_one() {
    let folder = tempfile::tempdir().unwrap();
    let app = test_app_at(folder.path()).await;
    let project = app.core.projects().get(&app.project).await.unwrap();
    let file = std::path::Path::new(&project.directory.unwrap()).join("notes.txt");
    std::fs::write(&file, "one\r\ntwo\r\n").unwrap();
    let open = format!("/api/projects/{}/code/file?path=notes.txt", app.project);

    let (status, opened) = call(&app, "GET", &open, None).await;
    assert_eq!(status, 200, "{opened}");
    assert_eq!(opened["state"], "text");
    assert_eq!(opened["text"], "one\ntwo\n");

    let command = fresh_command();
    let (status, saved) = save(&app, &command, &opened["hash"], "one\n2\n").await;
    assert_eq!((status, saved["outcome"].as_str()), (200, Some("saved")));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\r\n2\r\n");
    let (_, again) = save(&app, &command, &opened["hash"], "one\n2\n").await;
    assert_eq!(again, saved, "the same command answers what it saved");
    let (status, _) = save(&app, &command, &opened["hash"], "another text\n").await;
    assert_eq!(status, 409);

    // The hash opened first is no longer the file's: nothing is written over it.
    let (status, newer) = save(&app, &fresh_command(), &opened["hash"], "mine\n").await;
    assert_eq!((status, newer["outcome"].as_str()), (200, Some("changed")));
    assert_eq!(newer["current"]["text"], "one\n2\n");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\r\n2\r\n");

    let outside = format!("/api/projects/{}/code/file?path=../x", app.project);
    assert_eq!(call(&app, "GET", &outside, None).await.0, 422);
    let git = format!("/api/projects/{}/code/git", app.project);
    let (status, git) = call(&app, "GET", &git, None).await;
    assert_eq!(status, 200, "{git}");
    assert!(git["state"].is_string());
    let difference = |path: &str| {
        let project = &app.project;
        format!("/api/projects/{project}/code/difference?path={path}")
    };
    let (status, notes) = call(&app, "GET", &difference("notes.txt"), None).await;
    assert_eq!(status, 200, "{notes}");
    assert!(notes["state"].is_string());
    assert_eq!(call(&app, "GET", &difference("../x"), None).await.0, 422);
    shut_down_app(app).await;
}

/// A file at the bound whose every byte JSON writes as two: axum's own 2 MB would refuse
/// the save, and the person would lose the edit.
#[tokio::test]
async fn the_largest_file_can_be_saved() {
    let folder = tempfile::tempdir().unwrap();
    let app = test_app_at(folder.path()).await;
    let project = app.core.projects().get(&app.project).await.unwrap();
    let file = std::path::Path::new(&project.directory.unwrap()).join("notes.txt");
    let before = "\"\n".repeat(shadows_core::MAX_FILE_BYTES as usize / 2);
    std::fs::write(&file, &before).unwrap();
    let open = format!("/api/projects/{}/code/file?path=notes.txt", app.project);
    let (status, opened) = call(&app, "GET", &open, None).await;
    assert_eq!((status, opened["state"].as_str()), (200, Some("text")));

    let after = format!("'{}", &before[1..]);
    let (status, saved) = save(&app, &fresh_command(), &opened["hash"], &after).await;
    assert_eq!((status, saved["outcome"].as_str()), (200, Some("saved")));
    assert!(std::fs::read_to_string(&file).unwrap() == after);
    shut_down_app(app).await;
}
