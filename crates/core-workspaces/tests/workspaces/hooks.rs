//! Every checkout shares one `.git`: what an agent plants there must not run in Shadows' calls.
use std::path::Path;

use core_workspaces::ApplyOutcome;

use crate::support::{World, command, exists, git, read, write};

const EVENTS: &[&str] = &[
    "commit-msg",
    "post-checkout",
    "post-commit",
    "post-index-change",
    "post-merge",
    "pre-commit",
    "pre-merge-commit",
    "prepare-commit-msg",
    "reference-transaction",
];

#[tokio::test]
async fn a_planted_hook_leaves_no_trace() {
    let world = World::new().await;
    let trace = world.tmp.path().join("trace.txt");
    let trace = trace.to_str().unwrap().replace('\\', "/");
    let script = |event: &str| format!("#!/bin/sh\necho {event} >> '{trace}'\n");
    for event in EVENTS {
        let at = format!(".git/hooks/{event}");
        write(&world.top, &at, &script(event));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(world.top.join(&at), mode).unwrap();
        }
        // Newer Git also runs hooks the settings name, wherever the hooks folder is.
        let run = format!("echo {event} >> '{trace}'");
        let key = |what: &str| format!("hook.planted-{event}.{what}");
        git(&world.top, &["config", &key("event"), event]);
        git(&world.top, &["config", &key("command"), &run]);
    }
    write(world.tmp.path(), "monitor.sh", &script("fsmonitor"));
    let run = format!("sh '{}/monitor.sh'", world.tmp.path().display());
    let run = run.replace('\\', "/");
    git(&world.top, &["config", "core.fsmonitor", &run]);
    // They do run for the person's own commands.
    git(&world.top, &["commit", "-q", "--allow-empty", "-m", "mine"]);
    let ran = read(world.tmp.path(), "trace.txt");
    assert!(
        ran.contains("post-commit") && ran.contains("fsmonitor"),
        "{ran}"
    );
    std::fs::remove_file(world.tmp.path().join("trace.txt")).unwrap();

    let service = &world.workspaces;
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder).to_path_buf();
    write(&folder, "a.txt", "the agent's\n");
    service.keep_agent_work(&work.id, "Codex").await.unwrap();
    write(&folder, "m.txt", "mine\n");
    let result = service.keep_person_work(&work.id).await.unwrap().unwrap();
    service.send_ready(&work.id, &result).await.unwrap();
    let prepared = world.prepared(&[&work]).await;
    service.prepared_folder(&prepared.id).await.unwrap();
    let applied = world.apply(&prepared).await;
    assert!(
        matches!(applied, ApplyOutcome::Applied { .. }),
        "{applied:?}"
    );
    service.undo(command(), &work.id).await.unwrap();
    service.delete(command(), &work.id, false).await.unwrap();
    if exists(world.tmp.path(), "trace.txt") {
        panic!("ran: {}", read(world.tmp.path(), "trace.txt"));
    }
}
