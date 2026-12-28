//! Whether what a task's contract uses stands in a layer the task may use: said
//! while a plan is written, long before an executor writes the import.

use codebase::Codebase;
use core_db::StorageError;
use core_design::{Design, DesignError, LayerName, ProjectLayout};
use core_projects::ProjectId;
use core_standards::{Enforce, ExceptionState, Standards, StructureException};
use sqlx::SqliteConnection;

use crate::TaskContent;
use crate::model::PlanContent;
use crate::rules::Problem;
use crate::task_contract::{ContractSource, ContractTarget, FileAction, TaskContract};

/// The project's structure as a plan is judged by it.
pub(crate) struct Layers {
    layout: ProjectLayout,
    exceptions: Vec<StructureException>,
    enforce: Enforce,
}

impl Layers {
    /// `None` when no contract of `content` uses anything, or the map does not fit
    /// its structure: the map says that itself.
    pub(crate) async fn read(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        content: &PlanContent,
    ) -> Result<Option<Layers>, StorageError> {
        let uses = |task: &TaskContent| task.contract.as_ref().is_some_and(|c| !c.uses.is_empty());
        if !content.tasks.values().any(uses) {
            return Ok(None);
        }
        let layout = match Design::layout_in(conn, project).await {
            Ok(layout) => layout,
            Err(DesignError::Storage(error)) if !matches!(error, StorageError::NotFound(_)) => {
                return Err(error);
            }
            Err(_) => return Ok(None),
        };
        let mut exceptions = Standards::exceptions_in(conn, project).await?;
        exceptions.retain(|e| e.state == ExceptionState::Granted);
        Ok(Some(Layers {
            layout,
            exceptions,
            enforce: Standards::enforce_in(conn, project).await?,
        }))
    }

    /// What blocks approval: nothing where the project only warns.
    pub(crate) fn blockers(&self, content: &PlanContent) -> Vec<Problem> {
        match self.enforce {
            Enforce::Refuse => self.findings(content, |_| true),
            Enforce::Warn => Vec::new(),
        }
    }

    /// One sentence for each use, by a task `asked` names or of its output, that no
    /// layer the task writes in may make. A task that writes code no layer holds is
    /// not judged: that code may be what joins the layers.
    pub(crate) fn findings(
        &self,
        content: &PlanContent,
        asked: impl Fn(u32) -> bool,
    ) -> Vec<Problem> {
        let mut out = Vec::new();
        for (&n, task) in &content.tasks {
            let Some(contract) = &task.contract else {
                continue;
            };
            let Some(writes) = self.writes(task, contract) else {
                continue;
            };
            for used in &contract.uses {
                let (path, what, producer) = match &used.source {
                    ContractSource::Existing { path, symbol } => {
                        let what = match symbol.as_str() {
                            "" => format!("`{path}`"),
                            symbol => format!("`{symbol}` of `{path}`"),
                        };
                        (Some(path.as_str()), what, n)
                    }
                    ContractSource::Task {
                        target: ContractTarget::Local { task: p },
                        output,
                    } => {
                        let path = content.tasks.get(p).and_then(|t| made(t, output));
                        let what = match path {
                            Some(path) => format!("T{p}'s output `{output}` in `{path}`"),
                            None => String::new(),
                        };
                        (path, what, *p)
                    }
                };
                if !asked(n) && !asked(producer) {
                    continue;
                }
                let Some((path, to)) = path.and_then(|p| Some((p, self.layout.layer_of(p)?)))
                else {
                    continue;
                };
                let named = to.to_string();
                let may = writes.iter().any(|(file, from)| {
                    *file == path
                        || self.layout.may_use(from, &to)
                        || self.exceptions.iter().any(|e| e.covers(file, &named))
                });
                if may || writes.is_empty() {
                    continue;
                }
                out.push(Problem::new(self.sentence(n, &what, &to, &writes)));
            }
        }
        out
    }

    fn sentence(&self, n: u32, what: &str, to: &LayerName, writes: &[(&str, LayerName)]) -> String {
        let mut froms: Vec<&LayerName> = Vec::new();
        for (_, from) in writes {
            if !froms.contains(&from) {
                froms.push(from);
            }
        }
        let told: Vec<String> = (froms.iter())
            .map(|from| {
                let allowed = self.layout.allowed(from);
                let allowed: Vec<_> = allowed.iter().map(LayerName::to_string).collect();
                match allowed.as_slice() {
                    [] => format!("{from}, which may use no other layer"),
                    all => format!("{from}, which may use only {}", all.join(", ")),
                }
            })
            .collect();
        format!(
            "T{n} uses {what}, which is in {to}, but T{n} writes only in {}: reach it through a \
             layer that may, or write there too",
            told.join("; and in ")
        )
    }

    /// The files and patterns a task writes, each with its layer; `None` when it may
    /// write code that no layer holds. Its tests and its settings files say nothing.
    fn writes<'t>(
        &self,
        task: &'t TaskContent,
        contract: &'t TaskContract,
    ) -> Option<Vec<(&'t str, LayerName)>> {
        let files = (contract.files.iter())
            .filter(|f| matches!(f.action, FileAction::Create | FileAction::Modify))
            .map(|f| f.path.as_str());
        let mut out: Vec<(&str, LayerName)> = Vec::new();
        for path in files.chain(task.writes.iter().map(String::as_str)) {
            if out.iter().any(|(held, _)| *held == path) || Codebase::is_test(path) {
                continue;
            }
            match self.layout.layer_of(path) {
                Some(layer) => out.push((path, layer)),
                None => {
                    let one_file = !path.contains(['*', '?', '[', '{'])
                        && path
                            .rsplit('/')
                            .next()
                            .is_some_and(|name| name.contains('.'));
                    if !one_file || Codebase::reads_symbols(path) {
                        return None;
                    }
                }
            }
        }
        Some(out)
    }
}

/// The file a task's output is in.
fn made<'t>(task: &'t TaskContent, output: &str) -> Option<&'t str> {
    let contract = task.contract.as_ref()?;
    let made = contract.produces.iter().find(|p| p.id == output)?;
    let symbol = made.symbol_id.as_ref().and_then(|id| {
        let symbol = contract.symbols.iter().find(|s| &s.id == id)?;
        Some(symbol.path.as_str())
    });
    symbol.or(made.artifact.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_design::{LayoutLayer, LayoutPart, PartId};
    use core_standards::LayerRef;

    /// A frontend: screens use features, features use data access.
    fn layers() -> Layers {
        let layer = |id: &str, uses: &[&str]| LayoutLayer {
            id: id.into(),
            role: id.into(),
            place: Some(format!("frontend/{id}")),
            not_used: None,
            may_use: (uses.iter())
                .map(|layer| LayerRef {
                    part_kind: None,
                    layer: (*layer).into(),
                })
                .collect(),
            foreign: false,
        };
        let layout = ProjectLayout {
            map_revision: 1,
            standards_base: 1,
            standards_additions: None,
            held: Vec::new(),
            parts: vec![LayoutPart {
                id: PartId::from_recorded("web".into()),
                parent: None,
                title: "Web".into(),
                kind: Some("frontend".into()),
                folder: "frontend".into(),
                grouping: false,
                holds: Vec::new(),
                layers: vec![
                    layer("screens", &["features"]),
                    layer("features", &["data_access"]),
                    layer("data_access", &[]),
                ],
                rules: Vec::new(),
            }],
        };
        Layers {
            layout,
            exceptions: Vec::new(),
            enforce: Enforce::Refuse,
        }
    }

    /// T1 makes the data access; T2 writes `writes` and uses it.
    fn plan(writes: &[&str]) -> PlanContent {
        let task = |number: u32, writes: &[&str], contract: serde_json::Value| TaskContent {
            number,
            title: format!("Task {number}"),
            goal: String::new(),
            reads: Vec::new(),
            writes: writes.iter().map(|w| (*w).to_string()).collect(),
            acceptance: Vec::new(),
            contract: Some(serde_json::from_value(contract).unwrap()),
            phases: Vec::new(),
        };
        let made = serde_json::json!({
            "files": [{"path": "frontend/data_access/api.js", "action": "create", "purpose": "x"}],
            "produces": [{"id": "o1", "artifact": "frontend/data_access/api.js"}],
        });
        let uses = serde_json::json!({"uses": [{
            "source": {"kind": "task", "target": {"kind": "local", "task": 1}, "output": "o1"},
            "purpose": "The list",
        }]});
        PlanContent {
            tasks: [
                (1, task(1, &["frontend/data_access/**"], made)),
                (2, task(2, writes, uses)),
            ]
            .into(),
            title: String::new(),
            goal: String::new(),
            links: Vec::new(),
            bindings: Vec::new(),
        }
    }

    #[test]
    fn a_screen_that_is_to_use_the_data_access_is_found_while_the_plan_is_written() {
        let found = layers().blockers(&plan(&["frontend/screens/main.js", "tests/main.test.js"]));
        assert_eq!(found.len(), 1);
        let said = &found[0].message;
        for part in [
            "T2 uses T1's output `o1`",
            "frontend.data_access",
            "frontend.screens, which may use only frontend.features",
        ] {
            assert!(said.contains(part), "{said}");
        }
        // It writes the feature between them, may write anywhere, or joins them.
        for writes in [
            &["frontend/screens/main.js", "frontend/features/list.js"][..],
            &["frontend/**"],
            &["frontend/screens/main.js", "frontend/main.js"],
        ] {
            assert_eq!(layers().blockers(&plan(writes)), [], "{writes:?}");
        }
    }
}
