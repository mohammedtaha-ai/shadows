//! Snapshot reads of roadmap outcomes.
use super::DesignStore;
use crate::{Outcome, OutcomeDetails, OutcomeId, OutcomePage, PartId, ProjectId};
use core_db::StorageError;
use sqlx::{FromRow, SqliteConnection};
#[derive(FromRow)]
struct OutcomeRow {
    id: String,
    parent_id: Option<String>,
    revision: i64,
    ordinal: i64,
    content_json: String,
}
impl OutcomeRow {
    fn domain(self) -> Result<Outcome, StorageError> {
        Ok(Outcome {
            id: OutcomeId::from_stored(self.id),
            parent: self.parent_id.map(OutcomeId::from_stored),
            revision: self.revision,
            ordinal: self.ordinal,
            content: serde_json::from_str(&self.content_json)?,
        })
    }
}
impl OutcomesRows {
    pub(super) async fn load(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        id: &OutcomeId,
    ) -> Result<Outcome, StorageError> {
        sqlx::query_as::<_, OutcomeRow>(
            "SELECT id,parent_id,revision,ordinal,content_json FROM design_outcome \
         WHERE project_id=? AND id=?",
        )
        .bind(project.as_str())
        .bind(id.as_str())
        .fetch_optional(conn)
        .await?
        .ok_or(StorageError::NotFound("outcome"))?
        .domain()
    }
}

impl DesignStore {
    pub async fn design_outcomes(
        &self,
        project: &ProjectId,
        parent: Option<&OutcomeId>,
        after: Option<&OutcomeId>,
    ) -> Result<OutcomePage, StorageError> {
        let mut tx = self.storage.reader().begin().await?;
        let revision = super::parts::PartsRows::revision(&mut tx, project).await?;
        if let Some(id) = parent {
            OutcomesRows::load(&mut tx, project, id).await?;
        }
        let cursor = if let Some(id) = after {
            let item = OutcomesRows::load(&mut tx, project, id).await?;
            if item.parent.as_ref() != parent {
                return Err(StorageError::Constraint(format!(
                    "outcome cursor {id} is outside the requested parent"
                )));
            }
            Some(item)
        } else {
            None
        };
        let rows = sqlx::query_as::<_, OutcomeRow>(
            "SELECT id,parent_id,revision,ordinal,content_json FROM design_outcome \
             WHERE project_id=? AND parent_id IS ? \
             AND (? IS NULL OR (ordinal,id) > (?,?)) \
             ORDER BY ordinal,id LIMIT 51",
        )
        .bind(project.as_str())
        .bind(parent.map(OutcomeId::as_str))
        .bind(after.map(OutcomeId::as_str))
        .bind(cursor.as_ref().map(|p| p.ordinal))
        .bind(after.map(OutcomeId::as_str))
        .fetch_all(&mut *tx)
        .await?;
        let has_more = rows.len() > 50;
        let items = rows
            .into_iter()
            .take(50)
            .map(OutcomeRow::domain)
            .collect::<Result<Vec<_>, _>>()?;
        let next = if has_more {
            items.last().map(|o| o.id.clone())
        } else {
            None
        };
        Ok(OutcomePage {
            revision,
            items,
            next,
        })
    }
}

impl crate::Design {
    /// When each part, outcome and element of `project` first stood in its design, by id. A
    /// part and an outcome keep no time of their own: the journal tells which change added them.
    pub async fn added_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<std::collections::HashMap<String, String>, StorageError> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT named.value, MIN(e.created_at)
               FROM durable_event e, json_each(json_array(
                    json_extract(e.payload_json, '$.changed_parts'),
                    json_extract(e.payload_json, '$.changed_outcomes'))) AS list,
                    json_each(list.value) AS named
              WHERE e.project_id = ?1 AND e.kind = 'ProjectDesignChanged'
                AND list.value IS NOT NULL
              GROUP BY named.value
             UNION ALL
             SELECT element_id, MIN(created_at) FROM design_elements
              WHERE project_id = ?1 GROUP BY element_id",
        )
        .bind(project.as_str())
        .fetch_all(conn)
        .await?;
        Ok(rows.into_iter().collect())
    }

    /// Every outcome of `project` in roadmap order, each with the parts it names.
    pub async fn outcomes_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Vec<(Outcome, Vec<PartId>)>, StorageError> {
        let rows: Vec<OutcomeRow> = sqlx::query_as(
            "SELECT id,parent_id,revision,ordinal,content_json FROM design_outcome \
             WHERE project_id=? ORDER BY parent_id IS NOT NULL,ordinal,id",
        )
        .bind(project.as_str())
        .fetch_all(&mut *conn)
        .await?;
        let named: Vec<(String, String)> = sqlx::query_as(
            "SELECT outcome_id,part_id FROM design_outcome_part \
             WHERE project_id=? ORDER BY outcome_id,part_id",
        )
        .bind(project.as_str())
        .fetch_all(&mut *conn)
        .await?;
        let mut parts: std::collections::HashMap<String, Vec<PartId>> =
            std::collections::HashMap::new();
        for (outcome, part) in named {
            parts
                .entry(outcome)
                .or_default()
                .push(PartId::from_recorded(part));
        }
        rows.into_iter()
            .map(|row| {
                let named = parts.remove(&row.id).unwrap_or_default();
                Ok((row.domain()?, named))
            })
            .collect()
    }

    /// `id` must be an outcome of `project`: a plan serves no other.
    pub async fn require_outcome_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        id: &OutcomeId,
    ) -> Result<(), StorageError> {
        OutcomesRows::load(conn, project, id)
            .await
            .map(|_| ())
            .map_err(|error| match error {
                StorageError::NotFound(_) => StorageError::Constraint(format!(
                    "outcome {id} does not belong to project {project}"
                )),
                other => other,
            })
    }

    pub async fn design_outcome_in(
        tx: &mut SqliteConnection,
        project: &ProjectId,
        id: &OutcomeId,
    ) -> Result<OutcomeDetails, StorageError> {
        let revision = super::parts::PartsRows::revision(tx, project).await?;
        let outcome = OutcomesRows::load(tx, project, id).await?;
        let mut ancestors = Vec::new();
        let mut parent = outcome.parent.clone();
        while let Some(id) = parent {
            let node = OutcomesRows::load(tx, project, &id).await?;
            parent = node.parent.clone();
            ancestors.push(node);
        }
        ancestors.reverse();
        let parts: Vec<String> = sqlx::query_scalar(
            "SELECT part_id FROM design_outcome_part \
             WHERE project_id=? AND outcome_id=? ORDER BY part_id",
        )
        .bind(project.as_str())
        .bind(id.as_str())
        .fetch_all(&mut *tx)
        .await?;
        Ok(OutcomeDetails {
            revision,
            outcome,
            ancestors,
            parts: parts.into_iter().map(PartId::from_stored).collect(),
        })
    }
}

pub(crate) struct OutcomesRows;
