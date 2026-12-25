use crate::{Group, GroupId, Member, Message, MessageId, MessageKind, MessagesError};
use core_db::Tx;
use core_threads::ThreadId;
use std::collections::HashMap;

mod deliveries;
mod write;
pub(super) use deliveries::Delivery;
pub(super) use write::Draft;

pub(super) struct Store;

impl Store {
    pub(super) async fn insert_group(
        conn: &mut Tx,
        id: &GroupId,
        project: &str,
        name: &str,
        now: &str,
    ) -> Result<(), MessagesError> {
        sqlx::query(
            "INSERT INTO message_group (id, project_id, name, created_at) VALUES (?, ?, ?, ?)",
        )
        .bind(id.as_str())
        .bind(project)
        .bind(name)
        .bind(now)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub(super) async fn insert_member(
        conn: &mut Tx,
        id: &GroupId,
        slug: &str,
        name: &str,
        thread: &ThreadId,
    ) -> Result<(), MessagesError> {
        sqlx::query(
            "INSERT INTO message_group_member (group_id, slug, name, thread_id)
             VALUES (?, ?, ?, ?)",
        )
        .bind(id.as_str())
        .bind(slug)
        .bind(name)
        .bind(thread.as_str())
        .execute(conn)
        .await?;
        Ok(())
    }

    pub(super) async fn group(conn: &mut Tx, id: &GroupId) -> Result<Group, MessagesError> {
        let (name, created_at) =
            sqlx::query_as("SELECT name, created_at FROM message_group WHERE id = ?")
                .bind(id.as_str())
                .fetch_optional(&mut *conn)
                .await?
                .ok_or(MessagesError::NotFound)?;
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT slug, name, thread_id FROM message_group_member
             WHERE group_id = ? ORDER BY slug",
        )
        .bind(id.as_str())
        .fetch_all(&mut *conn)
        .await?;
        let members = rows
            .into_iter()
            .map(|(slug, name, thread)| Member {
                slug,
                name,
                thread_id: ThreadId::from_recorded(thread),
            })
            .collect();
        let call = Self::first_call(conn, id).await?;
        Ok(Group {
            id: id.clone(),
            name,
            members,
            needs_you: call.is_some(),
            needs_you_since: call.map(|call| call.created_at),
            created_at,
        })
    }

    /// The first message that calls the person and that they have written nothing after.
    async fn first_call(conn: &mut Tx, group: &GroupId) -> Result<Option<Message>, MessagesError> {
        let seq: Option<i64> = sqlx::query_scalar(
            "SELECT m.seq FROM message m
             WHERE m.group_id = ?1
               AND m.seq > COALESCE((
                 SELECT MAX(seq) FROM message
                 WHERE group_id = ?1 AND json_extract(speaker_json, '$.kind') = 'person'
               ), 0)
               AND EXISTS (
                 SELECT 1 FROM json_each(m.to_json) a
                 WHERE json_extract(a.value, '$.kind') = 'person'
               )
             ORDER BY m.seq LIMIT 1",
        )
        .bind(group.as_str())
        .fetch_optional(&mut *conn)
        .await?;
        let Some(seq) = seq else { return Ok(None) };
        let mut found = Self::messages_between(conn, group, seq - 1, seq, 1).await?;
        Ok(found.pop())
    }

    pub(super) async fn calls(conn: &mut Tx) -> Result<Vec<Message>, MessagesError> {
        let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM message_group ORDER BY id")
            .fetch_all(&mut *conn)
            .await?;
        let mut calls = Vec::new();
        for id in ids {
            calls.extend(Self::first_call(conn, &GroupId::from_stored(id)).await?);
        }
        Ok(calls)
    }

    pub(super) async fn groups(conn: &mut Tx) -> Result<Vec<Group>, MessagesError> {
        let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM message_group ORDER BY name, id")
            .fetch_all(&mut *conn)
            .await?;
        let mut groups = Vec::with_capacity(ids.len());
        for id in ids {
            groups.push(Self::group(conn, &GroupId::from_stored(id)).await?);
        }
        Ok(groups)
    }

    pub(super) async fn member_threads(
        conn: &mut Tx,
    ) -> Result<HashMap<ThreadId, GroupId>, MessagesError> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT thread_id, group_id FROM message_group_member ORDER BY thread_id",
        )
        .fetch_all(conn)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(thread, group)| (ThreadId::from_recorded(thread), GroupId::from_stored(group)))
            .collect())
    }

    pub(super) async fn messages(
        conn: &mut Tx,
        group: &GroupId,
        after: i64,
    ) -> Result<Vec<Message>, MessagesError> {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM message_group WHERE id = ?)")
                .bind(group.as_str())
                .fetch_one(&mut *conn)
                .await?;
        if !exists {
            return Err(MessagesError::NotFound);
        }
        Self::messages_between(conn, group, after, i64::MAX, -1).await
    }

    pub(super) async fn messages_between(
        conn: &mut Tx,
        group: &GroupId,
        after: i64,
        through: i64,
        limit: i64,
    ) -> Result<Vec<Message>, MessagesError> {
        type Row = (String, i64, String, String, String, String, String);
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT * FROM (
               SELECT id, seq, speaker_json, to_json, kind, body, created_at FROM message
               WHERE group_id = ? AND seq > ? AND seq <= ? ORDER BY seq DESC LIMIT ?
             ) ORDER BY seq",
        )
        .bind(group.as_str())
        .bind(after)
        .bind(through)
        .bind(limit)
        .fetch_all(conn)
        .await?;
        rows.into_iter()
            .map(|(id, seq, speaker, to, kind, body, created_at)| {
                Ok(Message {
                    id: MessageId::from_stored(id),
                    group_id: group.clone(),
                    seq,
                    speaker: serde_json::from_str(&speaker)?,
                    to: serde_json::from_str(&to)?,
                    kind: if kind == "chat" {
                        MessageKind::Chat
                    } else {
                        MessageKind::Notice
                    },
                    body,
                    created_at,
                })
            })
            .collect()
    }
}
