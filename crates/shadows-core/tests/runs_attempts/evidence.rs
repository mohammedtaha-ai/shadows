//! What stands behind each acceptance item while the files change: real tests run by `node`, in a
//! real repository.
use super::checks::cmd;
use super::*;
use core_runs::{Aged, AgedKind, CheckResult, ProofRun, ProofState, TestWriter};
use serde_json::json;

const TEST: &str = "backend/app/orders.test.js";
const ONE: &str = "a retry makes one order";
/// Runs one test by the name the plan asks for.
pub(super) const REAL: &str = "require('node:test')('a retry makes one order', () => {\n  \
    require('node:assert').equal(require('./orders.js').retry(), 1);\n});\n";
/// Says that all is well, and looks at nothing.
const WEAK: &str = "require('./orders.js');\nconsole.log('orders work');\n";

/// T3 with two acceptance items, the first proved by a check that names its test, built in the
/// project's folder with `test` as that test's file, reported and checked.
pub(super) async fn built(test: &str) -> (Fixture, AttemptId, String) {
    let f = fixture_with(false, None).await;
    f.put("package.json", "{}\n");
    f.commit(&["package.json"], "the project");
    let PlanOp::TaskAdd { task: mut content } = task(3, "backend/app/**") else {
        unreachable!()
    };
    content.acceptance.push(AcceptanceItem {
        number: 2,
        text: "It is quick".into(),
    });
    let contract = json!({
        "files": [{ "path": "backend/app/orders.js", "action": "create", "purpose": "Orders" }],
        "checks": [{
            "id": "c1", "run": cmd(&["node", "--test", TEST]), "timeout_secs": 60,
            "proves": [1], "tests": [TEST], "shows": [ONE],
        }],
    });
    content.contract = Some(serde_json::from_value(contract).unwrap());
    let plans = f.core.plans();
    let update = [PlanOp::TaskUpdate { task: content }];
    let edit = command("checks");
    let edited = plans.edit_plan_for_test(&edit, &Writer::Person, None, &f.workflow, 1, &update);
    edited.await.unwrap();
    let approve = command("approve-checks");
    let approved = plans.approve_plan_for_test(&approve, &f.workflow, 2);
    approved.await.unwrap();

    let (id, grant) = f.begin(3).await;
    let context = plans.task_context(&grant, Some(&f.workflow), 3, None);
    let context = serde_json::to_string(&context.await.unwrap()).unwrap();
    let keep = sqlx::query(
        "INSERT INTO run_attempt_context (attempt_id,context_json,captured_at)
         VALUES (?,?,'2026-11-15T00:00:00Z')",
    );
    let keep = keep.bind(id.as_str()).bind(context);
    keep.execute(f.storage.reader()).await.unwrap();
    f.put("backend/app/orders.js", "exports.retry = () => 1;\n");
    f.put(TEST, test);
    let sha = f.commit(&["backend/app/orders.js", TEST], "build");
    // The person's own note, in no commit.
    f.put("notes.txt", "a private thought\n");
    let said = serde_json::from_value(json!([{ "id": "c1", "outcome": "passed" }])).unwrap();
    let runs = f.core.runs();
    let report = runs.report(&grant, &sha, "Built.".into(), said, Some(vec![]));
    report.await.unwrap();
    // Telling a Planner is not what these tests read; there is none to tell.
    let _ = runs.confirm_for_test(&id).await;
    (f, id, sha)
}

async fn row(f: &Fixture, id: &AttemptId) -> CheckResult {
    let rows = f.core.runs().check_results(id).await.unwrap();
    rows.into_iter().next().unwrap()
}

/// The state of the first item, and what its check stood on that changed.
async fn first(f: &Fixture) -> (ProofState, Vec<Aged>, u32) {
    let proof = f.core.runs().proof(&f.workflow, 1, 3).await.unwrap();
    assert_eq!(proof.items[0].checks, ["c1"]);
    assert_eq!(proof.items[1].state, ProofState::NotChecked, "{proof:?}");
    assert!(proof.items[1].checks.is_empty());
    let check = &proof.checks[0];
    assert_eq!(check.ran, Some(ProofRun::Attempt));
    assert_eq!(check.state, proof.items[0].state);
    (check.state, check.why.clone(), check.others_changed)
}

#[tokio::test]
async fn a_result_ages_by_what_it_stands_on_and_by_nothing_else() {
    let (f, id, sha) = built(REAL).await;
    let checked = row(&f, &id).await;
    assert_eq!(checked.proved_nothing, Some(false), "{checked:?}");
    let basis = checked.basis.unwrap();
    assert_eq!(basis.commit, sha);
    assert_eq!(basis.tests[0].by, TestWriter::Work);
    assert_eq!(basis.tests[0].commit.as_ref(), Some(&sha));
    assert_eq!(basis.beside[0].path, "notes.txt");
    assert!(basis.program.is_some() && basis.not_shown.is_empty());
    let kept = "SELECT basis_json FROM run_checks WHERE check_id='c1'";
    let kept: String = sqlx::query_scalar(kept)
        .fetch_one(f.storage.reader())
        .await
        .unwrap();
    assert!(!kept.contains("private thought"), "{kept}");
    assert_eq!(first(&f).await, (ProofState::Proven, vec![], 0));

    // Neither the person's note nor another part of the project says anything of this check.
    f.put("notes.txt", "another private thought\n");
    f.put("web/page.html", "<p>new</p>\n");
    f.commit(&["web/page.html"], "elsewhere");
    assert_eq!(first(&f).await, (ProofState::ProvenEarlier, vec![], 2));

    let aged = |kind, path: &str| Aged {
        kind,
        path: Some(path.into()),
    };
    f.put("package.json", "{ \"type\": \"commonjs\" }\n");
    f.put(TEST, WEAK);
    let why = vec![
        aged(AgedKind::Test, TEST),
        aged(AgedKind::Dependency, "package.json"),
    ];
    assert_eq!(first(&f).await, (ProofState::NeedsRecheck, why, 2));

    f.put("package.json", "{}\n");
    f.put(TEST, REAL);
    f.put("backend/app/orders.js", "exports.retry = () => 2;\n");
    let why = vec![aged(AgedKind::Written, "backend/app/orders.js")];
    assert_eq!(first(&f).await, (ProofState::NeedsRecheck, why, 2));

    // The same files again are the same proof, and another saved value is another setting.
    f.put("backend/app/orders.js", "exports.retry = () => 1;\n");
    assert_eq!(first(&f).await.0, ProofState::ProvenEarlier);
    let content = json!({ "variables": [{ "name": "ORDERS", "value": "two" }] });
    let content = serde_json::from_value(content).unwrap();
    let saved = f.core.environment();
    let saved = saved.save("set".into(), &f.project, &Writer::Person, 0, content);
    saved.await.unwrap();
    let values = Aged {
        kind: AgedKind::Values,
        path: None,
    };
    assert_eq!(first(&f).await.1, [values]);
    f.finish().await;
}

#[tokio::test]
async fn a_pass_that_did_not_run_the_named_test_proves_nothing_and_goes_back() {
    let (f, id, _) = built(WEAK).await;
    let checked = row(&f, &id).await;
    assert_eq!(checked.outcome, Some(core_runs::CheckOutcome::Passed));
    assert_eq!(checked.proved_nothing, Some(true), "{checked:?}");
    assert_eq!(checked.basis.unwrap().not_shown, [ONE]);
    assert_eq!(first(&f).await.0, ProofState::ProvedNothing);
    for _ in 0..300 {
        let attempts = f.core.runs().attempts(&f.workflow, 1, 3).await.unwrap();
        if attempts.len() > 1 {
            let told = attempts[0].addition.as_deref().unwrap();
            let line = format!("c1 ended well and did not show that these tests ran: {ONE}");
            assert!(told.contains(&line), "{told}");
            assert!(told.contains("orders work"), "{told}");
            f.finish().await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("its executor never heard of it");
}
