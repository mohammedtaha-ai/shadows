//! The structure library's rows and the version each project uses.

use super::StandardsStore;
use crate::shipped::{self, Shipped};
use crate::{
    BaseStandards, EffectiveStandards, Enforce, NewerVersion, ProjectStructure, Standards,
    StandardsError, Structure, StructureChange, StructureChoice, StructureContent, StructureCreate,
    StructureName, StructureRef, StructureSave, StructureSummary, StructureUser, StructureVersion,
    VersionRef,
};
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_projects::{ProjectId, Projects};
use futures_core::future::BoxFuture;
use sqlx::SqliteConnection;

/// Whom a library command belongs to: the library is one, whatever the project.
const LIBRARY: (&str, &str) = ("Library", "structures");

#[derive(sqlx::FromRow)]
pub(super) struct StructureRow {
    pub id: String,
    pub name: String,
    pub about: String,
    pub shipped: bool,
    pub archived_at: Option<String>,
}

#[derive(sqlx::FromRow)]
struct VersionRow {
    version: i64,
    structure_id: String,
    name: String,
    number: i64,
    content_json: String,
}

/// What a command's work answers.
type Answer<'a> = BoxFuture<'a, Result<String, StandardsError>>;

impl VersionRow {
    fn into_base(self) -> Result<BaseStandards, StorageError> {
        let content: StructureContent = serde_json::from_str(&self.content_json)?;
        Ok(BaseStandards {
            version: self.version,
            structure: StructureRef {
                id: self.structure_id,
                name: self.name,
                number: self.number,
            },
            parts: content.parts,
            rules: content.rules,
        })
    }
}

fn content(base: &BaseStandards) -> StructureContent {
    StructureContent {
        parts: base.parts.clone(),
        rules: base.rules.clone(),
    }
}

fn refuse(message: impl Into<String>) -> StandardsError {
    StandardsError::Invalid(message.into())
}

impl Standards {
    /// The structure version and the additions a project uses now, in the caller's snapshot.
    pub async fn effective_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<EffectiveStandards, StorageError> {
        let additions = Self::current_in(conn, project).await?;
        Ok(EffectiveStandards {
            base: match chosen(conn, project).await? {
                Some((version, _)) => Self::version_in(conn, version).await?,
                None => Self::base().clone(),
            },
            additions,
        })
    }

    /// The structure version recorded under this number. Numbers older than the library name no
    /// stored version: they read as the default, under their own number.
    pub async fn version_in(
        conn: &mut SqliteConnection,
        version: i64,
    ) -> Result<BaseStandards, StorageError> {
        if let Some(shipped) = shipped::all().iter().find(|s| s.base.version == version) {
            return Ok(shipped.base.clone());
        }
        match version_row(conn, version).await? {
            Some(row) => row.into_base(),
            None => Ok(BaseStandards {
                version,
                ..Self::base().clone()
            }),
        }
    }

    /// What Shadows does when an attempt of this project breaks its layers.
    pub async fn enforce_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Enforce, StorageError> {
        Ok(chosen(conn, project)
            .await?
            .map(|(_, enforce)| enforce)
            .unwrap_or_default())
    }
}

/// Refuses `version` for a project whose work has begun, unless it is of the project's own
/// structure or of one made from it: a project does not change its structure halfway, it adds
/// to it.
pub(super) async fn stays_in(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    version: i64,
) -> Result<(), StandardsError> {
    let now = Standards::effective_in(conn, project).await?.base.structure;
    let own: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM structure_version chosen
           JOIN structure_version first ON first.structure_id=chosen.structure_id
           LEFT JOIN structure_version origin ON origin.version=first.made_from
         WHERE chosen.version=? AND (chosen.structure_id=? OR origin.structure_id=?))",
    )
    .bind(version)
    .bind(&now.id)
    .bind(&now.id)
    .fetch_one(conn)
    .await
    .map_err(StorageError::from)?;
    if own {
        return Ok(());
    }
    Err(refuse(format!(
        "This project is already being built on {}. A structure is chosen before the first task \
         starts; now change {} itself, or a copy of it",
        now.name, now.name
    )))
}

async fn chosen(
    conn: &mut SqliteConnection,
    project: &ProjectId,
) -> Result<Option<(i64, Enforce)>, StorageError> {
    let row: Option<(i64, String)> =
        sqlx::query_as("SELECT version,enforce FROM project_structure WHERE project_id=?")
            .bind(project.as_str())
            .fetch_optional(conn)
            .await?;
    Ok(row.map(|(version, enforce)| (version, Enforce::from_stored(&enforce))))
}

async fn version_row(
    conn: &mut SqliteConnection,
    version: i64,
) -> Result<Option<VersionRow>, StorageError> {
    Ok(sqlx::query_as(
        "SELECT v.version,v.structure_id,s.name,v.number,v.content_json
           FROM structure_version v JOIN structure s ON s.id=v.structure_id WHERE v.version=?",
    )
    .bind(version)
    .fetch_optional(conn)
    .await?)
}

async fn structure_rows(conn: &mut SqliteConnection) -> Result<Vec<StructureRow>, StorageError> {
    Ok(sqlx::query_as(
        "SELECT s.id,s.name,s.about,s.shipped,s.archived_at FROM structure s
          ORDER BY (SELECT MIN(version) FROM structure_version WHERE structure_id=s.id)",
    )
    .fetch_all(conn)
    .await?)
}

pub(super) async fn structure_row(
    conn: &mut SqliteConnection,
    id: &str,
) -> Result<StructureRow, StorageError> {
    sqlx::query_as("SELECT id,name,about,shipped,archived_at FROM structure WHERE id=?")
        .bind(id)
        .fetch_optional(conn)
        .await?
        .ok_or(StorageError::NotFound("structure"))
}

/// The number across structures of one version, and its own number: the latest when none is named.
pub(super) async fn find_version(
    conn: &mut SqliteConnection,
    id: &str,
    number: Option<i64>,
) -> Result<(i64, i64), StorageError> {
    sqlx::query_as(
        "SELECT version,number FROM structure_version
          WHERE structure_id=? AND (? IS NULL OR number=?) ORDER BY number DESC LIMIT 1",
    )
    .bind(id)
    .bind(number)
    .bind(number)
    .fetch_optional(conn)
    .await?
    .ok_or(StorageError::NotFound("structure version"))
}

/// The structure that already has this name, letter case aside.
pub(super) async fn named(
    conn: &mut SqliteConnection,
    name: &str,
) -> Result<Option<StructureRow>, StorageError> {
    let name = name.to_lowercase();
    Ok(structure_rows(conn)
        .await?
        .into_iter()
        .find(|row| row.name.to_lowercase() == name))
}

pub(super) async fn require_free_name(
    conn: &mut SqliteConnection,
    name: &str,
) -> Result<(), StandardsError> {
    match named(conn, name).await? {
        None => Ok(()),
        Some(row) => Err(refuse(format!(
            "a structure named {} already exists{}. Choose another name",
            row.name,
            if row.archived_at.is_some() {
                ", archived"
            } else {
                ""
            }
        ))),
    }
}

async fn free_name(conn: &mut SqliteConnection, wanted: &str) -> Result<String, StorageError> {
    let mut name = wanted.to_owned();
    let mut n = 2;
    while named(conn, &name).await?.is_some() {
        name = format!("{wanted} {n}");
        n += 1;
    }
    Ok(name)
}

/// Adds a version, to a new structure when it is that structure's first.
pub(super) async fn insert_version(
    conn: &mut SqliteConnection,
    structure: &str,
    note: &str,
    content: &StructureContent,
    made_from: Option<i64>,
    ts: &str,
) -> Result<i64, StorageError> {
    let version: i64 =
        sqlx::query_scalar("SELECT MAX(COALESCE(MAX(version),0)+1,?) FROM structure_version")
            .bind(shipped::FIRST_OWN_VERSION)
            .fetch_one(&mut *conn)
            .await?;
    sqlx::query(
        "INSERT INTO structure_version
           (version,structure_id,number,note,content_json,made_from,created_at)
         SELECT ?,?,COALESCE(MAX(number),0)+1,?,?,?,? FROM structure_version WHERE structure_id=?",
    )
    .bind(version)
    .bind(structure)
    .bind(note)
    .bind(serde_json::to_string(content)?)
    .bind(made_from)
    .bind(ts)
    .bind(structure)
    .execute(conn)
    .await?;
    Ok(version)
}

pub(super) async fn insert_structure(
    conn: &mut SqliteConnection,
    name: &str,
    about: &str,
    note: &str,
    content: &StructureContent,
    made_from: Option<i64>,
    ts: &str,
) -> Result<i64, StorageError> {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO structure (id,name,about,shipped,created_at) VALUES (?,?,?,0,?)")
        .bind(&id)
        .bind(name)
        .bind(about)
        .bind(ts)
        .execute(&mut *conn)
        .await?;
    insert_version(conn, &id, note, content, made_from, ts).await
}

/// Moves the project and says so in its events.
pub(super) async fn set_project(
    conn: &mut SqliteConnection,
    project: &ProjectId,
    version: i64,
    enforce: Enforce,
    ts: &str,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO project_structure (project_id,version,enforce,chosen_at) VALUES (?,?,?,?)
         ON CONFLICT (project_id) DO UPDATE SET version=excluded.version,
           enforce=excluded.enforce, chosen_at=excluded.chosen_at",
    )
    .bind(project.as_str())
    .bind(version)
    .bind(enforce.as_str())
    .bind(ts)
    .execute(&mut *conn)
    .await?;
    let base = Standards::version_in(conn, version).await?;
    let event = JournalEntry::new("ProjectStructureChanged", Actor::user("local"))
        .with_project(project.as_str())
        .with_payload(serde_json::json!({
            "project_id": project, "structure": base.structure, "enforce": enforce,
        }));
    JournalEntry::append_event(conn, event, ts).await?;
    Ok(())
}

async fn load(conn: &mut SqliteConnection, version: i64) -> Result<Structure, StandardsError> {
    let base = Standards::version_in(conn, version).await?;
    let row = structure_row(conn, &base.structure.id).await?;
    let versions: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT number,note,created_at FROM structure_version
          WHERE structure_id=? ORDER BY number",
    )
    .bind(&row.id)
    .fetch_all(&mut *conn)
    .await?;
    let made_from: Option<i64> = sqlx::query_scalar(
        "SELECT made_from FROM structure_version WHERE structure_id=? ORDER BY number LIMIT 1",
    )
    .bind(&row.id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(Structure {
        id: row.id,
        name: row.name,
        about: row.about,
        shipped: row.shipped,
        archived: row.archived_at.is_some(),
        versions: versions
            .into_iter()
            .map(|(number, note, created_at)| StructureVersion {
                number,
                note,
                created_at,
            })
            .collect(),
        number: base.structure.number,
        content: content(&base),
        made_from: match made_from {
            Some(from) => Some(Standards::version_in(conn, from).await?.structure),
            None => None,
        },
    })
}

async fn load_project(
    conn: &mut SqliteConnection,
    project: &ProjectId,
) -> Result<ProjectStructure, StandardsError> {
    let base = Standards::effective_in(conn, project).await?.base;
    let (version, latest) = find_version(conn, &base.structure.id, None).await?;
    let newer = if latest > base.structure.number {
        let newest = Standards::version_in(conn, version).await?;
        Some(NewerVersion {
            number: latest,
            changes: content(&newest).changes_since(&content(&base)),
        })
    } else {
        None
    };
    Ok(ProjectStructure {
        enforce: Standards::enforce_in(conn, project).await?,
        structure: StructureName {
            id: base.structure.id,
            name: base.structure.name,
        },
        number: base.structure.number,
        latest,
        newer,
    })
}

impl StandardsStore {
    pub(crate) async fn ship(&self, all: &'static [Shipped]) -> Result<(), StandardsError> {
        self.storage
            .write_txn_as(move |conn| Box::pin(async move { ship_in(conn, all).await }))
            .await
    }

    /// Runs a library command once: `work` answers the version or id it made, and a repeat of
    /// the command answers that again.
    async fn command(
        &self,
        ctx: CommandContext,
        work: impl for<'a> FnOnce(&'a mut Tx, String) -> Answer<'a> + Send + 'static,
    ) -> Result<String, StandardsError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let (scope, key) = LIBRARY;
                    if let Some(made) = CommandContext::classify(conn, &ctx, scope, key).await? {
                        return Ok(made);
                    }
                    let ts = Storage::now();
                    let made = work(&mut *conn, ts.clone()).await?;
                    let kind = "Structure";
                    CommandContext::record_command(conn, &ctx, scope, key, kind, &made, &ts)
                        .await?;
                    Ok(made)
                })
            })
            .await
    }

    async fn made(&self, version: &str) -> Result<Structure, StandardsError> {
        let version = version
            .parse()
            .map_err(|_| StorageError::NotFound("structure version"))?;
        let mut tx = self.storage.reader().begin().await?;
        load(&mut tx, version).await
    }

    pub(crate) async fn structures(
        &self,
        projects: Vec<(ProjectId, String)>,
    ) -> Result<Vec<StructureSummary>, StandardsError> {
        let mut tx = self.storage.reader().begin().await?;
        let mut used = Vec::new();
        for (project, name) in projects {
            let base = match chosen(&mut tx, &project).await? {
                Some((version, _)) => Standards::version_in(&mut tx, version).await?.structure,
                None => Standards::base().structure.clone(),
            };
            used.push((
                base.id,
                StructureUser {
                    project_id: project,
                    name,
                    number: base.number,
                },
            ));
        }
        let mut summaries = Vec::new();
        for row in structure_rows(&mut tx).await? {
            let (version, latest) = find_version(&mut tx, &row.id, None).await?;
            let base = Standards::version_in(&mut tx, version).await?;
            let made_from = sqlx::query_scalar(
                "SELECT origin.structure_id FROM structure_version first
                   JOIN structure_version origin ON origin.version=first.made_from
                 WHERE first.structure_id=? ORDER BY first.number LIMIT 1",
            )
            .bind(&row.id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(StorageError::from)?;
            summaries.push(StructureSummary {
                made_from,
                latest,
                parts: base.parts.len(),
                layers: base.parts.iter().map(|part| part.layers.len()).sum(),
                used_by: used
                    .iter()
                    .filter(|(id, _)| *id == row.id)
                    .map(|(_, user)| user.clone())
                    .collect(),
                id: row.id,
                name: row.name,
                about: row.about,
                shipped: row.shipped,
                archived: row.archived_at.is_some(),
            });
        }
        Ok(summaries)
    }

    pub(crate) async fn structure(
        &self,
        id: &str,
        number: Option<i64>,
    ) -> Result<Structure, StandardsError> {
        let mut tx = self.storage.reader().begin().await?;
        let (version, _) = find_version(&mut tx, id, number).await?;
        load(&mut tx, version).await
    }

    pub(crate) async fn create(
        &self,
        ctx: CommandContext,
        new: StructureCreate,
    ) -> Result<Structure, StandardsError> {
        let made = self
            .command(ctx, move |conn, ts| {
                Box::pin(async move {
                    require_free_name(conn, &new.name).await?;
                    let from = match &new.from {
                        Some(VersionRef { id, number }) => {
                            Some(find_version(conn, id, Some(*number)).await?.0)
                        }
                        None => None,
                    };
                    let (name, about) = (&new.name, &new.about);
                    let version =
                        insert_structure(conn, name, about, "", &new.content, from, &ts).await?;
                    Ok(version.to_string())
                })
            })
            .await?;
        self.made(&made).await
    }

    pub(crate) async fn import(
        &self,
        ctx: CommandContext,
        new: StructureCreate,
    ) -> Result<Structure, StandardsError> {
        let made = self
            .command(ctx, move |conn, ts| {
                Box::pin(async move {
                    let name = free_name(conn, &new.name).await?;
                    let (about, note) = (&new.about, "Imported from a file");
                    let version =
                        insert_structure(conn, &name, about, note, &new.content, None, &ts).await?;
                    Ok(version.to_string())
                })
            })
            .await?;
        self.made(&made).await
    }

    pub(crate) async fn save_version(
        &self,
        ctx: CommandContext,
        id: String,
        save: StructureSave,
    ) -> Result<Structure, StandardsError> {
        let made = self
            .command(ctx, move |conn, ts| {
                Box::pin(async move {
                    let row = structure_row(conn, &id).await?;
                    let (version, latest) = find_version(conn, &id, None).await?;
                    if latest != save.expected_latest {
                        return Err(StorageError::RevisionConflict {
                            current: latest,
                            summary: format!("{} has a newer version", row.name),
                        }
                        .into());
                    }
                    let before = Standards::version_in(conn, version).await?;
                    if content(&before) == save.content {
                        return Err(refuse("nothing differs from the latest version"));
                    }
                    let (note, new) = (&save.note, &save.content);
                    let made = if row.shipped {
                        let name = free_name(conn, &format!("My {}", row.name)).await?;
                        let from = Some(version);
                        insert_structure(conn, &name, &row.about, note, new, from, &ts).await?
                    } else {
                        insert_version(conn, &id, note, new, None, &ts).await?
                    };
                    Ok(made.to_string())
                })
            })
            .await?;
        self.made(&made).await
    }

    pub(crate) async fn change(
        &self,
        ctx: CommandContext,
        id: String,
        change: StructureChange,
    ) -> Result<Structure, StandardsError> {
        let id = self
            .command(ctx, move |conn, ts| {
                Box::pin(async move {
                    let row = structure_row(conn, &id).await?;
                    if row.shipped {
                        return Err(refuse(format!(
                            "{} comes with Shadows and stays as it is. Make a copy to change it",
                            row.name
                        )));
                    }
                    if let Some(name) = &change.name
                        && let Some(other) = named(conn, name).await?
                        && other.id != id
                    {
                        require_free_name(conn, name).await?;
                    }
                    let archived_at = match change.archived {
                        Some(true) => row.archived_at.or(Some(ts)),
                        Some(false) => None,
                        None => row.archived_at,
                    };
                    sqlx::query("UPDATE structure SET name=?,about=?,archived_at=? WHERE id=?")
                        .bind(change.name.unwrap_or(row.name))
                        .bind(change.about.unwrap_or(row.about))
                        .bind(archived_at)
                        .bind(&id)
                        .execute(&mut *conn)
                        .await?;
                    Ok(id)
                })
            })
            .await?;
        self.structure(&id, None).await
    }

    pub(crate) async fn project_structure(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectStructure, StandardsError> {
        let mut tx = self.storage.reader().begin().await?;
        load_project(&mut tx, project).await
    }

    pub(crate) async fn choose(
        &self,
        ctx: CommandContext,
        project: ProjectId,
        choice: StructureChoice,
        settled: bool,
    ) -> Result<ProjectStructure, StandardsError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let key = project.as_str();
                    if CommandContext::classify(conn, &ctx, "Project", key)
                        .await?
                        .is_some()
                    {
                        return load_project(conn, &project).await;
                    }
                    Projects::require_live_in(conn, &project).await?;
                    let row = structure_row(conn, &choice.structure_id).await?;
                    let (version, _) = find_version(conn, &row.id, Some(choice.number)).await?;
                    let now = Standards::effective_in(conn, &project).await?.base;
                    if row.archived_at.is_some() && now.structure.id != row.id {
                        return Err(refuse(format!(
                            "{} is archived. Bring it back before a project uses it",
                            row.name
                        )));
                    }
                    if settled {
                        stays_in(conn, &project, version).await?;
                    }
                    let ts = Storage::now();
                    set_project(conn, &project, version, choice.enforce, &ts).await?;
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Project",
                        key,
                        "ProjectStructure",
                        &version.to_string(),
                        &ts,
                    )
                    .await?;
                    load_project(conn, &project).await
                })
            })
            .await
    }
}

/// Writes what this binary ships and the database lacks. When a newer Full arrives, every
/// project that never chose is pinned to the Full it had: a new version changes no project.
async fn ship_in(conn: &mut Tx, all: &[Shipped]) -> Result<(), StandardsError> {
    let ts = Storage::now();
    let had: Option<i64> =
        sqlx::query_scalar("SELECT MAX(version) FROM structure_version WHERE structure_id=?")
            .bind(shipped::DEFAULT)
            .fetch_one(&mut *conn)
            .await?;
    for Shipped { about, base } in all {
        let StructureRef { id, name, number } = &base.structure;
        sqlx::query(
            "INSERT INTO structure (id,name,about,shipped,created_at) VALUES (?,?,?,1,?)
             ON CONFLICT (id) DO UPDATE SET about=excluded.about",
        )
        .bind(id)
        .bind(name)
        .bind(about)
        .bind(&ts)
        .execute(&mut *conn)
        .await?;
        sqlx::query(
            "INSERT OR IGNORE INTO structure_version
               (version,structure_id,number,note,content_json,created_at) VALUES (?,?,?,'',?,?)",
        )
        .bind(base.version)
        .bind(id)
        .bind(number)
        .bind(serde_json::to_string(&content(base))?)
        .bind(&ts)
        .execute(&mut *conn)
        .await?;
    }
    let fulls = || {
        all.iter()
            .map(|s| &s.base)
            .filter(|base| base.structure.id == shipped::DEFAULT)
            .map(|base| base.version)
    };
    // A database from before the library was on the first Full this list holds.
    let (Some(first), Some(newest)) = (fulls().min(), fulls().max()) else {
        return Ok(());
    };
    let had = had.unwrap_or(first);
    if newest > had {
        sqlx::query(
            "INSERT INTO project_structure (project_id,version,enforce,chosen_at)
             SELECT p.id,?,'refuse',? FROM project p
              WHERE NOT EXISTS (SELECT 1 FROM project_structure s WHERE s.project_id=p.id)",
        )
        .bind(had)
        .bind(&ts)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_newer_full_leaves_an_existing_project_on_the_one_it_had() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = std::sync::Arc::new(Storage::open(&tmp.path().join("s.db")).await.unwrap());
        let projects = Projects::new(storage.clone());
        let dir = tmp.path().to_str().unwrap();
        let old = projects
            .create("a".into(), "old", "Old", dir)
            .await
            .unwrap();
        let standards = Standards::new(storage.clone());
        standards.ship().await.unwrap();

        let mut newer = Standards::base().clone();
        newer.version += 1;
        newer.structure.number += 1;
        newer.rules.clear();
        let mut all: Vec<Shipped> = shipped::all()
            .iter()
            .map(|s| Shipped {
                about: s.about,
                base: s.base.clone(),
            })
            .collect();
        all.push(Shipped {
            about: "",
            base: newer,
        });
        storage
            .write_txn_as::<_, _, StandardsError>(move |conn| {
                Box::pin(async move { ship_in(conn, &all).await })
            })
            .await
            .unwrap();

        let used = standards.project_structure(&old.id).await.unwrap();
        assert_eq!((used.number, used.latest), (3, 4));
        assert!(used.newer.unwrap().changes[0].starts_with("Rule S1 is gone"));
        assert_eq!(
            &standards.standards(&old.id).await.unwrap().base,
            Standards::base()
        );
        storage.close().await.unwrap();
    }
}
