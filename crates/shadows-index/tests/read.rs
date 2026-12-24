//! What each language's file gives, as a person would list it.

use shadows_index::{Language, Symbol, Words};

fn read(path: &str, text: &str) -> Vec<Symbol> {
    Language::of(path).expect(path).read(path, text).symbols
}

/// `kind parent.name | signature`, one per symbol.
fn listed(path: &str, text: &str) -> Vec<String> {
    read(path, text)
        .iter()
        .map(|s| {
            let parent = s
                .parent
                .as_ref()
                .map(|p| format!("{p}."))
                .unwrap_or_default();
            format!("{} {parent}{} | {}", s.kind, s.name, s.signature)
        })
        .collect()
}

#[test]
fn identifiers_split_into_the_words_a_person_says() {
    assert_eq!(Words::of("sendReport"), ["send", "report"]);
    assert_eq!(Words::of("send_report"), ["send", "report"]);
    assert_eq!(
        Words::of("HTTPServer.SendReport2"),
        ["http", "server", "send", "report2"]
    );
    assert_eq!(Words::searchable("logIn"), "log in login");
    assert_eq!(
        Words::asked("where is the report sending"),
        ["report", "sending"]
    );
}

#[test]
fn rust_gives_methods_under_their_type_and_marks_tests() {
    let text = r#"//! Sending.
/// A mailer.
#[derive(Clone)]
pub struct Mailer { x: u32 }
impl Mailer {
    /// Sends one report.
    ///
    /// More.
    pub async fn send_report(&self, id: &str) -> Result<(), Error> { let x = 1; }
}
fn routes() { Router::new().route("/reports", post(send)).route("/x", get(y)) }
#[cfg(test)]
mod tests { fn helper() {} }
"#;
    assert_eq!(
        listed("a.rs", text),
        [
            "struct Mailer | pub struct Mailer",
            "method Mailer.send_report | pub async fn send_report(&self, id: &str) -> Result<(), Error>",
            "function routes | fn routes()",
            "route routes./reports | \"/reports\", post(send",
            "route routes./x | \"/x\", get(y",
            "module tests | mod tests",
            "function tests.helper | fn helper()",
        ]
    );
    let symbols = read("a.rs", text);
    assert_eq!(symbols[0].doc.as_deref(), Some("A mailer."));
    assert_eq!(symbols[1].doc.as_deref(), Some("Sends one report."));
    assert_eq!((symbols[1].line, symbols[1].public), (9, true));
    assert!(symbols[6].test && !symbols[2].test);
}

#[test]
fn a_rust_handler_is_found_by_the_path_its_attribute_names() {
    let text = "#[utoipa::path(\n    post,\n    path = \"/api/reports\",\n    tag = \"x\",\n)]\nasync fn create() {}\n#[serde(rename = \"/get\")]\nstruct A;\n";
    let names: Vec<_> = read("a.rs", text)
        .into_iter()
        .map(|s| (s.name, s.line))
        .collect();
    let want = [("POST /api/reports", 3), ("create", 6), ("A", 8)];
    assert_eq!(names, want.map(|(n, l)| (n.to_string(), l)));
}

#[test]
fn typescript_gives_components_handlers_stores_and_routes() {
    let text = r#"import x from 'y'
/** The report page. */
export function ReportPage({ id }: Props) {
  const onSend = useCallback(async () => {}, [])
  const rows = useMemo(() => 1, [])
  const local = 3
  return <a/>
}
export const sendReport = async (id: string): Promise<void> => { fetch(id) }
export const useStore = create<State>((set) => ({ load: async () => {} }))
const LIMIT = 5
export interface Props { id: string }
class Api { private get(x: number) {} }
router.post('/reports/:id/send', auth, async (req, res) => { res.json() })
axios.get('/reports', { a: 1 })
"#;
    assert_eq!(
        listed("web/page.tsx", text),
        [
            "function ReportPage | export function ReportPage({ id }: Props)",
            "function ReportPage.onSend | const onSend = useCallback(async ()",
            "function sendReport | export const sendReport = async (id: string): Promise<void>",
            "function useStore | export const useStore = create<State>((set)",
            "method useStore.load | load: async ()",
            "constant LIMIT | const LIMIT = 5",
            "interface Props | export interface Props",
            "class Api | class Api",
            "method Api.get | private get(x: number)",
            "route POST /reports/:id/send | '/reports/:id/send', auth, async (req, res) =>",
        ]
    );
    assert_eq!(
        read("web/page.tsx", text)[0].doc.as_deref(),
        Some("The report page.")
    );
}

#[test]
fn other_languages_give_their_definitions() {
    let cases: [(&str, &str, &[&str]); 12] = [
        (
            "a.py",
            "@app.post(\"/send\")\nasync def send_report(id: int) -> None:\n    \"\"\"Sends it.\"\"\"\n\nclass Mailer(Base):\n    def go(self):\n        pass\n\nurlpatterns = [path(\"login/\", views.login)]\n",
            &[
                "function send_report | @app.post(\"/send\") async def send_report(id: int) -> None",
                "class Mailer | class Mailer(Base)",
                "method Mailer.go | def go(self)",
                "constant urlpatterns | urlpatterns = [path(\"login/\", views.login)]",
                "route urlpatterns./login/ | \"login/\", views.login",
            ],
        ),
        (
            "a.go",
            "package a\n// Mailer sends.\ntype Mailer struct { x int }\nfunc (m *Mailer) Send(id string) error { return nil }\nfunc main() { r.POST(\"/send\", send) }\n",
            &[
                "struct Mailer | type Mailer struct",
                "method Mailer.Send | func (m *Mailer) Send(id string) error",
                "function main | func main()",
                "route main.POST /send | \"/send\", send",
            ],
        ),
        (
            "a.php",
            "<?php\nclass ReportController extends Controller {\n  public function send(Request $r): Response { return 1; }\n}\nRoute::post('/send', [ReportController::class, 'send']);\n",
            &[
                "class ReportController | class ReportController extends Controller",
                "method ReportController.send | public function send(Request $r): Response",
                "route POST /send | '/send', [ReportController::class, 'send']",
            ],
        ),
        (
            "A.java",
            "class A {\n  @PostMapping(\"/send\")\n  public void send(String id) {}\n}\n",
            &[
                "class A | class A",
                "method A.send | @PostMapping(\"/send\") public void send(String id)",
            ],
        ),
        (
            "A.cs",
            "namespace X;\npublic class A {\n  public string Name { get; set; }\n  public async Task Send(string id) { }\n}\n",
            &[
                "class A | public class A",
                "property A.Name | public string Name",
                "method A.Send | public async Task Send(string id)",
            ],
        ),
        (
            "a.rb",
            "module Mail\n  class Sender\n    def send_report(id)\n      1\n    end\n  end\nend\n",
            &[
                "module Mail | module Mail",
                "class Mail.Sender | class Sender",
                "method Mail.Sender.send_report | def send_report(id)",
            ],
        ),
        (
            "a.kt",
            "class A(val x: Int) {\n  suspend fun send(id: String): Unit { }\n}\nfun top() = 1\n",
            &[
                "class A | class A(val x: Int)",
                "method A.send | suspend fun send(id: String): Unit",
                "function top | fun top()",
            ],
        ),
        (
            "a.cpp",
            "class A { public: void go(int x); };\nvoid A::go(int x) { }\nstatic int *make(void) { return 0; }\n",
            &[
                "class A | class A",
                "method A.go | void go(int x);",
                "method A.go | void A::go(int x)",
                "function make | static int *make(void)",
            ],
        ),
        (
            "a.swift",
            "struct ReportView: View {\n  var body: some View { Text(\"x\") }\n  func send(id: String) async { }\n}\n",
            &[
                "struct ReportView | struct ReportView: View",
                "property ReportView.body | var body: some View",
                "method ReportView.send | func send(id: String) async",
            ],
        ),
        (
            "a.dart",
            "class ReportPage extends StatelessWidget {\n  Future<void> send(String id) async { }\n}\nvoid main() { }\n",
            &[
                "class ReportPage | class ReportPage extends StatelessWidget",
                "method ReportPage.send | Future<void> send(String id)",
                "function main | void main()",
            ],
        ),
        (
            "a.css",
            ":root { --brand: #fff; }\n.button { color: red; }\n.button { x: y }\n",
            &[
                "variable --brand | --brand: #fff;",
                "class button | .button",
            ],
        ),
        (
            "a.vue",
            "<template><a/></template>\n<script setup lang=\"ts\">\nfunction send(id: string) { }\n</script>\n",
            &["function send | function send(id: string)"],
        ),
    ];
    for (path, text, want) in cases {
        assert_eq!(listed(path, text), want, "{path}");
    }
    assert_eq!(
        read("a.vue", "<template/>\n<script>\nfunction a() {}\n</script>")[0].line,
        3
    );
}

#[test]
fn a_table_is_its_name_and_columns() {
    let text = "-- Reports sent.\nCREATE TABLE IF NOT EXISTS report (\n  id INTEGER PRIMARY KEY, -- a, b\n  user_id TEXT NOT NULL CHECK (user_id IN ('a','b')),\n  sent_at TEXT,\n  PRIMARY KEY (id)\n);\nALTER TABLE report ADD COLUMN state TEXT;\nCREATE VIRTUAL TABLE x USING fts5(a);\n";
    assert_eq!(
        listed("a.sql", text),
        [
            "table report | CREATE TABLE IF NOT EXISTS report (id, user_id, sent_at)",
            "column report.state | ALTER TABLE report ADD COLUMN state TEXT;",
            "table x | CREATE VIRTUAL TABLE x USING fts5 (a)",
        ]
    );
    let report = &read("a.sql", text)[0];
    assert_eq!((report.line, report.end_line), (2, 7));
    assert_eq!(report.doc.as_deref(), Some("Reports sent."));
    assert_eq!(
        listed(
            "s.prisma",
            "model Report {\n  id Int @id\n  sentAt DateTime?\n}\n"
        ),
        ["table Report | model Report (id, sentAt)"]
    );
}

#[test]
fn a_packed_or_broken_file_never_breaks_the_index() {
    let packed = format!("function a(){{}}{}", "x".repeat(6_000));
    assert!(read("a.js", &packed).is_empty());
    let broken = "function ok() { return 1 }\nfunction ( {{{{ \nclass Still { go() {} }\n";
    assert!(
        listed("b.js", broken)
            .iter()
            .any(|s| s.starts_with("function ok"))
    );
    assert!(read("empty.rs", "").is_empty());
}
