//! Transactional extension library metadata and per-agent and per-project enablement.
use crate::mcp::PreparedMcp;
mod add_ons;
mod native_access;
mod native_changes;
mod trials;
use crate::model::Holder;
use crate::{
    AgentExtensions, AgentItem, AgentMcpItem, ExtensionKind, ExtensionLibrary, Extensions,
    ExtensionsError, Item, McpItem, McpTransport, ToolRule, ToolRuleEntry,
};
use core_agents::Agents;
use core_db::{CommandContext, Storage, StorageError};
use core_projects::Projects;
use sqlx::{Row, SqliteConnection};
use std::path::PathBuf;
use std::sync::Arc;
pub(super) use trials::TrialResult;

/// The scope replays of library commands are classified under.
const COMMAND_SCOPE: (&str, &str) = ("Profiles", "aylul");

fn item(row: &sqlx::sqlite::SqliteRow) -> Item {
    Item {
        id: row.get("id"),
        name: row.get("name"),
        description: row.get("description"),
        bundled: row.get("bundled"),
    }
}

/// The service's SQL, over the shared storage handle.
pub(super) struct ExtensionsStore {
    storage: Arc<Storage>,
}

impl ExtensionsStore {
    pub(super) async fn bundled_present_or_declined(
        &self,
        kind: ExtensionKind,
        name: &str,
    ) -> Result<bool, ExtensionsError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM aylul_extension WHERE kind=? AND name=?)
             OR EXISTS(SELECT 1 FROM aylul_extension_declined WHERE kind=? AND name=?)",
        )
        .bind(kind.as_str())
        .bind(name)
        .bind(kind.as_str())
        .bind(name)
        .fetch_one(self.storage.reader())
        .await?)
    }

    pub(super) fn new(storage: Arc<Storage>) -> Self {
        Self { storage }
    }

    pub(super) async fn library(&self) -> Result<ExtensionLibrary, ExtensionsError> {
        let rows = sqlx::query("SELECT * FROM aylul_extension ORDER BY name,id")
            .fetch_all(self.storage.reader())
            .await?;
        let mut out = ExtensionLibrary::default();
        for row in rows {
            if row.get::<String, _>("kind") == "plugin" {
                out.plugins.push(item(&row));
            } else {
                out.skills.push(item(&row));
            }
        }
        let rows = sqlx::query("SELECT * FROM aylul_mcp_server ORDER BY name,id")
            .fetch_all(self.storage.reader())
            .await?;
        for row in rows {
            out.mcp.push(mcp_item(&row)?);
        }
        Ok(out)
    }
    /// A live holder in the caller's snapshot; an unknown or removed one is `NotFound`.
    async fn require_holder_in(
        conn: &mut SqliteConnection,
        holder: &Holder,
    ) -> Result<(), ExtensionsError> {
        match holder {
            Holder::Agent(slug) => Ok(Agents::require_live_in(conn, slug).await?),
            Holder::Project(project) | Holder::CodexDesigner(project) => {
                match Projects::require_live_in(conn, project).await {
                    Ok(()) => Ok(()),
                    Err(StorageError::NotFound(_)) => Err(ExtensionsError::NotFound),
                    Err(error) => Err(error.into()),
                }
            }
        }
    }

    pub(super) async fn require_holder(&self, holder: &Holder) -> Result<(), ExtensionsError> {
        let mut conn = self.storage.reader().acquire().await?;
        Self::require_holder_in(&mut conn, holder).await
    }

    pub(super) async fn holder_library(
        &self,
        holder: &Holder,
    ) -> Result<AgentExtensions, ExtensionsError> {
        let mut conn = self.storage.reader().acquire().await?;
        Self::require_holder_in(&mut conn, holder).await?;
        let rows = match holder {
            Holder::Agent(slug) => sqlx::query(
                "SELECT e.*,COALESCE(a.enabled,0) AS enabled FROM aylul_extension e
        LEFT JOIN aylul_agent_extension a ON a.extension_id=e.id AND a.agent_slug=?
        ORDER BY e.name,e.id",
            )
            .bind(slug.as_str()),
            Holder::Project(project) => sqlx::query(
                "SELECT e.*,COALESCE(p.enabled,0) AS enabled FROM aylul_extension e
         LEFT JOIN project_extension p ON p.extension_id=e.id AND p.project_id=?
         ORDER BY e.name,e.id",
            )
            .bind(project.as_str()),
            Holder::CodexDesigner(project) => sqlx::query(
                "SELECT e.*,COALESCE(d.enabled,0) AS enabled FROM aylul_extension e
         LEFT JOIN codex_designer_extension d ON d.extension_id=e.id AND d.project_id=?
         ORDER BY e.name,e.id",
            )
            .bind(project.as_str()),
        }
        .fetch_all(&mut *conn)
        .await?;
        let mut out = AgentExtensions::default();
        for row in rows {
            let v = AgentItem {
                item: item(&row),
                enabled: row.get("enabled"),
                transport: None,
            };
            if row.get::<String, _>("kind") == "plugin" {
                // A plugin runs its own hooks, so none is offered to a Planner.
                if !matches!(holder, Holder::Project(_)) {
                    out.plugins.push(v);
                }
            } else {
                out.skills.push(v);
            }
        }
        let rows = match holder {
            Holder::Agent(slug) => sqlx::query(
                "SELECT e.*,COALESCE(a.enabled,0) AS enabled FROM aylul_mcp_server e
             LEFT JOIN aylul_agent_mcp a ON a.mcp_id=e.id AND a.agent_slug=? ORDER BY e.name,e.id",
            )
            .bind(slug.as_str()),
            Holder::Project(project) => sqlx::query(
                "SELECT e.*,COALESCE(p.enabled,0) AS enabled FROM aylul_mcp_server e
             LEFT JOIN project_mcp p ON p.mcp_id=e.id AND p.project_id=? ORDER BY e.name,e.id",
            )
            .bind(project.as_str()),
            Holder::CodexDesigner(project) => sqlx::query(
                "SELECT e.*,COALESCE(d.enabled,0) AS enabled FROM aylul_mcp_server e
             LEFT JOIN codex_designer_mcp d ON d.mcp_id=e.id AND d.project_id=?
             ORDER BY e.name,e.id",
            )
            .bind(project.as_str()),
        }
        .fetch_all(&mut *conn)
        .await?;
        for row in rows {
            out.mcp.push(AgentMcpItem {
                item: mcp_item(&row)?,
                enabled: row.get("enabled"),
            });
        }
        Ok(out)
    }
    async fn record(
        conn: &mut SqliteConnection,
        c: &CommandContext,
        out: &str,
    ) -> Result<(), StorageError> {
        let (scope, key) = COMMAND_SCOPE;
        CommandContext::record_command(conn, c, scope, key, "Extension", out, &Storage::now()).await
    }
    pub(super) async fn add(
        &self,
        c: CommandContext,
        kind: ExtensionKind,
        source: PathBuf,
        library: PathBuf,
        bundled: bool,
    ) -> Result<Item, ExtensionsError> {
        // A replay answers before anything is copied, so a removed source still replays.
        {
            let mut read = self
                .storage
                .reader()
                .acquire()
                .await
                .map_err(StorageError::from)?;
            if let Some(out) =
                CommandContext::classify(&mut read, &c, COMMAND_SCOPE.0, COMMAND_SCOPE.1).await?
            {
                return Ok(serde_json::from_str(&out)?);
            }
        }
        // The copy runs before the writer is taken, so other writes go on meanwhile; only
        // the short metadata write below holds it.
        let id = uuid::Uuid::new_v4().to_string();
        let destination = library.join(&id);
        let (mut item, digest) =
            tokio::task::spawn_blocking(move || Extensions::publish(&source, &library, kind, &id))
                .await
                .map_err(|_| StorageError::Unavailable("extension copy".into()))??;
        item.bundled = bundled;
        let row = item.clone();
        let result = self
            .storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if let Some(out) =
                        CommandContext::classify(conn, &c, COMMAND_SCOPE.0, COMMAND_SCOPE.1).await?
                    {
                        return Ok((serde_json::from_str(&out)?, false));
                    }
                    let exists: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM aylul_extension
            WHERE kind=? AND name=?)",
                    )
                    .bind(kind.as_str())
                    .bind(&row.name)
                    .fetch_one(&mut *conn)
                    .await?;
                    if exists {
                        return Err(ExtensionsError::NameConflict);
                    }
                    sqlx::query(
                        "INSERT INTO aylul_extension
                         (id,kind,name,description,digest,created_at,bundled)
                         VALUES (?,?,?,?,?,?,?)",
                    )
                    .bind(&row.id)
                    .bind(kind.as_str())
                    .bind(&row.name)
                    .bind(&row.description)
                    .bind(digest)
                    .bind(Storage::now())
                    .bind(bundled)
                    .execute(&mut *conn)
                    .await?;
                    Self::record(conn, &c, &serde_json::to_string(&row)?).await?;
                    Ok((row, true))
                })
            })
            .await;
        match result {
            Ok((stored, true)) => Ok(stored),
            // Another import of the same command won while this one copied: keep its item.
            Ok((stored, false)) => {
                let _ = std::fs::remove_dir_all(&destination);
                Ok(stored)
            }
            Err(error) => {
                let _ = std::fs::remove_dir_all(&destination);
                Err(error)
            }
        }
    }
    pub(super) async fn remove(
        &self,
        c: CommandContext,
        kind: ExtensionKind,
        id: &str,
        secrets: Arc<core_secrets::Secrets>,
    ) -> Result<(), ExtensionsError> {
        let id = id.to_owned();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if CommandContext::classify(conn, &c, COMMAND_SCOPE.0, COMMAND_SCOPE.1)
                        .await?
                        .is_some()
                    {
                        return Ok(());
                    }
                    if kind == ExtensionKind::Mcp {
                        let deleted = sqlx::query("DELETE FROM aylul_mcp_server WHERE id=?")
                            .bind(&id)
                            .execute(&mut *conn)
                            .await?
                            .rows_affected();
                        if deleted == 0 {
                            return Err(ExtensionsError::NotFound);
                        }
                        secrets
                            .remove_scope_in(conn, &core_secrets::Secrets::mcp_scope(&id))
                            .await?;
                        return Ok(Self::record(conn, &c, "deleted").await?);
                    }
                    let exists: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM aylul_extension
            WHERE id=? AND kind=?)",
                    )
                    .bind(&id)
                    .bind(kind.as_str())
                    .fetch_one(&mut *conn)
                    .await?;
                    if !exists {
                        return Err(ExtensionsError::NotFound);
                    }
                    sqlx::query(
                        "INSERT OR IGNORE INTO aylul_extension_declined(kind,name,declined_at)
                         SELECT kind,name,? FROM aylul_extension WHERE id=? AND bundled=1",
                    )
                    .bind(Storage::now())
                    .bind(&id)
                    .execute(&mut *conn)
                    .await?;
                    sqlx::query("DELETE FROM aylul_agent_extension WHERE extension_id=?")
                        .bind(&id)
                        .execute(&mut *conn)
                        .await?;
                    sqlx::query("DELETE FROM aylul_extension WHERE id=?")
                        .bind(&id)
                        .execute(&mut *conn)
                        .await?;
                    Ok(Self::record(conn, &c, "deleted").await?)
                })
            })
            .await
    }
    pub(super) async fn toggle(
        &self,
        c: CommandContext,
        holder: &Holder,
        kind: ExtensionKind,
        id: &str,
        enabled: bool,
    ) -> Result<AgentItem, ExtensionsError> {
        let (holder, id) = (holder.clone(), id.to_owned());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if let Some(out) =
                        CommandContext::classify(conn, &c, COMMAND_SCOPE.0, COMMAND_SCOPE.1).await?
                    {
                        return Ok(serde_json::from_str(&out)?);
                    }
                    Self::require_holder_in(conn, &holder).await?;
                    if kind == ExtensionKind::Mcp {
                        let row = sqlx::query("SELECT * FROM aylul_mcp_server WHERE id=?")
                            .bind(&id)
                            .fetch_optional(&mut *conn)
                            .await?
                            .ok_or(ExtensionsError::NotFound)?;
                        match &holder {
                            Holder::Agent(slug) => sqlx::query(
                                "INSERT INTO aylul_agent_mcp(agent_slug,mcp_id,enabled)
                             VALUES (?,?,?)
                             ON CONFLICT(agent_slug,mcp_id)
                             DO UPDATE SET enabled=excluded.enabled",
                            )
                            .bind(slug.as_str()),
                            Holder::Project(project) => sqlx::query(
                                "INSERT INTO project_mcp(project_id,mcp_id,enabled) VALUES (?,?,?)
                             ON CONFLICT(project_id,mcp_id) DO UPDATE SET enabled=excluded.enabled",
                            )
                            .bind(project.as_str()),
                            Holder::CodexDesigner(project) => sqlx::query(
                                "INSERT INTO codex_designer_mcp(project_id,mcp_id,enabled)
                                 VALUES (?,?,?) ON CONFLICT(project_id,mcp_id)
                                 DO UPDATE SET enabled=excluded.enabled",
                            )
                            .bind(project.as_str()),
                        }
                        .bind(&id)
                        .bind(enabled)
                        .execute(&mut *conn)
                        .await?;
                        let mcp = mcp_item(&row)?;
                        let out = AgentItem {
                            item: Item {
                                id: mcp.id,
                                name: mcp.name,
                                description: mcp.description,
                                bundled: false,
                            },
                            enabled,
                            transport: Some(mcp.transport),
                        };
                        Self::record(conn, &c, &serde_json::to_string(&out)?).await?;
                        return Ok(out);
                    }
                    let row = sqlx::query("SELECT * FROM aylul_extension WHERE id=? AND kind=?")
                        .bind(&id)
                        .bind(kind.as_str())
                        .fetch_optional(&mut *conn)
                        .await?
                        .ok_or(ExtensionsError::NotFound)?;
                    match &holder {
                        Holder::Agent(slug) => sqlx::query(
                            "INSERT INTO aylul_agent_extension(agent_slug,extension_id,enabled)
            VALUES (?,?,?) ON CONFLICT(agent_slug,extension_id)
            DO UPDATE SET enabled=excluded.enabled",
                        )
                        .bind(slug.as_str()),
                        Holder::Project(project) => sqlx::query(
                            "INSERT INTO project_extension(project_id,extension_id,enabled)
            VALUES (?,?,?) ON CONFLICT(project_id,extension_id)
            DO UPDATE SET enabled=excluded.enabled",
                        )
                        .bind(project.as_str()),
                        Holder::CodexDesigner(project) => sqlx::query(
                            "INSERT INTO codex_designer_extension(project_id,extension_id,enabled)
                             VALUES (?,?,?) ON CONFLICT(project_id,extension_id)
                             DO UPDATE SET enabled=excluded.enabled",
                        )
                        .bind(project.as_str()),
                    }
                    .bind(&id)
                    .bind(enabled)
                    .execute(&mut *conn)
                    .await?;
                    let out = AgentItem {
                        item: item(&row),
                        enabled,
                        transport: None,
                    };
                    Self::record(conn, &c, &serde_json::to_string(&out)?).await?;
                    Ok(out)
                })
            })
            .await
    }

    pub(super) async fn remove_agent_in(
        conn: &mut SqliteConnection,
        slug: &str,
    ) -> Result<(), ExtensionsError> {
        sqlx::query("DELETE FROM aylul_agent_mcp_tool_rule WHERE agent_slug=?")
            .bind(slug)
            .execute(&mut *conn)
            .await?;
        sqlx::query("DELETE FROM aylul_agent_extension WHERE agent_slug=?")
            .bind(slug)
            .execute(&mut *conn)
            .await?;
        sqlx::query("DELETE FROM aylul_agent_mcp WHERE agent_slug=?")
            .bind(slug)
            .execute(conn)
            .await?;
        Ok(())
    }
}

impl ExtensionsStore {
    pub(super) async fn tool_rules(
        &self,
        slug: &str,
        id: &str,
    ) -> Result<Vec<ToolRuleEntry>, ExtensionsError> {
        let mut conn = self.storage.reader().acquire().await?;
        Agents::require_live_in(&mut conn, slug).await?;
        Self::require_mcp_in(&mut conn, id).await?;
        let rows = sqlx::query(
            "SELECT tool,rule FROM aylul_agent_mcp_tool_rule
             WHERE agent_slug=? AND mcp_id=? ORDER BY tool",
        )
        .bind(slug)
        .bind(id)
        .fetch_all(&mut *conn)
        .await?;
        rows.into_iter()
            .map(|row| {
                let rule = match row.get::<String, _>("rule").as_str() {
                    "allow" => ToolRule::Allow,
                    "deny" => ToolRule::Deny,
                    _ => return Err(ExtensionsError::Invalid("invalid stored tool rule".into())),
                };
                Ok(ToolRuleEntry {
                    tool: row.get("tool"),
                    rule,
                })
            })
            .collect()
    }

    async fn require_mcp_in(conn: &mut SqliteConnection, id: &str) -> Result<(), ExtensionsError> {
        sqlx::query("SELECT id FROM aylul_mcp_server WHERE id=?")
            .bind(id)
            .fetch_optional(conn)
            .await?
            .ok_or(ExtensionsError::NotFound)?;
        Ok(())
    }

    pub(super) async fn set_tool_rules(
        &self,
        c: CommandContext,
        slug: &str,
        id: &str,
        rules: Vec<ToolRuleEntry>,
    ) -> Result<Vec<ToolRuleEntry>, ExtensionsError> {
        let (slug, id) = (slug.to_owned(), id.to_owned());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if let Some(out) =
                        CommandContext::classify(conn, &c, COMMAND_SCOPE.0, COMMAND_SCOPE.1).await?
                    {
                        return Ok(serde_json::from_str(&out)?);
                    }
                    Agents::require_live_in(conn, &slug).await?;
                    Self::require_mcp_in(conn, &id).await?;
                    sqlx::query(
                        "DELETE FROM aylul_agent_mcp_tool_rule WHERE agent_slug=? AND mcp_id=?",
                    )
                    .bind(&slug)
                    .bind(&id)
                    .execute(&mut *conn)
                    .await?;
                    let rules: Vec<_> = rules
                        .into_iter()
                        .filter(|e| e.rule != ToolRule::Ask)
                        .collect();
                    for entry in &rules {
                        sqlx::query(
                            "INSERT INTO aylul_agent_mcp_tool_rule(agent_slug,mcp_id,tool,rule)
                     VALUES (?,?,?,?)",
                        )
                        .bind(&slug)
                        .bind(&id)
                        .bind(&entry.tool)
                        .bind(if entry.rule == ToolRule::Allow {
                            "allow"
                        } else {
                            "deny"
                        })
                        .execute(&mut *conn)
                        .await?;
                    }
                    Self::record(conn, &c, &serde_json::to_string(&rules)?).await?;
                    Ok(rules)
                })
            })
            .await
    }
}

fn mcp_item(row: &sqlx::sqlite::SqliteRow) -> Result<McpItem, ExtensionsError> {
    Ok(McpItem {
        id: row.get("id"),
        name: row.get("name"),
        description: row.get("description"),
        transport: serde_json::from_str(&row.get::<String, _>("config_json"))?,
    })
}

fn mcp_names(transport: &McpTransport) -> Vec<String> {
    match transport {
        McpTransport::Http { headers, .. } => headers,
        McpTransport::Stdio { env, .. } => env,
    }
    .iter()
    .map(|pair| pair.name.clone())
    .collect()
}

impl ExtensionsStore {
    pub(super) async fn save_mcp(
        &self,
        c: CommandContext,
        prepared: PreparedMcp,
        update: bool,
        secrets: Arc<core_secrets::Secrets>,
    ) -> Result<McpItem, ExtensionsError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if let Some(out) =
                        CommandContext::classify(conn, &c, COMMAND_SCOPE.0, COMMAND_SCOPE.1).await?
                    {
                        return Ok(serde_json::from_str(&out)?);
                    }
                    let item = prepared.item;
                    let previous = sqlx::query("SELECT * FROM aylul_mcp_server WHERE id=?")
                        .bind(&item.id)
                        .fetch_optional(&mut *conn)
                        .await?;
                    if update && previous.is_none() {
                        return Err(ExtensionsError::NotFound);
                    }
                    let old_names = match previous {
                        Some(row) => mcp_names(&mcp_item(&row)?.transport),
                        None => Vec::new(),
                    };
                    if prepared
                        .names_without_values
                        .iter()
                        .any(|name| !old_names.contains(name))
                    {
                        return Err(ExtensionsError::Invalid(
                            "a new MCP name needs a value".into(),
                        ));
                    }
                    let duplicate: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM aylul_mcp_server WHERE name=? AND id<>?)",
                    )
                    .bind(&item.name)
                    .bind(&item.id)
                    .fetch_one(&mut *conn)
                    .await?;
                    if duplicate {
                        return Err(ExtensionsError::NameConflict);
                    }
                    let config = serde_json::to_string(&item.transport)?;
                    if update {
                        sqlx::query(
                    "UPDATE aylul_mcp_server SET name=?,description=?,config_json=? WHERE id=?",
                )
                .bind(&item.name).bind(&item.description).bind(config).bind(&item.id)
                .execute(&mut *conn).await?;
                    } else {
                        sqlx::query(
                    "INSERT INTO aylul_mcp_server(id,name,description,config_json,created_at)
                     VALUES (?,?,?,?,?)",
                )
                .bind(&item.id).bind(&item.name).bind(&item.description).bind(config)
                .bind(Storage::now()).execute(&mut *conn).await?;
                    }
                    for write in prepared.writes {
                        if core_secrets::Secrets::replayed_write_in(conn, &write)
                            .await?
                            .is_none()
                        {
                            core_secrets::Secrets::put_in(conn, write).await?;
                        }
                    }
                    let new_names = mcp_names(&item.transport);
                    for old in old_names.into_iter().filter(|old| !new_names.contains(old)) {
                        let removal = secrets.mcp_value_removal(
                            format!("{}:remove:{old}", c.command_id),
                            &item.id,
                            &old,
                        )?;
                        if !core_secrets::Secrets::replayed_removal_in(conn, &removal).await? {
                            core_secrets::Secrets::remove_in(conn, removal).await?;
                        }
                    }
                    Self::record(conn, &c, &serde_json::to_string(&item)?).await?;
                    Ok(item)
                })
            })
            .await
    }
}
