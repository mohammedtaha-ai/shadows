//! The pull requests of plans' branches, as each was last read.
use core_db::{Storage, Tx};

use super::RunsStore;
use super::places::{Place, branch_event_in};
use crate::RunsError;
use crate::model_branch::{PullComment, PullRequestRead};

#[derive(Debug, Clone)]
pub(crate) struct Pull {
    pub(crate) place_id: String,
    pub(crate) number: u32,
    pub(crate) pushed_sha: String,
    pub(crate) pushed_at: String,
    pub(crate) read: PullRequestRead,
    pub(crate) read_at: String,
    comments_until: Option<String>,
    /// Its branch is being merged.
    pub(crate) merging: bool,
    /// Something stopped it, and the person must look first.
    pub(crate) stopped: bool,
}

type Row = (
    String,
    u32,
    String,
    String,
    String,
    String,
    Option<String>,
    bool,
    bool,
);

const READ: &str = "SELECT r.place_id, r.number, r.pushed_sha, r.pushed_at, r.read_json, r.read_at,
        r.comments_until, p.state='merging', p.note IS NOT NULL
     FROM plan_pull_request r JOIN plan_place p ON p.id=r.place_id";

impl TryFrom<Row> for Pull {
    type Error = RunsError;

    fn try_from(row: Row) -> Result<Self, RunsError> {
        let (
            place_id,
            number,
            pushed_sha,
            pushed_at,
            read,
            read_at,
            comments_until,
            merging,
            stopped,
        ) = row;
        Ok(Self {
            place_id,
            number,
            pushed_sha,
            pushed_at,
            read: serde_json::from_str(&read)?,
            read_at,
            comments_until,
            merging,
            stopped,
        })
    }
}

impl Pull {
    fn is_sent(&self, comment: &PullComment) -> bool {
        (self.comments_until.as_deref()).is_some_and(|until| comment.at.as_str() <= until)
    }

    /// What was said since the last time comments went to an executor.
    pub(crate) fn unsent(&self) -> Vec<PullComment> {
        (self.read.comments.iter())
            .filter(|comment| !self.is_sent(comment))
            .cloned()
            .collect()
    }

    /// The last read, each comment saying whether it was sent.
    pub(crate) fn shown(self) -> PullRequestRead {
        let mut read = self.read.clone();
        for comment in &mut read.comments {
            comment.sent = self.is_sent(comment);
        }
        read
    }
}

impl RunsStore {
    pub(crate) async fn pull(&self, place: &str) -> Result<Option<Pull>, RunsError> {
        let sql = format!("{READ} WHERE r.place_id=?");
        let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(place)
            .fetch_optional(self.storage.reader())
            .await?;
        row.map(Pull::try_from).transpose()
    }

    /// Those of open branches, in the order they were read.
    pub(crate) async fn pulls_to_read(&self) -> Result<Vec<Pull>, RunsError> {
        let sql = format!("{READ} WHERE p.ended_at IS NULL ORDER BY r.read_at, r.place_id");
        let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .fetch_all(self.storage.reader())
            .await?;
        rows.into_iter().map(Pull::try_from).collect()
    }

    pub(crate) async fn insert_pull(
        &self,
        place: &Place,
        pushed: &str,
        read: &PullRequestRead,
    ) -> Result<(), RunsError> {
        let (place, pushed, read) = (place.clone(), pushed.to_string(), read.clone());
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO plan_pull_request
                           (place_id,number,url,pushed_sha,pushed_at,read_json,read_at)
                         VALUES (?1,?2,?3,?4,?5,?6,?5)",
                    )
                    .bind(&place.id)
                    .bind(read.number)
                    .bind(&read.url)
                    .bind(&pushed)
                    .bind(&ts)
                    .bind(serde_json::to_string(&read)?)
                    .execute(&mut *conn)
                    .await?;
                    Self::tell(conn, &place, &ts).await
                })
            })
            .await
    }

    async fn tell(conn: &mut Tx, place: &Place, at: &str) -> Result<(), RunsError> {
        branch_event_in(conn, &place.project_id, Some(&place.plan_id), at).await
    }

    /// The branch was pushed again: what was read of its checks is of the commit before.
    pub(crate) async fn pushed(&self, place: &Place, sha: &str) -> Result<(), RunsError> {
        let (place, sha, ts) = (place.clone(), sha.to_string(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE plan_pull_request SET pushed_sha=?1, pushed_at=?2, read_at=?2,
                           read_json=json_set(read_json,'$.checks_state','waiting',
                             '$.checks',json('[]'))
                         WHERE place_id=?3",
                    )
                    .bind(&sha)
                    .bind(&ts)
                    .bind(&place.id)
                    .execute(&mut *conn)
                    .await?;
                    Self::tell(conn, &place, &ts).await
                })
            })
            .await
    }

    /// Keeps what GitHub answered, and tells it only when it changed.
    pub(crate) async fn pull_read(
        &self,
        place: &Place,
        read: &PullRequestRead,
    ) -> Result<Place, RunsError> {
        let (id, read, ts) = (place.id.clone(), read.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let json = serde_json::to_string(&read)?;
                    let before: String = sqlx::query_scalar(
                        "SELECT read_json FROM plan_pull_request WHERE place_id=?",
                    )
                    .bind(&id)
                    .fetch_one(&mut *conn)
                    .await?;
                    sqlx::query(
                        "UPDATE plan_pull_request SET read_json=?, read_at=? WHERE place_id=?",
                    )
                    .bind(&json)
                    .bind(&ts)
                    .bind(&id)
                    .execute(&mut *conn)
                    .await?;
                    let place: Place = sqlx::query_as("SELECT * FROM plan_place WHERE id=?")
                        .bind(&id)
                        .fetch_one(&mut *conn)
                        .await?;
                    if serde_json::from_str::<PullRequestRead>(&before)? != read {
                        Self::tell(conn, &place, &ts).await?;
                    }
                    Ok(place)
                })
            })
            .await
    }

    pub(crate) async fn comments_sent(
        &self,
        place: &Place,
        until: Option<String>,
    ) -> Result<(), RunsError> {
        let (place, ts) = (place.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query("UPDATE plan_pull_request SET comments_until=? WHERE place_id=?")
                        .bind(&until)
                        .bind(&place.id)
                        .execute(&mut *conn)
                        .await?;
                    Self::tell(conn, &place, &ts).await
                })
            })
            .await
    }
}
