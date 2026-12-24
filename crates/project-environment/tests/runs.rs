//! The commands of a project, run for real.
#![cfg(unix)]
use core_db::Storage;
use core_grants::Writer;
use core_projects::{ProjectId, Projects};
use core_secrets::{SecretKey, Secrets};
use project_environment::{
    CommandKind, CommandLine, Environment, EnvironmentContent, EnvironmentError, RunCommand,
    RunState, Variable,
};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

async fn open(folder: &Path) -> Environment {
    let storage = Arc::new(Storage::open(&folder.join("core.db")).await.unwrap());
    let key = SecretKey::from_bytes([7; 32]);
    let secrets = Secrets::new(storage.clone(), Some(key));
    Environment::new(storage.clone(), Projects::new(storage), secrets)
}

async fn project(folder: &Path) -> ProjectId {
    let storage = Arc::new(Storage::open(&folder.join("core.db")).await.unwrap());
    let directory = folder.join("project");
    std::fs::create_dir_all(&directory).unwrap();
    Projects::new(storage)
        .create("p".into(), "p", "P", directory.to_str().unwrap())
        .await
        .unwrap()
        .id
}

fn shell(id: &str, line: &str) -> RunCommand {
    RunCommand {
        id: id.into(),
        name: id.into(),
        kind: CommandKind::Dev,
        run: CommandLine::Shell { line: line.into() },
        folder: None,
        port: None,
        url: None,
        auto_start: false,
    }
}

async fn save(environment: &Environment, project: &ProjectId, line: &str) {
    let content = EnvironmentContent {
        variables: vec![Variable {
            name: "GREETING".into(),
            value: "hello".into(),
        }],
        commands: vec![shell("dev", line)],
        ..Default::default()
    };
    environment
        .save("s".into(), project, &Writer::Person, 0, content.clone())
        .await
        .unwrap();
    let stale = environment
        .save("t".into(), project, &Writer::Person, 0, content)
        .await;
    assert!(matches!(stale, Err(EnvironmentError::Stale { current: 1 })));
}

fn alive(pid: &str) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    stat.rsplit_once(") ")
        .is_some_and(|(_, rest)| !rest.starts_with('Z'))
}

#[tokio::test]
async fn a_command_gets_the_secret_shows_none_of_it_and_stops_with_its_children() {
    let folder = tempfile::tempdir().unwrap();
    let project = project(folder.path()).await;
    let environment = open(folder.path()).await;
    save(
        &environment,
        &project,
        "sleep 300 & echo $! > child; echo \"$GREETING $API_KEY ${#API_KEY}\"; wait",
    )
    .await;
    environment
        .set_secret("k".into(), &project, "API_KEY", "sk-very-secret")
        .await
        .unwrap();
    let view = environment.view(&project).await.unwrap();
    assert!(!serde_json::to_string(&view).unwrap().contains("sk-very"));

    let run = environment.run(&project, "dev", false).await.unwrap();
    assert_eq!(run.state, RunState::Running);
    let output = environment
        .output(&project, "dev", 10, Duration::from_millis(500))
        .await
        .unwrap();
    assert_eq!(output.lines, ["hello [secret API_KEY] 14"]);

    let child = std::fs::read_to_string(folder.path().join("project/child")).unwrap();
    assert!(alive(child.trim()));
    let stopped = environment.stop(&project, "dev").await.unwrap();
    assert_eq!(stopped.state, RunState::Stopped);
    assert!(!alive(child.trim()), "the command's child outlived it");
}

#[tokio::test]
async fn the_next_daemon_ends_what_a_killed_one_left() {
    let folder = tempfile::tempdir().unwrap();
    let project = project(folder.path()).await;
    let killed = open(folder.path()).await;
    save(&killed, &project, "sleep 300 & echo $! > child; wait").await;
    let run = killed.run(&project, "dev", false).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(alive(&run.pid.unwrap().to_string()));

    let next = open(folder.path()).await;
    next.start().await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let child = std::fs::read_to_string(folder.path().join("project/child")).unwrap();
    assert!(!alive(child.trim()));
}

#[tokio::test]
async fn setup_runs_once_for_the_executors_and_a_failed_one_says_why() {
    let folder = tempfile::tempdir().unwrap();
    let project = project(folder.path()).await;
    let environment = open(folder.path()).await;
    let script = |text: &str| EnvironmentContent {
        setup: project_environment::SetupScripts {
            linux: Some(text.into()),
            macos: Some(text.into()),
            windows: None,
        },
        ..Default::default()
    };
    let save = async |id: &str, revision, text: &str| {
        environment
            .save(id.into(), &project, &Writer::Person, revision, script(text))
            .await
            .unwrap()
    };
    save("a", 0, "echo x >> ran").await;
    environment.ensure_setup(&project).await.unwrap();
    environment.ensure_setup(&project).await.unwrap();
    let ran = std::fs::read_to_string(folder.path().join("project/ran")).unwrap();
    assert_eq!(ran, "x\n");
    save("b", 1, "echo no database; false").await;
    let refused = environment.ensure_setup(&project).await.unwrap_err();
    assert!(refused.to_string().contains("no database"), "{refused}");
}
