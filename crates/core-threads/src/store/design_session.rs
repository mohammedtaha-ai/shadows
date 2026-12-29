//! Durable links from Planner offers to separate design conversations.

use core_db::{Actor, StorageError, Tx};
use core_projects::ProjectId;

use super::ThreadsStore;
use crate::model::CreatedTitle;
use crate::{DesignOfferId, DesignSessionOffer, OfferedScreen, PlanningThread, ThreadId, Threads};

impl Threads {
    /// The folder a design conversation builds in, made when it is missing. It is outside
    /// the project, so neither its watcher nor its git ever sees a design's dependencies.
    pub fn design_workspace(
        data_dir: &std::path::Path,
        project: &ProjectId,
        thread: &ThreadId,
    ) -> std::io::Result<std::path::PathBuf> {
        let folder = std::path::absolute(data_dir)?
            .join("projects")
            .join(project.as_str())
            .join("design")
            .join(thread.as_str());
        std::fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    pub async fn handoff_planner_in(
        tx: &mut Tx,
        p: &ProjectId,
        harness: &str,
        ts: &str,
    ) -> Result<ThreadId, StorageError> {
        ThreadsStore::insert_thread(
            tx,
            p,
            "Design review",
            CreatedTitle::Client,
            harness,
            Actor::user("local"),
            ts,
        )
        .await
    }
    pub async fn design_references_in(
        tx: &mut Tx,
        thread: &ThreadId,
        before: Option<&str>,
    ) -> Result<Vec<crate::ThreadEntry>, StorageError> {
        let rows: Vec<super::entry::EntryRow> = sqlx::query_as(
            "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                    created_at, operation_id, card_json, attachments_json
             FROM thread_entry WHERE thread_id=? AND kind='DesignHandoff'
             AND json_extract(card_json,'$.action')='reference'
             AND json_extract(card_json,'$.thread_id')=thread_id
             AND (? IS NULL OR created_at<?)
             ORDER BY ordinal",
        )
        .bind(thread.as_str())
        .bind(before)
        .bind(before)
        .fetch_all(tx)
        .await?;
        rows.into_iter().map(ThreadsStore::into_entry).collect()
    }
    pub async fn check_handoff_question_in(
        tx: &mut Tx,
        thread: &ThreadId,
        ask: &serde_json::Value,
    ) -> Result<(), StorageError> {
        let raw: String = sqlx::query_scalar(
            "SELECT card_json FROM thread_entry WHERE thread_id=? AND kind='DesignHandoff'
             AND json_extract(card_json,'$.thread_id')=thread_id
             AND json_extract(card_json,'$.ask.command_id')=? ORDER BY ordinal LIMIT 1",
        )
        .bind(thread.as_str())
        .bind(ask["command_id"].as_str())
        .fetch_optional(tx)
        .await?
        .ok_or(StorageError::NotFound("handoff"))?;
        let card: serde_json::Value = serde_json::from_str(&raw)?;
        if &card["ask"] != ask {
            return Err(StorageError::CommandConflict);
        }
        Ok(())
    }

    pub async fn create_designer_in(
        tx: &mut Tx,
        project: &ProjectId,
        title: &str,
        harness: &str,
        targets: &[crate::ScreenScope],
        now: &str,
    ) -> Result<PlanningThread, StorageError> {
        let id = ThreadsStore::insert_thread(
            tx,
            project,
            title,
            CreatedTitle::Client,
            harness,
            Actor::user("local"),
            now,
        )
        .await?;
        sqlx::query(
            "UPDATE planning_thread SET agent_role='ui_ux',scope_revision=1,design_targets=?
              WHERE id=?",
        )
        .bind(serde_json::to_string(targets)?)
        .bind(id.as_str())
        .execute(&mut *tx)
        .await?;
        Self::get_in(tx, &id).await
    }
    pub async fn recent_designer_messages_in(
        conn: &mut Tx,
        thread: &ThreadId,
    ) -> Result<Vec<crate::ThreadEntry>, StorageError> {
        let rows: Vec<super::entry::EntryRow> = sqlx::query_as(
            "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                    created_at, operation_id, card_json, attachments_json
             FROM thread_entry WHERE thread_id=? AND kind='DesignSessionMessage'
             ORDER BY ordinal DESC LIMIT 4",
        )
        .bind(thread.as_str())
        .fetch_all(conn)
        .await?;
        rows.into_iter()
            .rev()
            .map(ThreadsStore::into_entry)
            .collect()
    }

    /// [`Self::latest_messages_in`], in a read of its own.
    pub async fn latest_messages(
        &self,
        thread: &ThreadId,
        limit: u32,
    ) -> Result<Vec<crate::ThreadEntry>, crate::ThreadsError> {
        let mut read = self.store.storage.reader().begin().await?;
        Ok(Self::latest_messages_in(&mut read, thread, limit).await?)
    }

    /// The newest `limit` messages anyone wrote in the conversation or said on a call in it,
    /// oldest first.
    pub async fn latest_messages_in(
        conn: &mut Tx,
        thread: &ThreadId,
        limit: u32,
    ) -> Result<Vec<crate::ThreadEntry>, StorageError> {
        let rows: Vec<super::entry::EntryRow> = sqlx::query_as(
            "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                    created_at, operation_id, card_json, attachments_json
             FROM thread_entry WHERE thread_id=?
               AND kind IN ('DesignSessionMessage','UserMessage','AgentMessage','Spoken')
             ORDER BY ordinal DESC LIMIT ?",
        )
        .bind(thread.as_str())
        .bind(limit)
        .fetch_all(conn)
        .await?;
        rows.into_iter()
            .rev()
            .map(ThreadsStore::into_entry)
            .collect()
    }

    pub async fn designer_offer_in(
        conn: &mut Tx,
        thread: &ThreadId,
    ) -> Result<DesignSessionOffer, StorageError> {
        let offer: String = sqlx::query_scalar(
            "SELECT design_offer_id FROM planning_thread
             WHERE id=? AND removed_at IS NULL AND design_offer_id IS NOT NULL",
        )
        .bind(thread.as_str())
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(StorageError::NotFound("linked design conversation"))?;
        Self::design_offer_in(conn, &DesignOfferId::from_stored(offer)).await
    }

    pub async fn designer_entries_in(
        conn: &mut Tx,
        thread: &ThreadId,
        after: i64,
        limit: u32,
    ) -> Result<Vec<crate::ThreadEntry>, StorageError> {
        let rows: Vec<super::entry::EntryRow> = sqlx::query_as(
            "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                    created_at, operation_id, card_json, attachments_json
             FROM thread_entry WHERE thread_id=? AND ordinal>?
               AND kind IN ('DesignSessionMessage','UserMessage','AgentMessage')
             ORDER BY ordinal LIMIT ?",
        )
        .bind(thread.as_str())
        .bind(after)
        .bind(limit)
        .fetch_all(conn)
        .await?;
        rows.into_iter().map(ThreadsStore::into_entry).collect()
    }

    pub async fn designer_report_source_in(
        conn: &mut Tx,
        thread: &ThreadId,
        ordinal: i64,
    ) -> Result<crate::ThreadEntry, StorageError> {
        let row: super::entry::EntryRow = sqlx::query_as(
            "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                    created_at, operation_id, card_json, attachments_json
             FROM thread_entry WHERE thread_id=? AND ordinal=?
               AND kind IN ('UserMessage','AgentMessage','DesignSessionMessage')",
        )
        .bind(thread.as_str())
        .bind(ordinal)
        .fetch_optional(conn)
        .await?
        .ok_or(StorageError::NotFound("source entry"))?;
        ThreadsStore::into_entry(row)
    }

    pub async fn design_delivery_in(
        conn: &mut Tx,
        thread: &ThreadId,
        entry_id: &str,
    ) -> Result<crate::ThreadEntry, StorageError> {
        let row: super::entry::EntryRow = sqlx::query_as(
            "SELECT id, thread_id, ordinal, kind, author_kind, author_id, body, refs_json,
                    created_at, operation_id, card_json, attachments_json
             FROM thread_entry WHERE thread_id=? AND id=? AND kind='DesignSessionMessage'",
        )
        .bind(thread.as_str())
        .bind(entry_id)
        .fetch_optional(conn)
        .await?
        .ok_or(StorageError::NotFound("design conversation message"))?;
        ThreadsStore::into_entry(row)
    }

    pub async fn design_targets_in(
        conn: &mut Tx,
        thread: &ThreadId,
    ) -> Result<Vec<crate::ScreenScope>, StorageError> {
        let row = Self::get_in(conn, thread).await?;
        if row.design_origin.is_none() || row.removed_at.is_some() {
            return Err(StorageError::NotFound("designer"));
        }
        Ok(row.targets)
    }

    pub async fn is_designer_in(conn: &mut Tx, thread: &ThreadId) -> Result<bool, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT agent_role = 'ui_ux' FROM planning_thread WHERE id=?")
                .bind(thread.as_str())
                .fetch_optional(conn)
                .await?
                .unwrap_or(false),
        )
    }

    pub async fn design_offer_in(
        conn: &mut Tx,
        id: &DesignOfferId,
    ) -> Result<DesignSessionOffer, StorageError> {
        let (parent, screens): (String, String) = sqlx::query_as(
            "SELECT parent_thread_id, screens_json FROM design_session_offer WHERE id = ?",
        )
        .bind(id.as_str())
        .fetch_optional(conn)
        .await?
        .ok_or(StorageError::NotFound("design session offer"))?;
        Ok(DesignSessionOffer {
            offer_id: id.clone(),
            parent_thread_id: ThreadId::from_stored(parent),
            screens: serde_json::from_str(&screens)?,
        })
    }

    pub async fn record_design_offer_in(
        conn: &mut Tx,
        parent: &ThreadId,
        screens: Vec<OfferedScreen>,
    ) -> Result<DesignSessionOffer, StorageError> {
        let id = DesignOfferId::generate();
        sqlx::query(
            "INSERT INTO design_session_offer(id, parent_thread_id, screens_json) VALUES (?,?,?)",
        )
        .bind(id.as_str())
        .bind(parent.as_str())
        .bind(serde_json::to_string(&screens)?)
        .execute(conn)
        .await?;
        Ok(DesignSessionOffer {
            offer_id: id,
            parent_thread_id: parent.clone(),
            screens,
        })
    }

    pub async fn design_child_in(
        conn: &mut Tx,
        offer: &DesignOfferId,
    ) -> Result<Option<PlanningThread>, StorageError> {
        let child: Option<String> =
            sqlx::query_scalar("SELECT id FROM planning_thread WHERE design_offer_id = ?")
                .bind(offer.as_str())
                .fetch_optional(&mut *conn)
                .await?;
        match child {
            Some(id) => Ok(Some(
                ThreadsStore::load_thread(conn, &ThreadId::from_stored(id)).await?,
            )),
            None => Ok(None),
        }
    }

    pub async fn create_design_child_in(
        conn: &mut Tx,
        project: &ProjectId,
        offer: &DesignSessionOffer,
        harness: &str,
        ts: &str,
    ) -> Result<PlanningThread, StorageError> {
        let id = ThreadsStore::insert_thread(
            conn,
            project,
            "UI/UX design",
            CreatedTitle::Client,
            harness,
            Actor::user("local"),
            ts,
        )
        .await?;
        sqlx::query(
            "UPDATE planning_thread SET agent_role='ui_ux',scope_revision=1,
             design_offer_id=?,design_parent_thread_id=? WHERE id=?",
        )
        .bind(offer.offer_id.as_str())
        .bind(offer.parent_thread_id.as_str())
        .bind(id.as_str())
        .execute(&mut *conn)
        .await?;
        ThreadsStore::load_thread(conn, &id).await
    }
}

/// The most Screens one design conversation holds.
const TARGETS_MAX: usize = 32;

impl Threads {
    /// A Screen chosen without a task follows its latest revision, in every live design
    /// conversation and offer of the project; `None` drops a deleted Screen. Returns the
    /// changed conversations with their new scope revision.
    pub async fn follow_screen_in(
        tx: &mut Tx,
        project: &ProjectId,
        screen: &str,
        revision: Option<i64>,
    ) -> Result<Vec<(ThreadId, i64)>, StorageError> {
        let offers: Vec<(String, String)> = sqlx::query_as(
            "SELECT o.id,o.screens_json FROM design_session_offer o
               JOIN planning_thread t ON t.id=o.parent_thread_id
              WHERE t.project_id=? AND instr(o.screens_json,?)>0 ORDER BY o.id",
        )
        .bind(project.as_str())
        .bind(format!("\"{screen}\""))
        .fetch_all(&mut *tx)
        .await?;
        let mut changed = Vec::new();
        for (offer, json) in offers {
            let mut screens: Vec<OfferedScreen> = serde_json::from_str(&json)?;
            let before = screens.clone();
            screens.retain(|s| s.id != screen || s.task.is_some() || revision.is_some());
            for chosen in screens.iter_mut().filter(|s| s.id == screen) {
                if let (None, Some(revision)) = (&chosen.task, revision) {
                    chosen.revision = revision;
                }
            }
            if screens != before {
                changed.extend(Self::save_offer_in(tx, &offer, &screens).await?);
            }
        }
        let threads: Vec<(String, String)> = sqlx::query_as(
            "SELECT id,design_targets FROM planning_thread
              WHERE project_id=? AND agent_role='ui_ux' AND design_offer_id IS NULL
                AND removed_at IS NULL AND instr(design_targets,?)>0 ORDER BY id",
        )
        .bind(project.as_str())
        .bind(format!("\"{screen}\""))
        .fetch_all(&mut *tx)
        .await?;
        for (thread, json) in threads {
            let mut targets: Vec<crate::ScreenScope> = serde_json::from_str(&json)?;
            let before = targets.clone();
            targets.retain(|t| t.screen.id != screen || t.task.is_some() || revision.is_some());
            for target in targets.iter_mut().filter(|t| t.screen.id == screen) {
                if let (None, Some(revision)) = (&target.task, revision) {
                    target.screen.revision = revision;
                }
            }
            if targets != before {
                let id = ThreadId::from_stored(thread);
                let row = Self::set_design_targets_in(tx, &id, &targets).await?;
                changed.push((id, row.scope_revision.unwrap_or_default()));
            }
        }
        Ok(changed)
    }

    /// A Screen a designer wrote joins what it designs, up to the limit. Returns the new
    /// scope revision when the selection changed.
    pub async fn add_design_target_in(
        tx: &mut Tx,
        thread: &ThreadId,
        screen: crate::DesignScreenRef,
    ) -> Result<Option<i64>, StorageError> {
        let row = Self::get_in(tx, thread).await?;
        if row.targets.len() >= TARGETS_MAX || row.targets.iter().any(|t| t.screen.id == screen.id)
        {
            return Ok(None);
        }
        if let Some(offer) = &row.design_offer_id {
            let mut screens = Self::design_offer_in(tx, offer).await?.screens;
            screens.push(OfferedScreen {
                id: screen.id,
                revision: screen.revision,
                task: None,
                workflow_revision: None,
            });
            let changed = Self::save_offer_in(tx, offer.as_str(), &screens).await?;
            return Ok(changed.map(|(_, revision)| revision));
        }
        let mut targets = row.targets;
        targets.push(crate::ScreenScope { screen, task: None });
        targets.sort_by(|a, b| a.screen.id.cmp(&b.screen.id));
        Ok(Self::set_design_targets_in(tx, thread, &targets)
            .await?
            .scope_revision)
    }

    /// The offer's Screens are its conversation's selection, so that one's scope moves too.
    async fn save_offer_in(
        tx: &mut Tx,
        offer: &str,
        screens: &[OfferedScreen],
    ) -> Result<Option<(ThreadId, i64)>, StorageError> {
        sqlx::query("UPDATE design_session_offer SET screens_json=? WHERE id=?")
            .bind(serde_json::to_string(screens)?)
            .bind(offer)
            .execute(&mut *tx)
            .await?;
        let child: Option<(String, i64)> = sqlx::query_as(
            "UPDATE planning_thread SET scope_revision=scope_revision+1
              WHERE design_offer_id=? AND removed_at IS NULL RETURNING id,scope_revision",
        )
        .bind(offer)
        .fetch_optional(&mut *tx)
        .await?;
        Ok(child.map(|(id, revision)| (ThreadId::from_stored(id), revision)))
    }

    pub async fn set_design_targets_in(
        tx: &mut Tx,
        id: &ThreadId,
        targets: &[crate::ScreenScope],
    ) -> Result<PlanningThread, StorageError> {
        sqlx::query(
            "UPDATE planning_thread SET scope_revision=scope_revision+1,design_targets=?
              WHERE id=? AND removed_at IS NULL AND agent_role='ui_ux' AND design_offer_id IS NULL",
        )
        .bind(serde_json::to_string(targets)?)
        .bind(id.as_str())
        .execute(&mut *tx)
        .await?;
        Self::get_in(tx, id).await
    }
    pub async fn suggestion_in(
        tx: &mut Tx,
        thread: &ThreadId,
        id: &str,
    ) -> Result<serde_json::Value, StorageError> {
        let data: String = sqlx::query_scalar(
            "SELECT card_json FROM thread_entry
              WHERE id=? AND thread_id=? AND kind='DesignTargetSuggestion'
              AND NOT EXISTS(SELECT 1 FROM design_target_resolution WHERE entry_id=?)",
        )
        .bind(id)
        .bind(thread.as_str())
        .bind(id)
        .fetch_optional(tx)
        .await?
        .ok_or(StorageError::NotFound("pending suggestion"))?;
        Ok(serde_json::from_str(&data)?)
    }
    pub async fn resolve_suggestion_in(
        tx: &mut Tx,
        thread: &ThreadId,
        id: &str,
        status: &str,
        ts: &str,
    ) -> Result<(), StorageError> {
        Self::suggestion_in(tx, thread, id).await?;
        sqlx::query("INSERT INTO design_target_resolution(entry_id,status) VALUES (?,?)")
            .bind(id)
            .bind(status)
            .execute(&mut *tx)
            .await?;
        let row = Self::get_in(tx, thread).await?;
        core_db::JournalEntry::append_event(
            tx,
            core_db::JournalEntry::new("DesignTargetSuggestionResolved", Actor::user("local"))
                .with_thread(thread.as_str())
                .with_project(row.project_id.as_str())
                .with_payload(serde_json::json!({
                    "thread_id":thread,"project_id":row.project_id,
                    "entry_id":id,"status":status
                })),
            ts,
        )
        .await?;
        Ok(())
    }
}
