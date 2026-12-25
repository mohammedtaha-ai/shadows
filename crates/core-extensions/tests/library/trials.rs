//! What was really tried here: a check runs only when the person asks, and its answer belongs to
//! exactly the content it ran over.
use super::{World, warm_node, world};
use core_extensions::{ExtensionKind, Extensions, ExtensionsError, ItemTrial, NotRun, TriedState};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const SKILL: ExtensionKind = ExtensionKind::Skill;
/// One line of the script the example skill adds orders up with.
const RIGHT: &str = "kind === 'refund' ? -1 : 1";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/order-total")
}

/// The example skill in a folder of its own, to be changed before it is imported.
fn order_total(w: &World, folder: &str) -> PathBuf {
    let target = w._tmp.path().join(folder);
    for file in [
        "SKILL.md",
        "scripts/total.mjs",
        "trial.json",
        "trial/orders.csv",
        "trial/good.json",
        "trial/check.mjs",
    ] {
        let to = target.join(file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(fixture().join(file), to).unwrap();
    }
    target
}

/// A skill whose check is one script of the test's own.
fn with_check(w: &World, name: &str, script: &str, seconds: u64) -> PathBuf {
    let path = super::source(w, SKILL, name);
    std::fs::create_dir_all(path.join("trial")).unwrap();
    std::fs::write(path.join("trial/check.mjs"), script).unwrap();
    std::fs::write(path.join("trial/in.txt"), "in").unwrap();
    std::fs::write(path.join("trial/good.txt"), "good").unwrap();
    let trial = json!({
        "example": {"input": "trial/in.txt", "good": "trial/good.txt"},
        "check": {"command": ["node", "trial/check.mjs"], "seconds": seconds},
        "limits": ["Only for this test."]
    });
    std::fs::write(path.join("trial.json"), trial.to_string()).unwrap();
    path
}

async fn import(w: &World, command: &str, path: &Path) -> String {
    let added = w.extensions.add_extension(command.into(), SKILL, path);
    added.await.unwrap().id
}

async fn view(w: &World, id: &str) -> ItemTrial {
    w.extensions.item_trial(SKILL, id).await.unwrap()
}

async fn press(w: &World, command: &str, id: &str) -> ItemTrial {
    let digest = view(w, id).await.digest;
    let run = w.extensions.try_item(command.into(), SKILL, id, &digest);
    run.await.unwrap()
}

fn state(trial: &ItemTrial) -> Option<TriedState> {
    trial.tried.as_ref().map(|tried| tried.state)
}

/// What the item's row in the library says.
async fn row(w: &World, id: &str) -> Option<TriedState> {
    let library = w.extensions.extensions().await.unwrap();
    library.tried.get(id).map(|tried| tried.state)
}

#[tokio::test]
async fn a_check_passes_the_right_work_and_fails_a_planted_wrong_one() {
    let w = world().await;
    warm_node().await;
    let path = order_total(&w, "right");
    let id = import(&w, "right", &path).await;
    // Importing, listing and opening ran nothing.
    let before = view(&w, &id).await;
    assert_eq!((state(&before), row(&w, &id).await), (None, None));
    let trial = before.trial.unwrap();
    assert_eq!(trial.command[..2], ["node", "trial/check.mjs"]);
    assert!(trial.input.text.contains("refund,SAR,20.05"));

    let after = press(&w, "try", &id).await;
    assert_eq!(state(&after), Some(TriedState::Passed));
    assert_eq!(after.output.as_deref(), Some("Every total is right."));
    assert_eq!(row(&w, &id).await, Some(TriedState::Passed));

    // The same skill with one wrong line: what was tried is no longer what is here.
    let remove = w.extensions.delete_extension("remove".into(), SKILL, &id);
    remove.await.unwrap();
    let script = path.join("scripts/total.mjs");
    let planted = std::fs::read_to_string(&script)
        .unwrap()
        .replace(RIGHT, "1");
    std::fs::write(&script, planted).unwrap();
    let id = import(&w, "wrong", &path).await;
    let earlier = Some(TriedState::EarlierVersion);
    assert_eq!(state(&view(&w, &id).await), earlier);
    assert_eq!(row(&w, &id).await, earlier);

    let after = press(&w, "try-wrong", &id).await;
    assert_eq!(state(&after), Some(TriedState::Failed));
    let output = after.output.unwrap();
    assert_eq!(output, "SAR: 140.35, and it should be 100.25");
}

#[tokio::test]
async fn content_changed_where_it_lies_is_an_earlier_version_and_is_not_run() {
    let w = world().await;
    warm_node().await;
    let id = import(&w, "add", &order_total(&w, "kept")).await;
    let shown = press(&w, "try", &id).await.digest;
    let skill = w._tmp.path().join("home/library").join(&id);
    let other = "---\nname: order-total\ndescription: Other\n---\n";
    std::fs::write(skill.join("SKILL.md"), other).unwrap();
    assert_eq!(row(&w, &id).await, Some(TriedState::EarlierVersion));
    // The page showed another command's content, so its button runs nothing.
    let run = w.extensions.try_item("again".into(), SKILL, &id, &shown);
    assert!(matches!(run.await, Err(ExtensionsError::NativeConflict)));
}

#[tokio::test]
async fn a_trial_is_refused_by_the_name_of_what_is_wrong() {
    let w = world().await;
    let good: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture().join("trial.json")).unwrap()).unwrap();
    let shell_line = json!("node trial/check.mjs | tee log");
    let cases = [
        ("stars", "", "stars", json!(5)),
        ("string", "/check", "command", shell_line),
        ("../out.mjs", "/check/command", "1", json!("../out.mjs")),
        ("C:/out.mjs", "/check/command", "1", json!("C:/out.mjs")),
        ("scripts/run", "/check/command", "0", json!("scripts/run")),
        ("example.good", "/example", "good", json!("trial/no.json")),
        ("example.input", "/example", "input", json!("SKILL.md")),
        ("check.seconds", "/check", "seconds", json!(3600)),
        ("limits", "", "limits", json!([])),
    ];
    for (n, (named, within, key, value)) in cases.into_iter().enumerate() {
        let mut trial = good.clone();
        match trial.pointer_mut(within).unwrap() {
            serde_json::Value::Array(words) => words[key.parse::<usize>().unwrap()] = value,
            object => object[key] = value,
        }
        let path = order_total(&w, &format!("bad-{n}"));
        std::fs::write(path.join("trial.json"), trial.to_string()).unwrap();
        let refused = w.extensions.add_extension(format!("bad-{n}"), SKILL, &path);
        let message = refused.await.unwrap_err().to_string();
        assert!(message.contains(named), "{named}: {message}");
    }
    assert!(w.extensions.extensions().await.unwrap().skills.is_empty());
}

#[tokio::test]
async fn a_check_runs_in_a_throwaway_folder_and_is_given_no_secret() {
    let w = world().await;
    warm_node().await;
    let secret = "synthetic-saved-value-7731";
    let saved = w.secrets.set_env("s".into(), "aylul", "API_KEY", secret);
    saved.await.unwrap();
    // The daemon's own variables stand for a key it was started with.
    assert!(std::env::var("CARGO_PKG_NAME").is_ok());
    let script = format!(
        "import {{ writeFileSync }} from 'node:fs'\n\
         writeFileSync('made.txt', 'x')\n\
         console.log(process.cwd())\n\
         console.log(process.env.CARGO_PKG_NAME ?? 'absent')\n\
         console.log('found in a file: {secret}')\n"
    );
    let id = import(&w, "add", &with_check(&w, "probe", &script, 20)).await;
    let after = press(&w, "try", &id).await;
    let output = after.output.unwrap();
    let [folder, variable, printed] = output.lines().collect::<Vec<_>>()[..] else {
        panic!("{output}")
    };
    assert!(!Path::new(folder).exists(), "{folder} was left behind");
    assert_eq!(variable, "absent");
    assert_eq!(printed, "found in a file: [secret API_KEY]");
    let kept = w._tmp.path().join("home/library").join(&id);
    assert!(!kept.join("made.txt").exists());
}

#[tokio::test]
async fn a_check_that_gives_no_answer_could_not_run_and_says_why() {
    let w = world().await;
    warm_node().await;
    let endless = "console.log('started'); setInterval(() => {}, 1000)";
    let id = import(&w, "endless", &with_check(&w, "endless", endless, 1)).await;
    let tried = press(&w, "try", &id).await.tried.unwrap();
    assert_eq!(tried.state, TriedState::CouldNotRun);
    assert_eq!(tried.reason, Some(NotRun::TimedOut { seconds: 1 }));

    let path = with_check(&w, "lacking", "", 5);
    let trial = std::fs::read_to_string(path.join("trial.json")).unwrap();
    let absent = trial.replace("\"node\"", "\"no-such-program-here\"");
    std::fs::write(path.join("trial.json"), absent).unwrap();
    let id = import(&w, "lacking", &path).await;
    let tried = press(&w, "try-lacking", &id).await.tried.unwrap();
    let program = "no-such-program-here".into();
    assert_eq!(tried.reason, Some(NotRun::NoProgram { program }));
}

#[tokio::test]
async fn two_presses_run_one_check() {
    let w = Arc::new(world().await);
    warm_node().await;
    let runs = w._tmp.path().join("runs.txt");
    let script = format!(
        "import {{ appendFileSync }} from 'node:fs'\n\
         appendFileSync({}, 'ran\\n')\n\
         setTimeout(() => {{}}, 1500)\n",
        json!(runs)
    );
    let id = import(&w, "add", &with_check(&w, "slow", &script, 20)).await;
    let other = import(&w, "other", &order_total(&w, "other")).await;
    let count = || std::fs::read_to_string(&runs).map_or(0, |text| text.lines().count());

    let (first, item) = (w.clone(), id.clone());
    let first = tokio::spawn(async move { press(&first, "one", &item).await });
    while count() == 0 {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(view(&w, &id).await.running);
    let digest = view(&w, &other).await.digest;
    let busy = w.extensions.try_item("busy".into(), SKILL, &other, &digest);
    assert!(matches!(busy.await, Err(ExtensionsError::InvalidNative(_))));
    let second = press(&w, "two", &id).await;
    assert_eq!(state(&second), Some(TriedState::Passed));
    assert_eq!(state(&first.await.unwrap()), Some(TriedState::Passed));
    assert!(!view(&w, &id).await.running);
    // The same command again answers and runs nothing.
    press(&w, "one", &id).await;
    assert_eq!(count(), 1);
}

#[test]
fn an_agent_is_given_the_skill_without_its_trial() {
    let tmp = tempfile::tempdir().unwrap();
    let target = tmp.path().join("given");
    Extensions::copy_tree(&fixture(), &target).unwrap();
    assert!(target.join("scripts/total.mjs").is_file());
    assert!(!target.join("trial.json").exists());
    assert!(!target.join("trial").exists());

    // A folder of that name in a skill without a trial is the skill's own.
    let own = tmp.path().join("own");
    std::fs::create_dir_all(own.join("trial")).unwrap();
    std::fs::write(own.join("trial/notes.md"), "mine").unwrap();
    Extensions::copy_tree(&own, &tmp.path().join("whole")).unwrap();
    assert!(tmp.path().join("whole/trial/notes.md").is_file());
}
