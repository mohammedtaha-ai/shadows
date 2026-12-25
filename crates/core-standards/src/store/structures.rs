//! The library of structures and each project's choice, over the shared storage handle.

use super::{StandardsStore, exceptions};
use crate::shipped::Shipped;
use crate::{
    BaseStandards, EffectiveStandards, NewerVersion, OfferedStructure, Standards,
    StandardsAdditionsVersion, StandardsPin, Structure, StructureChoice, StructureContent,
    StructureEntry, StructureName, StructureUser, StructureVersion, StructureVersionNote,
};
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_projects::{Project, ProjectId, Projects};
use sqlx::SqliteConnection;
use std::collections::BTreeMap;

const CHOSEN: &str = "ProjectStructure";

impl StandardsStore {
    /// Writes each shipped version that is newer than what the table holds. `projects` are the
    /// live ones: when a newer default arrives, those that chose nothing are kept on the version
    /// they were using, because a new version changes no project.
    pub(crate) async fn ship(
        &self,
        shipped: &'static [Shipped],
        projects: Vec<ProjectId>,
    ) -> Result<(), StorageError> {
        let now = Storage::now();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    for structure in shipped {
                        let held = newest(conn, &structure.id).await?;
                        if held.is_some_and(|held| held >= structure.content.version) {
                            continue;
                        }
                        if let Some(held) = held
                            && structure.id == Standards::DEFAULT
                        {
                            for project in &projects {
                                sqlx::query(
                                    "INSERT INTO project_structure
                                     (project_id,structure_id,number,updated_at)
                                     VALUES (?,?,?,?) ON CONFLICT(project_id) DO NOTHING",
                                )
                                .bind(project.as_str())
                                .bind(&structure.id)
                                .bind(held)
                                .bind(&now)
                                .execute(&mut *conn)
                                .await?;
                            }
                        }
                        write(conn, structure, &now).await?;
                    }
                    Ok(())
                })
            })
            .await
    }

    pub(crate) async fn choose(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
        version: &StructureVersion,
    ) -> Result<(), StorageError> {
        let (ctx, project, version, now) = (
            ctx.clone(),
            project.clone(),
            version.clone(),
            Storage::now(),
        );
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    let replayed =
                        CommandContext::classify(conn, &ctx, "Project", project.as_str()).await?;
                    if replayed.is_some() {
                        return Ok(());
                    }
                    Projects::require_live_in(conn, &project).await?;
                    if held(conn, &version).await?.is_none() {
                        return Err(StorageError::NotFound("structure version"));
                    }
                    sqlx::query(
                        "INSERT INTO project_structure (project_id,structure_id,number,updated_at)
                         VALUES (?,?,?,?) ON CONFLICT(project_id) DO UPDATE SET
                         structure_id=excluded.structure_id, number=excluded.number,
                         updated_at=excluded.updated_at",
                    )
                    .bind(project.as_str())
                    .bind(&version.id)
                    .bind(version.number)
                    .bind(&now)
                    .execute(&mut *conn)
                    .await?;
                    // The event every reader of the project's standards already follows.
                    let event =
                        JournalEntry::new("ProjectStandardsSaved", Actor::user(&ctx.principal_id))
                            .with_project(project.as_str())
                            .with_payload(serde_json::json!({
                                "structure": {"id": version.id, "number": version.number}
                            }));
                    JournalEntry::append_event(conn, event, &now).await?;
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Project",
                        project.as_str(),
                        CHOSEN,
                        &version.id,
                        &now,
                    )
                    .await
                })
            })
            .await
    }

    /// The library, the default structure first, then by name. `projects` are the live ones.
    pub(crate) async fn library(
        &self,
        projects: &[Project],
    ) -> Result<Vec<StructureEntry>, StorageError> {
        let mut tx = self.storage.reader().begin().await?;
        let rows: Vec<(String, String, String, i64, String)> = sqlx::query_as(
            "SELECT s.id, s.name, s.about, v.number, v.content_json
               FROM structure s JOIN structure_version v ON v.structure_id = s.id
              WHERE v.number = (SELECT MAX(number) FROM structure_version WHERE structure_id = s.id)
              ORDER BY s.id = ? DESC, s.name, s.id",
        )
        .bind(Standards::DEFAULT)
        .fetch_all(&mut *tx)
        .await?;
        let chosen: Vec<(String, String, i64)> =
            sqlx::query_as("SELECT project_id, structure_id, number FROM project_structure")
                .fetch_all(&mut *tx)
                .await?;
        tx.commit().await?;
        let chosen: BTreeMap<_, _> = chosen
            .into_iter()
            .map(|(project, id, number)| (project, (id, number)))
            .collect();
        rows.into_iter()
            .map(|(id, name, about, latest, content)| {
                let content: StructureContent = serde_json::from_str(&content)?;
                let used_by = projects
                    .iter()
                    .filter_map(|project| {
                        let number = match chosen.get(project.id.as_str()) {
                            Some((structure, number)) => (*structure == id).then_some(*number),
                            None => (id == Standards::DEFAULT).then_some(latest),
                        };
                        Some(StructureUser {
                            project_id: project.id.clone(),
                            name: project.name.clone(),
                            number: number?,
                        })
                    })
                    .collect();
                Ok(StructureEntry {
                    parts: content.parts.len(),
                    layers: content.parts.iter().map(|part| part.layers.len()).sum(),
                    id,
                    name,
                    about,
                    latest,
                    used_by,
                })
            })
            .collect()
    }

    /// One structure at `number`, or at its newest version.
    pub(crate) async fn structure(
        &self,
        id: &str,
        number: Option<i64>,
    ) -> Result<Structure, StorageError> {
        let mut tx = self.storage.reader().begin().await?;
        let (name, about): (String, String) =
            sqlx::query_as("SELECT name, about FROM structure WHERE id = ?")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(StorageError::NotFound("structure"))?;
        let versions: Vec<(i64, String, String)> = sqlx::query_as(
            "SELECT number, note, created_at FROM structure_version
              WHERE structure_id = ? ORDER BY number DESC",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        let number = number
            .or_else(|| versions.first().map(|version| version.0))
            .ok_or(StorageError::NotFound("structure version"))?;
        let version = StructureVersion {
            id: id.into(),
            number,
        };
        let (_, content) = held(&mut tx, &version)
            .await?
            .ok_or(StorageError::NotFound("structure version"))?;
        tx.commit().await?;
        Ok(Structure {
            id: version.id,
            name,
            about,
            versions: versions
                .into_iter()
                .map(|(number, note, created_at)| StructureVersionNote {
                    number,
                    note,
                    created_at,
                })
                .collect(),
            number,
            content,
        })
    }
}

impl Standards {
    /// What the project is held to now, in the caller's snapshot.
    pub async fn effective_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<EffectiveStandards, StorageError> {
        let additions = Self::current_in(conn, project).await?;
        let version = used(conn, project).await?;
        let mut standards = effective(conn, version, additions).await?;
        standards.exceptions = exceptions::holding(conn, project, &standards).await?;
        Ok(standards)
    }

    /// What a turn recorded it was held to. A turn that recorded no version, from before
    /// Shadows kept it, is held to what the project uses now.
    pub async fn recorded_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        pin: &StandardsPin,
    ) -> Result<EffectiveStandards, StorageError> {
        let version = match &pin.version {
            Some(version) => version.clone(),
            None => used(conn, project).await?,
        };
        let additions = match &pin.additions {
            Some(id) => Some(Self::load_version_in(conn, project, id).await?),
            None => None,
        };
        let mut standards = effective(conn, version, additions).await?;
        standards.exceptions = exceptions::recorded(conn, project, &pin.exceptions).await?;
        Ok(standards)
    }

    /// The structure the project uses, and what a newer version of it would change.
    pub async fn choice_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<StructureChoice, StorageError> {
        Projects::require_live_in(conn, project).await?;
        let version = used(conn, project).await?;
        let latest = StructureVersion {
            id: version.id.clone(),
            number: latest(conn, &version.id).await?.max(version.number),
        };
        let now = effective(conn, version, None).await?;
        let newer = if latest.number > now.base.version {
            let newest = effective(conn, latest.clone(), None).await?.base;
            Some(NewerVersion {
                number: latest.number,
                changes: now.base.changes_to(&newest),
            })
        } else {
            None
        };
        Ok(StructureChoice {
            structure: now.structure,
            number: now.base.version,
            latest: latest.number,
            newer,
        })
    }
}

impl Standards {
    /// Every structure of the library at its newest version, as the project would be held to it
    /// with its own additions on top. The default first, then by name.
    pub async fn offered_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Vec<OfferedStructure>, StorageError> {
        Projects::require_live_in(conn, project).await?;
        let additions = Self::current_in(conn, project).await?;
        let rows: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT s.id, s.about, MAX(v.number)
               FROM structure s JOIN structure_version v ON v.structure_id = s.id
              GROUP BY s.id ORDER BY s.id = ? DESC, s.name, s.id",
        )
        .bind(Self::DEFAULT)
        .fetch_all(&mut *conn)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for (id, about, number) in rows {
            let version = StructureVersion { id, number };
            let standards = effective(conn, version, additions.clone()).await?;
            out.push(OfferedStructure { about, standards });
        }
        Ok(out)
    }
}

/// The structure the project uses, without what the person put on top of it.
pub(super) async fn alone_in(
    conn: &mut SqliteConnection,
    project: &ProjectId,
) -> Result<EffectiveStandards, StorageError> {
    let version = used(conn, project).await?;
    effective(conn, version, None).await
}

/// The version the project chose, or the newest of the default structure.
async fn used(
    conn: &mut SqliteConnection,
    project: &ProjectId,
) -> Result<StructureVersion, StorageError> {
    let chosen: Option<(String, i64)> =
        sqlx::query_as("SELECT structure_id, number FROM project_structure WHERE project_id = ?")
            .bind(project.as_str())
            .fetch_optional(&mut *conn)
            .await?;
    Ok(match chosen {
        Some((id, number)) => StructureVersion { id, number },
        None => StructureVersion {
            id: Standards::DEFAULT.into(),
            number: latest(conn, Standards::DEFAULT).await?,
        },
    })
}

async fn effective(
    conn: &mut SqliteConnection,
    version: StructureVersion,
    additions: Option<StandardsAdditionsVersion>,
) -> Result<EffectiveStandards, StorageError> {
    let (name, content) = match held(conn, &version).await? {
        Some(found) => found,
        // Before the library kept versions the program's own text was the only one, under
        // whichever number a turn recorded; a database no start has written to is the same.
        None => {
            let shipped = Standards::shipped_as(&version.id)
                .ok_or(StorageError::NotFound("structure version"))?;
            (shipped.name.clone(), shipped.contents())
        }
    };
    Ok(EffectiveStandards {
        structure: StructureName {
            id: version.id,
            name,
        },
        base: BaseStandards {
            version: version.number,
            parts: content.parts,
            rules: content.rules,
        },
        additions,
        exceptions: Vec::new(),
    })
}

/// The newest number the table holds, or the shipped one where nothing was written yet.
async fn latest(conn: &mut SqliteConnection, id: &str) -> Result<i64, StorageError> {
    match newest(conn, id).await? {
        Some(number) => Ok(number),
        None => Standards::shipped_as(id)
            .map(|shipped| shipped.content.version)
            .ok_or(StorageError::NotFound("structure")),
    }
}

async fn newest(conn: &mut SqliteConnection, id: &str) -> Result<Option<i64>, StorageError> {
    Ok(
        sqlx::query_scalar("SELECT MAX(number) FROM structure_version WHERE structure_id = ?")
            .bind(id)
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// The structure's name and the content of `version`, when the table holds it.
async fn held(
    conn: &mut SqliteConnection,
    version: &StructureVersion,
) -> Result<Option<(String, StructureContent)>, StorageError> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT s.name, v.content_json FROM structure_version v
           JOIN structure s ON s.id = v.structure_id
          WHERE v.structure_id = ? AND v.number = ?",
    )
    .bind(&version.id)
    .bind(version.number)
    .fetch_optional(&mut *conn)
    .await?;
    row.map(|(name, content)| Ok((name, serde_json::from_str(&content)?)))
        .transpose()
}

async fn write(conn: &mut Tx, structure: &Shipped, now: &str) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO structure (id,name,about) VALUES (?,?,?)
         ON CONFLICT(id) DO UPDATE SET name=excluded.name, about=excluded.about",
    )
    .bind(&structure.id)
    .bind(&structure.name)
    .bind(&structure.about)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "INSERT INTO structure_version (structure_id,number,note,content_json,created_at)
         VALUES (?,?,?,?,?)",
    )
    .bind(&structure.id)
    .bind(structure.content.version)
    .bind(&structure.note)
    .bind(serde_json::to_string(&structure.contents())?)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    Ok(())
}
