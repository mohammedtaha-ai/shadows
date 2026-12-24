//! One job: a plan version's task and link rows —
//! the columns a task's content is stored in, reading them back (one task by
//! id or by number included), and making them say what an edit left. The
//! version row itself is `edit.rs`, `draft.rs` and `read.rs`.

use std::collections::HashMap;

use sqlx::SqliteConnection;

use crate::TaskParent;
use crate::TaskPreview;
use core_db::StorageError;

impl TaskRows {
    pub(crate) async fn preview(
        conn: &mut SqliteConnection,
        workflow: &WorkflowId,
        number: u32,
    ) -> Result<Option<TaskPreview>, StorageError> {
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT contract_json, state FROM task WHERE workflow_id=? AND number=?",
        )
        .bind(workflow.as_str())
        .bind(number)
        .fetch_optional(&mut *conn)
        .await?;
        row.map(|(json, state)| {
            let content: Contract = serde_json::from_str(&json)?;
            Ok(TaskPreview {
                number,
                title: content.title,
                goal: content.goal,
                acceptance: content.acceptance,
                state,
            })
        })
        .transpose()
    }
}

use crate::model::{
    AcceptanceItem, Link, LinkKind, PlanContent, PlanTask, TaskContent, TaskId, WorkflowId,
};

/// `contract_json` as stored: title, goal and acceptance.
#[derive(serde::Serialize, serde::Deserialize)]
struct Contract {
    title: String,
    goal: String,
    acceptance: Vec<AcceptanceItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    phases: Vec<crate::Phase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    contract: Option<crate::TaskContract>,
}

/// `scope_json` as stored: the declared scope.
#[derive(serde::Serialize, serde::Deserialize)]
struct Scope {
    reads: Vec<String>,
    writes: Vec<String>,
}

impl TaskRows {
    pub(crate) async fn tasks_of(
        conn: &mut SqliteConnection,
        workflow: &WorkflowId,
    ) -> Result<Vec<PlanTask>, StorageError> {
        let rows: Vec<(String, u32, String, String)> = sqlx::query_as(
            "SELECT id, number, contract_json, scope_json FROM task
          WHERE workflow_id = ? ORDER BY number",
        )
        .bind(workflow.as_str())
        .fetch_all(&mut *conn)
        .await?;
        rows.into_iter()
            .map(|(id, number, contract, scope)| {
                let contract: Contract = serde_json::from_str(&contract)?;
                let scope: Scope = serde_json::from_str(&scope)?;
                Ok(PlanTask {
                    id: TaskId::from_stored(id),
                    part_of: None,
                    content: TaskContent {
                        number,
                        title: contract.title,
                        goal: contract.goal,
                        reads: scope.reads,
                        writes: scope.writes,
                        acceptance: contract.acceptance,
                        phases: contract.phases,
                        contract: contract.contract,
                    },
                })
            })
            .collect()
    }
}

/// The number and title of task `id`, if it is a task of `workflow`.
impl TaskRows {
    pub(crate) async fn task_of(
        conn: &mut SqliteConnection,
        workflow: &WorkflowId,
        id: &TaskId,
    ) -> Result<Option<(u32, String)>, StorageError> {
        let row: Option<(u32, String)> = sqlx::query_as(
            "SELECT number, contract_json FROM task WHERE id = ? AND workflow_id = ?",
        )
        .bind(id.as_str())
        .bind(workflow.as_str())
        .fetch_optional(&mut *conn)
        .await?;
        row.map(|(number, contract)| Ok((number, title(&contract)?)))
            .transpose()
    }
}

/// The id and title of `workflow`'s task numbered `number`, if it has one.
impl TaskRows {
    pub(crate) async fn task_numbered(
        conn: &mut SqliteConnection,
        workflow: &WorkflowId,
        number: u32,
    ) -> Result<Option<(TaskId, String)>, StorageError> {
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT id, contract_json FROM task WHERE workflow_id = ? AND number = ?",
        )
        .bind(workflow.as_str())
        .bind(number)
        .fetch_optional(&mut *conn)
        .await?;
        row.map(|(id, contract)| Ok((TaskId::from_stored(id), title(&contract)?)))
            .transpose()
    }
}

fn title(contract_json: &str) -> Result<String, StorageError> {
    Ok(serde_json::from_str::<Contract>(contract_json)?.title)
}

/// In an explicit order: the waiting task's number, the number it waits
/// for, then the kind.
impl TaskRows {
    pub(crate) async fn links_of(
        conn: &mut SqliteConnection,
        workflow: &WorkflowId,
    ) -> Result<Vec<Link>, StorageError> {
        let rows: Vec<(u32, u32, String, String, Option<String>)> = sqlx::query_as(
            "SELECT t.number, a.number, p.kind, p.label, p.waiting_items
           FROM task_parent p
           JOIN task t ON t.id = p.task_id
           JOIN task a ON a.id = p.parent_id
          WHERE p.workflow_id = ?
          ORDER BY t.number, a.number, p.kind",
        )
        .bind(workflow.as_str())
        .fetch_all(&mut *conn)
        .await?;
        let mut links: Vec<Link> = rows
            .into_iter()
            .map(|(task, after, kind, label, waiting)| {
                let kind = TaskRows::stored_kind(&kind)?;
                Ok(Link {
                    task,
                    after: after.into(),
                    kind,
                    label,
                    waiting_items: match waiting {
                        Some(json) => serde_json::from_str(&json)?,
                        None => Vec::new(),
                    },
                })
            })
            .collect::<Result<_, StorageError>>()?;
        links.extend(super::dependencies::DependenciesRows::links_of(conn, workflow).await?);
        links.sort_by(|a, b| link_order(a).cmp(&link_order(b)));
        Ok(links)
    }
}

fn link_order(link: &Link) -> (u32, u8, u32, &str, u32, &str) {
    match &link.after {
        TaskParent::Local(number) => (link.task, 0, *number, "", 0, link.kind.as_str()),
        TaskParent::Plan { plan_id, task } => {
            (link.task, 1, 0, plan_id.as_str(), *task, link.kind.as_str())
        }
    }
}

impl TaskRows {
    pub(super) fn stored_kind(kind: &str) -> Result<LinkKind, StorageError> {
        match kind {
            "needs" => Ok(LinkKind::Needs),
            "completes_after" => Ok(LinkKind::CompletesAfter),
            other => Err(StorageError::Constraint(format!(
                "unknown link kind: {other}"
            ))),
        }
    }
}

/// Makes the version's task and link rows say `after`, given the rows it
/// holds now (`before`): removed tasks go, changed ones are rewritten, new
/// ones get an id, unchanged ones are left alone; the links are replaced,
/// their ends resolved by task number.
impl TaskRows {
    pub(crate) async fn write_content(
        conn: &mut SqliteConnection,
        workflow: &WorkflowId,
        before: &[PlanTask],
        after: &PlanContent,
        ts: &str,
    ) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM task_parent WHERE workflow_id = ?")
            .bind(workflow.as_str())
            .execute(&mut *conn)
            .await?;
        super::dependencies::DependenciesRows::clear(conn, workflow).await?;
        super::bindings::BindingsRows::clear(conn, workflow).await?;
        let mut ids: HashMap<u32, TaskId> = HashMap::new();
        for old in before {
            let number = old.content.number;
            match after.tasks.get(&number) {
                None => {
                    sqlx::query("DELETE FROM task WHERE id = ?")
                        .bind(old.id.as_str())
                        .execute(&mut *conn)
                        .await?;
                }
                Some(new) => {
                    if *new != old.content {
                        let (contract, scope) = columns(new)?;
                        sqlx::query(
                            "UPDATE task SET contract_json = ?, scope_json = ?, updated_at = ?
                          WHERE id = ?",
                        )
                        .bind(contract)
                        .bind(scope)
                        .bind(ts)
                        .bind(old.id.as_str())
                        .execute(&mut *conn)
                        .await?;
                    }
                    ids.insert(number, old.id.clone());
                }
            }
        }
        for (number, task) in &after.tasks {
            if ids.contains_key(number) {
                continue;
            }
            let id = TaskId::generate();
            let (contract, scope) = columns(task)?;
            sqlx::query(
                "INSERT INTO task
               (id, workflow_id, number, contract_json, scope_json, created_at, updated_at)
             VALUES (?,?,?,?,?,?,?)",
            )
            .bind(id.as_str())
            .bind(workflow.as_str())
            .bind(number)
            .bind(contract)
            .bind(scope)
            .bind(ts)
            .bind(ts)
            .execute(&mut *conn)
            .await?;
            ids.insert(*number, id);
        }
        for link in &after.links {
            let end = |n: u32| {
                ids.get(&n).ok_or_else(|| {
                    StorageError::Constraint(format!("a link names T{n}, which is not stored"))
                })
            };
            if let TaskParent::Plan { plan_id, task } = &link.after {
                super::dependencies::DependenciesRows::put(
                    conn,
                    workflow,
                    end(link.task)?,
                    link,
                    plan_id,
                    *task,
                )
                .await?;
                continue;
            }
            let waiting = match link.kind {
                LinkKind::Needs => None,
                LinkKind::CompletesAfter => Some(serde_json::to_string(&link.waiting_items)?),
            };
            sqlx::query(
                "INSERT INTO task_parent
               (workflow_id, task_id, parent_id, kind, label, waiting_items)
             VALUES (?,?,?,?,?,?)",
            )
            .bind(workflow.as_str())
            .bind(end(link.task)?.as_str())
            .bind(end(link.after.number())?.as_str())
            .bind(link.kind.as_str())
            .bind(&link.label)
            .bind(waiting)
            .execute(&mut *conn)
            .await?;
        }
        super::bindings::BindingsRows::write(conn, workflow, &after.bindings).await?;
        Ok(())
    }
}

/// A task's `contract_json` and `scope_json`.
fn columns(task: &TaskContent) -> Result<(String, String), StorageError> {
    let contract = Contract {
        title: task.title.clone(),
        goal: task.goal.clone(),
        acceptance: task.acceptance.clone(),
        phases: task.phases.clone(),
        contract: task.contract.clone(),
    };
    let scope = Scope {
        reads: task.reads.clone(),
        writes: task.writes.clone(),
    };
    Ok((
        serde_json::to_string(&contract)?,
        serde_json::to_string(&scope)?,
    ))
}

pub(crate) struct TaskRows;

impl crate::Plans {
    pub async fn task_of(
        conn: &mut SqliteConnection,
        workflow: &WorkflowId,
        id: &TaskId,
    ) -> Result<Option<(u32, String)>, StorageError> {
        TaskRows::task_of(conn, workflow, id).await
    }
}
