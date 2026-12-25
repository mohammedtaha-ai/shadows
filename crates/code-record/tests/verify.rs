//! The comparison on temporary projects: against a real `pyright-langserver` and
//! `rust-analyzer`, and through the symbol index where no server can be asked.

use std::path::Path;
use std::sync::Arc;

use code_record::{CodeRecord, SymbolState, Unpromised, VerdictOutcome};
use codebase::{Codebase, CodebaseConfig};
use core_db::Storage;
use core_plans::{ContractValue, FileAction, FileWork, SymbolKind, SymbolWork, TaskContract};
use core_projects::{ProjectId, Projects};

struct Fixture {
    _db: tempfile::TempDir,
    dir: tempfile::TempDir,
    storage: Arc<Storage>,
    code: Codebase,
    record: CodeRecord,
    project: ProjectId,
}

impl Fixture {
    async fn new(files: &[(&str, &str)]) -> Fixture {
        let db = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let full = dir.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        let storage = Arc::new(
            Storage::open(&db.path().join("record.sqlite3"))
                .await
                .unwrap(),
        );
        let projects = Projects::new(storage.clone());
        let project = projects
            .create("p".into(), "p", "P", dir.path().to_str().unwrap())
            .await
            .unwrap();
        let code = Codebase::new(storage.clone(), projects);
        code.start(CodebaseConfig::default()).await.unwrap();
        let record = CodeRecord::new(
            storage.clone(),
            code.clone(),
            core_design::Design::new(
                storage.clone(),
                core_operations::Operations::new(storage.clone()),
                db.path().into(),
            ),
        );
        Fixture {
            _db: db,
            dir,
            storage,
            code,
            record,
            project: project.id,
        }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    async fn close(self) {
        self.code.shut_down_for_test().await;
        self.storage.close().await.unwrap();
    }
}

fn contract(files: &[(&str, FileAction)], symbols: &[(&str, &str, &str)]) -> TaskContract {
    TaskContract {
        files: files
            .iter()
            .map(|(path, action)| FileWork {
                path: path.to_string(),
                action: *action,
                purpose: "p".into(),
            })
            .collect(),
        symbols: symbols
            .iter()
            .map(|(id, path, name)| SymbolWork {
                id: id.to_string(),
                path: path.to_string(),
                kind: SymbolKind::Function,
                name: name.to_string(),
                inputs: Vec::new(),
                returns: Some(ContractValue {
                    name: String::new(),
                    type_name: "None".into(),
                    meaning: "m".into(),
                }),
                behavior: vec!["b".into()],
                errors: Vec::new(),
            })
            .collect(),
        produces: Vec::new(),
        uses: Vec::new(),
        steps: Vec::new(),
        invariants: Vec::new(),
        forbidden: Vec::new(),
        checks: Vec::new(),
        decisions: Vec::new(),
        elements: Vec::new(),
        mockups: Vec::new(),
    }
}

const SERVICE: &str = concat!(
    "class Auth:\n    def refresh(self) -> None:\n        pass\n\n\n",
    "def login() -> None:\n    pass\n"
);

#[tokio::test]
#[ignore = "needs pyright-langserver on PATH"]
async fn live_a_promised_function_is_found_and_a_forgotten_one_missing() {
    let f = Fixture::new(&[("auth/service.py", SERVICE)]).await;
    let c = contract(
        &[("auth/service.py", FileAction::Modify)],
        &[
            ("s1", "auth/service.py", "login"),
            ("s2", "auth/service.py", "Auth.refresh"),
            ("s3", "auth/service.py", "refresh_token"),
        ],
    );
    let verdict = f.record.verify("a1", &f.project, 3, &c).await.unwrap();
    let states: Vec<SymbolState> = verdict.symbols.iter().map(|s| s.state).collect();
    assert_eq!(
        states,
        vec![SymbolState::Found, SymbolState::Found, SymbolState::Missing],
        "{verdict:?}"
    );
    assert_eq!(verdict.outcome(), VerdictOutcome::Failed);
    assert_eq!(
        verdict.lines(),
        "T3 promises refresh_token in auth/service.py; the code does not have it."
    );
    assert_eq!(f.record.verdict("a1").await.unwrap(), Some(verdict));
    f.close().await;
}

#[tokio::test]
#[ignore = "needs pyright-langserver on PATH"]
async fn live_an_absent_promised_file_makes_its_symbols_missing() {
    let f = Fixture::new(&[("auth/service.py", SERVICE)]).await;
    let c = contract(
        &[
            ("auth/service.py", FileAction::Modify),
            ("auth/tokens.py", FileAction::Create),
        ],
        &[
            ("s1", "auth/service.py", "login"),
            ("s2", "auth/tokens.py", "issue"),
            ("s3", "auth/tokens.py", "revoke"),
        ],
    );
    let verdict = f.record.verify("a2", &f.project, 2, &c).await.unwrap();
    let states: Vec<SymbolState> = verdict.symbols.iter().map(|s| s.state).collect();
    assert_eq!(
        states,
        vec![
            SymbolState::Found,
            SymbolState::Missing,
            SymbolState::Missing
        ],
        "{verdict:?}"
    );
    assert_eq!(
        verdict.lines(),
        "auth/tokens.py is promised and does not exist."
    );
    assert!(f.root().join("auth/service.py").exists());
    f.close().await;
}

#[tokio::test]
#[ignore = "needs pyright-langserver on PATH"]
async fn live_an_unpromised_function_in_a_created_file_is_listed() {
    let f = Fixture::new(&[(
        "auth/tokens.py",
        "def issue() -> None:\n    pass\n\n\ndef helper() -> None:\n    pass\n",
    )])
    .await;
    let c = contract(
        &[("auth/tokens.py", FileAction::Create)],
        &[("s1", "auth/tokens.py", "issue")],
    );
    let verdict = f.record.verify("a3", &f.project, 1, &c).await.unwrap();
    assert_eq!(verdict.outcome(), VerdictOutcome::Passed, "{verdict:?}");
    assert_eq!(
        verdict.unpromised,
        vec![Unpromised {
            path: "auth/tokens.py".into(),
            name: "helper".into()
        }]
    );
    assert_eq!(verdict.lines(), "unpromised: helper in auth/tokens.py.");
    f.close().await;
}

const CARGO_TOML: &str = "[package]\nname = \"notes\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";

const STORE: &str = r#"pub struct Store {
    notes: Vec<(u32, String)>,
    next_id: u32,
}

impl Store {
    pub fn new() -> Store {
        Store { notes: Vec::new(), next_id: 1 }
    }

    pub fn add(&mut self, text: &str) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.notes.push((id, text.to_string()));
        id
    }

    pub fn delete(&mut self, id: u32) -> bool {
        let before = self.notes.len();
        self.notes.retain(|(n, _)| *n != id);
        self.notes.len() != before
    }

    pub fn list_all(&self) -> Vec<(u32, String)> {
        self.notes.clone()
    }
}

impl Default for Store {
    fn default() -> Store {
        Store::new()
    }
}

#[cfg(test)]
mod tests {
    use super::Store;

    #[test]
    fn add_gives_the_next_id() {
        assert_eq!(Store::new().add("a"), 1);
    }
}
"#;

#[tokio::test]
#[ignore = "needs rust-analyzer on PATH"]
async fn live_a_rust_struct_and_its_impl_methods_are_found() {
    let f = Fixture::new(&[
        ("Cargo.toml", CARGO_TOML),
        ("src/lib.rs", "pub mod store;\n"),
        ("src/store.rs", STORE),
    ])
    .await;
    let c = contract(
        &[("src/store.rs", FileAction::Create)],
        &[
            ("s1", "src/store.rs", "Store"),
            ("s2", "src/store.rs", "Store.new"),
            ("s3", "src/store.rs", "Store.add"),
            ("s4", "src/store.rs", "Store.delete"),
            ("s5", "src/store.rs", "Store.list_all"),
        ],
    );
    let verdict = f.record.verify("a5", &f.project, 5, &c).await.unwrap();
    let states: Vec<SymbolState> = verdict.symbols.iter().map(|s| s.state).collect();
    assert_eq!(states, vec![SymbolState::Found; 5], "{verdict:?}");
    assert_eq!(verdict.outcome(), VerdictOutcome::Passed);
    assert!(verdict.unpromised.is_empty(), "{verdict:?}");
    f.close().await;
}

#[tokio::test]
async fn a_file_nothing_reads_is_unchecked() {
    let f = Fixture::new(&[("auth/token.rules", "token: 1\n")]).await;
    let c = contract(
        &[("auth/token.rules", FileAction::Create)],
        &[("s1", "auth/token.rules", "token")],
    );
    let verdict = f.record.verify("a4", &f.project, 4, &c).await.unwrap();
    assert_eq!(verdict.symbols[0].state, SymbolState::Unchecked);
    assert_eq!(verdict.outcome(), VerdictOutcome::NotRun);
    assert_eq!(
        verdict.lines(),
        "unchecked: auth/token.rules (no language server reads it)."
    );
    f.close().await;
}

/// Files whose language server is still starting share one start wait per verification:
/// three such files take one wait, not one each.
#[tokio::test]
async fn files_of_a_starting_server_share_one_start_wait() {
    use std::time::Duration;
    let names = ["a.py", "b.py", "c.py"];
    let f = Fixture::new(&names.map(|name| (name, "x = 1\n"))).await;
    f.record
        .shorten_start_wait_for_tests(Duration::from_millis(100), Duration::from_secs(1));
    for path in names {
        f.record
            .record_answer_for_tests(path, code_record::RecordedAnswer::Starting);
    }
    let files = names.map(|name| (name, FileAction::Create));
    let symbols = [
        ("s1", "a.py", "a"),
        ("s2", "b.py", "b"),
        ("s3", "c.py", "c"),
    ];
    let promised = contract(&files, &symbols);
    let began = std::time::Instant::now();
    let verdict = f
        .record
        .verify("k", &f.project, 1, &promised)
        .await
        .unwrap();
    let waited = began.elapsed();
    assert!(waited >= Duration::from_secs(1), "{waited:?}");
    assert!(
        waited < Duration::from_secs(2),
        "one shared wait, not one per file: {waited:?}"
    );
    // The index read each in the server's place, and none promised is there.
    for (path, symbol) in names.iter().zip(&verdict.symbols) {
        let read = verdict.indexed_files.iter().find(|u| u.path == *path);
        let why = read.map(|u| u.why.as_str()).unwrap_or_default();
        assert!(why.contains("did not start"), "{path}: {verdict:?}");
        assert_eq!(symbol.state, SymbolState::Unchecked, "{path}");
    }
    f.close().await;
}

const ORDERS: &str = "\
import { save } from './save.js'
const LIMIT = 5
export const add = (order) => save(order)
export const list = memo(() => [])
export class Cart {
  total() { return 0 }
}
";

/// Without its language server, a project's JavaScript was never checked at all.
#[tokio::test]
async fn a_file_no_server_can_be_asked_about_is_read_by_the_index() {
    let f = Fixture::new(&[("src/orders.js", ORDERS)]).await;
    // Whatever this machine has installed.
    f.code
        .set_server_off("off".into(), "typescript", true)
        .await
        .unwrap();
    let promised = [
        ("s1", "src/orders.js", "add"),
        ("s2", "src/orders.js", "Cart.total"),
        ("s3", "src/orders.js", "list"),
        // A constant that holds no function is not the function promised.
        ("s4", "src/orders.js", "LIMIT"),
        ("s5", "src/orders.js", "Other.total"),
        ("s6", "src/refunds.js", "refund"),
    ];
    let files = [
        ("src/orders.js", FileAction::Create),
        ("src/refunds.js", FileAction::Create),
    ];
    let began = std::time::Instant::now();
    let c = contract(&files, &promised);
    let verdict = f.record.verify("a", &f.project, 2, &c).await.unwrap();
    assert!(began.elapsed().as_secs() < 10, "{:?}", began.elapsed());
    let states: Vec<SymbolState> = verdict.symbols.iter().map(|s| s.state).collect();
    use SymbolState::{Found, Missing, Unchecked};
    let want = [Found, Found, Found, Unchecked, Unchecked, Missing];
    assert_eq!(states, want, "{verdict:?}");
    assert_eq!(
        verdict.lines(),
        "src/refunds.js is promised and does not exist.\n\
         unchecked: LIMIT, Other.total in src/orders.js (the symbol index does not find it, \
         and no language server could be asked).\n\
         read by the symbol index: src/orders.js (the language server typescript is switched off)."
    );
    assert_eq!(f.record.verdict("a").await.unwrap(), Some(verdict));
    f.close().await;
}

/// The person's folder holds an older file under the same name, and no new one yet.
#[tokio::test]
async fn a_work_with_a_folder_of_its_own_is_compared_there() {
    let f = Fixture::new(&[("src/orders.js", "export const old = () => 1\n")]).await;
    let work = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(work.path().join("src")).unwrap();
    std::fs::write(work.path().join("src/orders.js"), ORDERS).unwrap();
    let c = contract(
        &[
            ("src/orders.js", FileAction::Modify),
            ("src/refunds.js", FileAction::Create),
        ],
        &[
            ("s1", "src/orders.js", "add"),
            ("s2", "src/orders.js", "old"),
            ("s3", "src/refunds.js", "refund"),
        ],
    );
    let verdict = f.record.verify_in("a", &f.project, work.path(), 2, &c);
    let verdict = verdict.await.unwrap();
    let states: Vec<SymbolState> = verdict.symbols.iter().map(|s| s.state).collect();
    use SymbolState::{Found, Missing, Unchecked};
    assert_eq!(states, [Found, Unchecked, Missing], "{verdict:?}");
    assert!(verdict.lines().contains("not this work's own"), "{verdict:?}");
    f.close().await;
}

#[tokio::test]
async fn the_index_gives_a_rust_method_its_type_and_lists_what_is_not_promised() {
    let f = Fixture::new(&[("src/store.rs", STORE)]).await;
    f.record
        .record_answer_for_tests("src/store.rs", code_record::RecordedAnswer::NoServer);
    let c = contract(
        &[("src/store.rs", FileAction::Create)],
        &[
            ("s1", "src/store.rs", "Store.new"),
            ("s2", "src/store.rs", "Store.add"),
        ],
    );
    let verdict = f.record.verify("a", &f.project, 5, &c).await.unwrap();
    assert_eq!(verdict.outcome(), VerdictOutcome::Passed, "{verdict:?}");
    // Neither the methods nor the test module's functions.
    assert!(verdict.unpromised.is_empty(), "{verdict:?}");
    let c = contract(&[("src/store.rs", FileAction::Create)], &[]);
    let verdict = f.record.verify("b", &f.project, 5, &c).await.unwrap();
    let names: Vec<&str> = verdict.unpromised.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["Store"]);
    f.close().await;
}
