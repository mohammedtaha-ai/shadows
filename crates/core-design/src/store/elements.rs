//! Persistence of element revisions: tables, screens, flows and technologies.
use std::collections::HashSet;

use core_db::{CommandContext, JournalEntry, Storage, StorageError};
use core_grants::Writer;
use core_projects::Projects;
use core_threads::{DesignScreenRef, Threads};
use sqlx::{FromRow, SqliteConnection};

use super::proposal_origin::ProposalOrigin;
use super::{DesignStore, outcomes::OutcomesRows};
use crate::elements::{ElementRules, ElementWrite};
use crate::{
    Design, DesignElement, DesignError, ElementContent, ElementDelete, ElementInput, ElementKind,
    OperationId, PartId, ProjectId, ScreenContent, TableContent,
};

const LIVE_LIMIT: usize = 500;

#[derive(FromRow)]
struct ElementRow {
    element_id: String,
    revision: i64,
    part_id: Option<String>,
    outcomes_json: String,
    content_json: String,
    deleted: bool,
    written_by: String,
    created_at: String,
    approved_at: Option<String>,
}

impl ElementRow {
    fn view(self, project: &ProjectId) -> Result<DesignElement, DesignError> {
        Ok(DesignElement {
            id: self.element_id,
            revision: self.revision,
            project_id: project.clone(),
            part_id: self.part_id.map(PartId::from_stored),
            outcomes: serde_json::from_str(&self.outcomes_json)?,
            content: serde_json::from_str(&self.content_json)?,
            deleted: self.deleted,
            written_by: self.written_by,
            created_at: self.created_at,
            approved_at: self.approved_at,
        })
    }
}

impl Design {
    /// Every element of `project` at its latest revision, removed ones included, by element number.
    pub async fn elements_in(
        tx: &mut core_db::Tx,
        project: &ProjectId,
    ) -> Result<Vec<DesignElement>, DesignError> {
        Projects::require_live_in(tx, project).await?;
        latest_elements(tx, project, true).await
    }

    pub async fn screens_in(
        tx: &mut core_db::Tx,
        project: &ProjectId,
    ) -> Result<Vec<DesignElement>, DesignError> {
        Projects::require_live_in(tx, project).await?;
        Ok(latest_elements(tx, project, true)
            .await?
            .into_iter()
            .filter(|e| !e.deleted && matches!(e.content, ElementContent::Screen(_)))
            .collect())
    }
}
impl DesignStore {
    pub(crate) async fn write_elements_in(
        &self,
        ctx: CommandContext,
        writer: Writer,
        project: ProjectId,
        turn: Option<OperationId>,
        write: ElementWrite,
    ) -> Result<Vec<DesignElement>, DesignError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let origin =
                        ProposalOrigin::new(conn, &writer, &project, turn.as_ref()).await?;
                    if let Some(at) =
                        CommandContext::classify(conn, &ctx, "Project", project.as_str()).await?
                    {
                        return recorded(conn, &project, &at).await;
                    }
                    origin.require_running(conn).await?;
                    let ts = Storage::now();
                    let written = match write {
                        ElementWrite::Put(inputs) => {
                            put_elements_in(conn, &project, inputs, &ctx.principal_id, &ts).await?
                        }
                        ElementWrite::Delete(input) => {
                            vec![
                                delete_element_in(conn, &project, input, &ctx.principal_id, &ts)
                                    .await?,
                            ]
                        }
                    };
                    for element in &written {
                        journal(conn, &origin, element, &ts).await?;
                        if matches!(element.content, ElementContent::Screen(_)) {
                            keep_design_targets(conn, &origin, &writer, element, &ts).await?;
                        }
                    }
                    let at: Vec<_> = written
                        .iter()
                        .map(|e| format!("{}@{}", e.id, e.revision))
                        .collect();
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Project",
                        project.as_str(),
                        "Element",
                        &at.join(","),
                        &ts,
                    )
                    .await?;
                    Ok(written)
                })
            })
            .await
    }

    pub(crate) async fn settle_element_in(
        conn: &mut SqliteConnection,
        element: &DesignElement,
        part: Option<&PartId>,
        outcomes: &[crate::OutcomeId],
    ) -> Result<(), DesignError> {
        sqlx::query(
            "UPDATE design_elements
                SET part_id=COALESCE(part_id,?),
                    outcomes_json=CASE outcomes_json WHEN '[]' THEN ? ELSE outcomes_json END
              WHERE project_id=? AND element_id=? AND revision=?",
        )
        .bind(part.map(PartId::as_str))
        .bind(serde_json::to_string(outcomes)?)
        .bind(element.project_id.as_str())
        .bind(&element.id)
        .bind(element.revision)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub(crate) async fn elements(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<DesignElement>, DesignError> {
        let mut tx = self.storage.reader().begin().await?;
        Projects::require_live_in(&mut tx, project).await?;
        let result = latest_elements(&mut tx, project, true).await?;
        tx.commit().await?;
        Ok(result)
    }

    pub(crate) async fn element_revisions(
        &self,
        project: &ProjectId,
        id: &str,
    ) -> Result<Vec<DesignElement>, DesignError> {
        let mut tx = self.storage.reader().begin().await?;
        Projects::require_live_in(&mut tx, project).await?;
        let rows: Vec<ElementRow> = sqlx::query_as(
            "SELECT element_id, revision, part_id, outcomes_json, content_json, deleted,
                    written_by, created_at, approved_at
               FROM design_elements WHERE project_id=? AND element_id=?
              ORDER BY revision",
        )
        .bind(project.as_str())
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        rows.into_iter().map(|row| row.view(project)).collect()
    }

    pub(crate) async fn live_elements_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Vec<DesignElement>, DesignError> {
        latest_elements(conn, project, false).await
    }

    pub(crate) async fn element_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        id: &str,
        revision: Option<i64>,
    ) -> Result<Option<DesignElement>, DesignError> {
        Projects::require_live_in(conn, project).await?;
        find_revision(conn, project, id, revision).await
    }
}

async fn find_revision(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    id: &str,
    revision: Option<i64>,
) -> Result<Option<DesignElement>, DesignError> {
    let row: Option<ElementRow> = sqlx::query_as(
        "SELECT element_id, revision, part_id, outcomes_json, content_json, deleted,
                written_by, created_at, approved_at
           FROM design_elements
          WHERE project_id=? AND element_id=? AND (? IS NULL OR revision=?)
          ORDER BY revision DESC LIMIT 1",
    )
    .bind(project.as_str())
    .bind(id)
    .bind(revision)
    .bind(revision)
    .fetch_optional(conn)
    .await?;
    row.map(|row| row.view(project)).transpose()
}

async fn latest_elements(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    include_deleted: bool,
) -> Result<Vec<DesignElement>, DesignError> {
    let rows: Vec<ElementRow> = sqlx::query_as(
        "SELECT element_id, revision, part_id, outcomes_json, content_json, deleted,
                written_by, created_at, approved_at
           FROM design_elements AS element
          WHERE project_id=? AND (? OR deleted=0)
            AND revision=(
                SELECT MAX(newer.revision) FROM design_elements AS newer
                 WHERE newer.project_id=element.project_id AND newer.element_id=element.element_id
            )
          ORDER BY CAST(SUBSTR(element_id, 2) AS INTEGER), element_id",
    )
    .bind(project.as_str())
    .bind(include_deleted)
    .fetch_all(conn)
    .await?;
    rows.into_iter().map(|row| row.view(project)).collect()
}

async fn recorded(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    at: &str,
) -> Result<Vec<DesignElement>, DesignError> {
    let mut found = Vec::new();
    for at in at.split(',') {
        let (id, revision) = at
            .rsplit_once('@')
            .and_then(|(id, number)| Some((id, number.parse::<i64>().ok()?)))
            .ok_or(StorageError::NotFound("element command outcome"))?;
        found.push(
            find_revision(conn, project, id, Some(revision))
                .await?
                .ok_or(StorageError::NotFound("element revision"))?,
        );
    }
    Ok(found)
}

async fn journal(
    conn: &mut SqliteConnection,
    origin: &ProposalOrigin<'_>,
    element: &DesignElement,
    ts: &str,
) -> Result<(), DesignError> {
    let event = origin
        .journal("DesignElementChanged")
        .with_payload(serde_json::json!({
            "project_id": element.project_id,
            "element_id": element.id,
            "revision": element.revision,
        }));
    JournalEntry::append_event(conn, event, ts).await?;
    Ok(())
}

/// Design conversations hold Screens at a revision. A Screen chosen without a task follows what
/// is written here, and one the designer wrote joins that conversation's selection.
async fn keep_design_targets(
    conn: &mut SqliteConnection,
    origin: &ProposalOrigin<'_>,
    writer: &Writer,
    screen: &DesignElement,
    ts: &str,
) -> Result<(), DesignError> {
    let revision = (!screen.deleted).then_some(screen.revision);
    let mut changed =
        Threads::follow_screen_in(conn, &screen.project_id, &screen.id, revision).await?;
    if let (Writer::Designer { thread, .. }, Some(revision)) = (writer, revision) {
        let target = DesignScreenRef {
            id: screen.id.clone(),
            revision,
        };
        if let Some(scope) = Threads::add_design_target_in(conn, thread, target).await? {
            changed.push((thread.clone(), scope));
        }
    }
    for (thread, scope) in changed {
        let event = origin
            .journal("DesignTargetsChanged")
            .with_thread(thread.as_str())
            .with_payload(serde_json::json!({
                "project_id": screen.project_id, "thread_id": thread, "scope_revision": scope,
            }));
        JournalEntry::append_event(conn, event, ts).await?;
    }
    Ok(())
}

async fn editable(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    id: &str,
    expected: i64,
) -> Result<DesignElement, DesignError> {
    let element = find_revision(conn, project, id, None)
        .await?
        .ok_or_else(|| invalid(format!("{id} is not an element of this project")))?;
    let latest = element.revision;
    if latest != expected {
        return Err(DesignError::ElementStale(format!(
            "{id} is at revision {latest}, not {expected}"
        )));
    }
    if element.deleted {
        return Err(invalid(format!("{id} is deleted; write a new element")));
    }
    Ok(element)
}

async fn highest_number(
    conn: &mut SqliteConnection,
    project: &ProjectId,
) -> Result<i64, DesignError> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(MAX(CAST(SUBSTR(element_id, 2) AS INTEGER)), 0)
           FROM design_elements WHERE project_id=?",
    )
    .bind(project.as_str())
    .fetch_one(conn)
    .await?)
}

/// The inputs may name each other in any order, so every one takes its place before any
/// reference is resolved or checked.
async fn put_elements_in(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    inputs: Vec<ElementInput>,
    by: &str,
    ts: &str,
) -> Result<Vec<DesignElement>, DesignError> {
    let mut live = latest_elements(conn, project, false).await?;
    let mut number = highest_number(conn, project).await?;
    let mut written: Vec<(String, Option<DesignElement>)> = Vec::new();
    for input in inputs {
        let input = ElementRules::normalise(input)?;
        let kind = input.content.kind();
        let current = match (&input.id, input.expected_revision) {
            (Some(id), Some(expected)) => Some(editable(conn, project, id, expected).await?),
            _ => None,
        };
        let element = match &current {
            Some(current) => {
                if current.content.kind() != kind {
                    return Err(invalid(format!(
                        "{} is a {}; its kind does not change",
                        current.id,
                        current.content.kind().as_str()
                    )));
                }
                DesignElement {
                    revision: current.revision + 1,
                    part_id: input.part_id.or_else(|| current.part_id.clone()),
                    outcomes: if input.outcomes.is_empty() {
                        current.outcomes.clone()
                    } else {
                        input.outcomes
                    },
                    content: input.content,
                    written_by: by.into(),
                    created_at: ts.into(),
                    approved_at: None,
                    ..current.clone()
                }
            }
            None => {
                number += 1;
                DesignElement {
                    id: format!("E{number}"),
                    revision: 1,
                    project_id: project.clone(),
                    part_id: input.part_id,
                    outcomes: input.outcomes,
                    content: input.content,
                    deleted: false,
                    written_by: by.into(),
                    created_at: ts.into(),
                    approved_at: None,
                }
            }
        };
        check_placement(conn, project, &element).await?;
        if written.iter().any(|(id, _)| id == &element.id) {
            return Err(invalid(format!("{} is written twice", element.id)));
        }
        written.push((element.id.clone(), current));
        match live.iter_mut().find(|other| other.id == element.id) {
            Some(other) => *other = element,
            None => live.push(element),
        }
    }
    if written.iter().any(|(_, current)| current.is_none()) && live.len() > LIVE_LIMIT {
        return Err(invalid(format!(
            "this project has {LIVE_LIMIT} elements; delete one first"
        )));
    }
    let names = Names::of(&live);
    for element in &mut live {
        if written.iter().any(|(id, _)| id == &element.id) {
            names.resolve(&mut element.content);
        }
    }
    let mut result = Vec::with_capacity(written.len());
    for (id, current) in written {
        let element = live
            .iter()
            .find(|element| element.id == id)
            .ok_or(StorageError::NotFound("element"))?;
        check_identity(&id, &element.content, &live)?;
        match &element.content {
            ElementContent::Table(table) => check_columns(&id, table, &live)?,
            ElementContent::Screen(screen) => check_links(&id, screen, &live)?,
            ElementContent::Flow(_) | ElementContent::Technology(_) => {}
        }
        result.push(match current {
            Some(current) if current.content == element.content => {
                let placed = DesignElement {
                    part_id: element.part_id.clone(),
                    outcomes: element.outcomes.clone(),
                    ..current
                };
                place(conn, &placed).await?;
                placed
            }
            _ => {
                insert(conn, element).await?;
                element.clone()
            }
        });
    }
    Ok(result)
}

/// The live elements by kind and name, so one can refer to another before it knows its id.
struct Names(Vec<(ElementKind, String, String)>);

impl Names {
    fn of(live: &[DesignElement]) -> Self {
        Self(
            live.iter()
                .map(|e| {
                    let name = e.content.name().to_lowercase();
                    (e.content.kind(), name, e.id.clone())
                })
                .collect(),
        )
    }

    fn fix(&self, kind: ElementKind, value: &mut String) {
        let wanted = value.to_lowercase();
        if let Some((_, _, id)) = self.0.iter().find(|(of, name, id)| {
            *of == kind && (*name == wanted || id.eq_ignore_ascii_case(&wanted))
        }) {
            value.clone_from(id);
        }
    }

    fn resolve(&self, content: &mut ElementContent) {
        match content {
            ElementContent::Table(table) => {
                for column in &mut table.columns {
                    if let Some(target) = &mut column.references {
                        self.fix(ElementKind::Table, &mut target.table);
                    }
                }
                for relation in &mut table.relations {
                    self.fix(ElementKind::Table, &mut relation.to);
                    if let Some(through) = &mut relation.through {
                        self.fix(ElementKind::Table, through);
                    }
                }
            }
            ElementContent::Screen(screen) => {
                for link in &mut screen.leads_to {
                    self.fix(ElementKind::Screen, &mut link.screen);
                }
            }
            ElementContent::Flow(flow) => {
                for table in flow.reads.iter_mut().chain(&mut flow.writes) {
                    self.fix(ElementKind::Table, table);
                }
                for screen in &mut flow.screens {
                    self.fix(ElementKind::Screen, screen);
                }
            }
            ElementContent::Technology(_) => {}
        }
    }
}

async fn check_placement(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    element: &DesignElement,
) -> Result<(), DesignError> {
    let kind = element.content.kind();
    if let Some(part) = &element.part_id {
        let actual = Design::part_in(conn, project, part)
            .await
            .map_err(|error| match error {
                StorageError::NotFound(_) => {
                    invalid(format!("part {part} is not a part of this project"))
                }
                other => other.into(),
            })?;
        let actual_kind = actual.content.kind.as_deref().map(str::trim);
        let holders = match kind.held() {
            Some(held) => core_standards::Standards::effective_in(conn, project)
                .await?
                .holders(held)
                .into_iter()
                .map(str::to_owned)
                .collect(),
            None => Vec::new(),
        };
        if !holders.is_empty() && !holders.iter().any(|holder| actual_kind == Some(holder)) {
            let actual_kind = actual_kind
                .filter(|kind| !kind.is_empty())
                .unwrap_or("of no kind");
            return Err(invalid(format!(
                "a {} belongs to a part of kind {}; {part} is {actual_kind}",
                kind.as_str(),
                holders.join(" or ")
            )));
        }
    }
    for outcome in &element.outcomes {
        OutcomesRows::load(conn, project, outcome)
            .await
            .map_err(|error| match error {
                StorageError::NotFound(_) => invalid(format!(
                    "outcome {outcome} is not in this project's roadmap"
                )),
                other => other.into(),
            })?;
    }
    Ok(())
}

fn check_identity(
    id: &str,
    content: &ElementContent,
    live: &[DesignElement],
) -> Result<(), DesignError> {
    let kind = content.kind();
    let name = content.name();
    let folded = name.to_lowercase();
    for other in live.iter().filter(|other| other.id != id) {
        if other.content.kind() == kind && other.content.name().to_lowercase() == folded {
            return Err(invalid(format!(
                "a {} named `{name}` already exists: {}",
                kind.as_str(),
                other.id
            )));
        }
        if let (ElementContent::Screen(screen), ElementContent::Screen(previous)) =
            (content, &other.content)
            && let Some(route) = &screen.route
            && previous.route.as_ref() == Some(route)
        {
            return Err(invalid(format!(
                "the route `{route}` is already {}'s",
                other.id
            )));
        }
    }
    Ok(())
}

fn check_columns(
    id: &str,
    table: &TableContent,
    live: &[DesignElement],
) -> Result<(), DesignError> {
    let names: HashSet<_> = table
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .collect();
    for column in &table.columns {
        let Some(target) = &column.references else {
            continue;
        };
        let has_column = if target.table == id {
            names.contains(target.column.as_str())
        } else {
            let Some(ElementContent::Table(target_table)) = live
                .iter()
                .find(|other| other.id == target.table)
                .map(|other| &other.content)
            else {
                return Err(invalid(format!(
                    "`{}` references {}, which is not a table of this project",
                    column.name, target.table
                )));
            };
            target_table
                .columns
                .iter()
                .any(|col| col.name == target.column)
        };
        if !has_column {
            return Err(invalid(format!(
                "`{}` references {}.{}, which {} does not have",
                column.name, target.table, target.column, target.table
            )));
        }
    }
    for other in live.iter().filter(|other| other.id != id) {
        if let ElementContent::Table(other_table) = &other.content {
            for column in &other_table.columns {
                if let Some(target) = &column.references
                    && target.table == id
                    && !names.contains(target.column.as_str())
                {
                    return Err(invalid(format!(
                        "{}.{} is referenced by {}.{} ({}); change {} first",
                        table.name,
                        target.column,
                        other_table.name,
                        column.name,
                        other.id,
                        other.id
                    )));
                }
            }
        }
    }
    Ok(())
}

fn check_links(
    id: &str,
    screen: &ScreenContent,
    live: &[DesignElement],
) -> Result<(), DesignError> {
    for link in &screen.leads_to {
        if link.screen != id
            && !live.iter().any(|other| {
                other.id == link.screen && matches!(other.content, ElementContent::Screen(_))
            })
        {
            return Err(invalid(format!(
                "{} is not a screen of this project",
                link.screen
            )));
        }
    }
    Ok(())
}

async fn delete_element_in(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    input: ElementDelete,
    thread: &str,
    ts: &str,
) -> Result<DesignElement, DesignError> {
    let id = input.id.trim();
    let current = editable(conn, project, id, input.expected_revision).await?;
    for other in latest_elements(conn, project, false).await? {
        if other.id == id {
            continue;
        }
        if let Some(detail) = refers(&other.content, id) {
            return Err(invalid(format!(
                "{id} is referenced by {} ({detail}); change {} first",
                other.id, other.id
            )));
        }
    }
    let gone = DesignElement {
        revision: current.revision + 1,
        deleted: true,
        written_by: thread.into(),
        created_at: ts.into(),
        approved_at: None,
        ..current
    };
    insert(conn, &gone).await?;
    Ok(gone)
}

/// How `content` points at the element `id`, when it does.
fn refers(content: &ElementContent, id: &str) -> Option<String> {
    match content {
        ElementContent::Table(table) => table
            .columns
            .iter()
            .find(|column| column.references.as_ref().is_some_and(|t| t.table == id))
            .map(|column| format!("{}.{}", table.name, column.name))
            .or_else(|| {
                table
                    .relations
                    .iter()
                    .any(|r| r.to == id || r.through.as_deref() == Some(id))
                    .then(|| format!("{} is related to it", table.name))
            }),
        ElementContent::Screen(screen) => screen
            .leads_to
            .iter()
            .any(|link| link.screen == id)
            .then(|| "leads to it".to_owned()),
        ElementContent::Flow(flow) => flow
            .reads
            .iter()
            .chain(&flow.writes)
            .chain(&flow.screens)
            .any(|named| named == id)
            .then(|| format!("the flow {} uses it", flow.name)),
        ElementContent::Technology(_) => None,
    }
}

/// A part and outcomes say where an element belongs, not what it is.
async fn place(conn: &mut SqliteConnection, element: &DesignElement) -> Result<(), DesignError> {
    sqlx::query(
        "UPDATE design_elements SET part_id=?, outcomes_json=?
          WHERE project_id=? AND element_id=? AND revision=?",
    )
    .bind(element.part_id.as_ref().map(PartId::as_str))
    .bind(serde_json::to_string(&element.outcomes)?)
    .bind(element.project_id.as_str())
    .bind(&element.id)
    .bind(element.revision)
    .execute(conn)
    .await?;
    Ok(())
}

async fn insert(conn: &mut SqliteConnection, element: &DesignElement) -> Result<(), DesignError> {
    sqlx::query(
        "INSERT INTO design_elements (
            project_id, element_id, revision, kind, name, part_id, outcomes_json, content_json,
            deleted, written_by, created_at
         ) VALUES (?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(element.project_id.as_str())
    .bind(&element.id)
    .bind(element.revision)
    .bind(element.content.kind().as_str())
    .bind(element.content.name())
    .bind(element.part_id.as_ref().map(PartId::as_str))
    .bind(serde_json::to_string(&element.outcomes)?)
    .bind(serde_json::to_string(&element.content)?)
    .bind(element.deleted)
    .bind(&element.written_by)
    .bind(&element.created_at)
    .execute(conn)
    .await?;
    Ok(())
}

fn invalid(message: String) -> DesignError {
    DesignError::InvalidElement(message)
}
