//! Where plans' work stands: the places, what was chosen for a project and for a plan.
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_plans::{PlanId, WorkflowId};
use core_projects::ProjectId;

use super::RunsStore;
use crate::model::AttemptId;
use crate::model_branch::{MergeHow, PlaceState, PlanChoices, ProjectBranching};
use crate::{Attempt, RunsError};

const BRANCH_SCOPE: &str = "run.branch";

/// One place as it is stored.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct Place {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) plan_id: String,
    pub(crate) workflow_id: String,
    /// The task whose own branch this is; 0 for the plan's.
    pub(crate) task: u32,
    pub(crate) branch: String,
    pub(crate) base: String,
    pub(crate) base_sha: String,
    pub(crate) folder: String,
    /// The top of its git worktree; none in the project's own folder.
    pub(crate) worktree: Option<String>,
    pub(crate) state: String,
    pub(crate) setup: Option<String>,
    pub(crate) note: Option<String>,
    pub(crate) repairs: u32,
    pub(crate) anyway: bool,
    pub(crate) merged_sha: Option<String>,
    pub(crate) kept: Option<String>,
    pub(crate) created_at: String,
    pub(crate) ended_at: Option<String>,
}

impl Place {
    pub(crate) fn state(&self) -> PlaceState {
        match self.state.as_str() {
            "merging" => PlaceState::Merging,
            "merged" => PlaceState::Merged,
            "closed" => PlaceState::Closed,
            _ => PlaceState::Open,
        }
    }

    pub(crate) fn project(&self) -> ProjectId {
        ProjectId::from_recorded(self.project_id.clone())
    }

    pub(crate) fn plan(&self) -> PlanId {
        PlanId::from_recorded(self.plan_id.clone())
    }

    pub(crate) fn is_open(&self) -> bool {
        self.ended_at.is_none()
    }
}

/// What opening a place records.
pub(crate) struct NewPlace {
    pub(crate) project: ProjectId,
    pub(crate) plan: PlanId,
    pub(crate) workflow: WorkflowId,
    pub(crate) task: u32,
    pub(crate) branch: String,
    pub(crate) base: String,
    pub(crate) base_sha: String,
    pub(crate) folder: String,
    pub(crate) worktree: Option<String>,
}

/// Journals PlanBranchChanged for a plan of `project`, identifiers only.
pub(crate) async fn branch_event_in(
    conn: &mut Tx,
    project: &str,
    plan: Option<&str>,
    at: &str,
) -> Result<(), RunsError> {
    let event = JournalEntry::new("PlanBranchChanged", Actor::system())
        .with_project(project)
        .with_payload(serde_json::json!({ "project_id": project, "plan_id": plan }));
    JournalEntry::append_event(conn, event, at).await?;
    Ok(())
}

impl RunsStore {
    pub async fn place(&self, id: &str) -> Result<Place, RunsError> {
        sqlx::query_as("SELECT * FROM plan_place WHERE id=?")
            .bind(id)
            .fetch_optional(self.storage.reader())
            .await?
            .ok_or(RunsError::NotFound)
    }

    /// The open place of `plan` for `task` (0 for the plan's own).
    pub async fn open_place(&self, plan: &PlanId, task: u32) -> Result<Option<Place>, RunsError> {
        Ok(sqlx::query_as(
            "SELECT * FROM plan_place WHERE plan_id=? AND task=? AND ended_at IS NULL",
        )
        .bind(plan.as_str())
        .bind(task)
        .fetch_optional(self.storage.reader())
        .await?)
    }

    /// A plan's places, in the order they were opened.
    pub async fn places_of(&self, plan: &PlanId) -> Result<Vec<Place>, RunsError> {
        Ok(
            sqlx::query_as("SELECT * FROM plan_place WHERE plan_id=? ORDER BY number")
                .bind(plan.as_str())
                .fetch_all(self.storage.reader())
                .await?,
        )
    }

    /// The open places of `project`, or of every project, in the order they were opened.
    pub async fn open_places(&self, project: Option<&ProjectId>) -> Result<Vec<Place>, RunsError> {
        Ok(sqlx::query_as(
            "SELECT * FROM plan_place WHERE ended_at IS NULL AND (?1 IS NULL OR project_id=?1)
             ORDER BY created_at, id",
        )
        .bind(project.map(ProjectId::as_str))
        .fetch_all(self.storage.reader())
        .await?)
    }

    pub async fn place_of(&self, attempt: &AttemptId) -> Result<Option<Place>, RunsError> {
        Ok(sqlx::query_as(
            "SELECT p.* FROM plan_place p JOIN run_attempts a ON a.place_id=p.id WHERE a.id=?",
        )
        .bind(attempt.as_str())
        .fetch_optional(self.storage.reader())
        .await?)
    }

    /// Whether an attempt that may still write works on the open branch of the project's folder.
    pub async fn unplaced_work(&self, project: &ProjectId) -> Result<bool, RunsError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM run_attempts
             WHERE project_id=? AND released_at IS NULL AND place_id IS NULL)",
        )
        .bind(project.as_str())
        .fetch_one(self.storage.reader())
        .await?)
    }

    /// Whether work of this version began before plans had branches, or while they had none.
    pub async fn began_unplaced(&self, workflow: &WorkflowId) -> Result<bool, RunsError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM run_attempts WHERE workflow_id=? AND place_id IS NULL)",
        )
        .bind(workflow.as_str())
        .fetch_one(self.storage.reader())
        .await?)
    }

    /// The base of the plan branch `branch` of this project, when it is one of Shadows'.
    pub async fn branch_base(
        &self,
        project: &ProjectId,
        branch: &str,
    ) -> Result<Option<String>, RunsError> {
        Ok(sqlx::query_scalar(
            "SELECT base FROM plan_place WHERE project_id=? AND branch=?
             ORDER BY created_at DESC, id DESC LIMIT 1",
        )
        .bind(project.as_str())
        .bind(branch)
        .fetch_optional(self.storage.reader())
        .await?)
    }

    /// The worktree an executor's thread works in; none in the project's own folder.
    pub async fn thread_folder(
        &self,
        thread: &core_threads::ThreadId,
    ) -> Result<Option<std::path::PathBuf>, RunsError> {
        let folder: Option<String> = sqlx::query_scalar(
            "SELECT p.folder FROM run_attempts a JOIN plan_place p ON p.id=a.place_id
             WHERE a.thread_id=? AND p.worktree IS NOT NULL LIMIT 1",
        )
        .bind(thread.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        Ok(folder.map(Into::into))
    }

    /// Whether an attempt in the place may still write.
    pub async fn place_busy(&self, place: &str) -> Result<bool, RunsError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM run_attempts WHERE place_id=? AND released_at IS NULL)",
        )
        .bind(place)
        .fetch_one(self.storage.reader())
        .await?)
    }

    /// The place's commits' tasks, newest attempt first: attempt, task, commit.
    pub async fn committed_in(&self, place: &str) -> Result<Vec<Attempt>, RunsError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM run_attempts WHERE place_id=? AND state='committed'
             ORDER BY started_at DESC, id DESC",
        )
        .bind(place)
        .fetch_all(self.storage.reader())
        .await?;
        let mut conn = (self.storage.reader().acquire().await).map_err(StorageError::from)?;
        let mut attempts = Vec::new();
        for id in ids {
            attempts.push(Self::load(&mut conn, &AttemptId::from_recorded(id)).await?);
        }
        Ok(attempts)
    }

    /// CI and an ordinary check on the tip do not cover a deferred check. Require the
    /// latest batch to have run every deferred check on this clean revision.
    pub(crate) async fn deferred_at(&self, place: &Place, head: &str) -> Result<bool, RunsError> {
        Ok(sqlx::query_scalar(
            "WITH latest AS (
                SELECT id,finished_at FROM run_rechecks
                WHERE plan_id=?1 AND created_at>=?2 AND (place_id IS NULL OR place_id=?3)
                ORDER BY created_at DESC,id DESC LIMIT 1
             )
             SELECT EXISTS(
                SELECT 1 FROM run_attempts a, json_each(a.check_choice_json,'$.skipped') s
                WHERE a.place_id=?3 AND a.commit_sha=?4 AND NOT EXISTS(
                    SELECT 1 FROM run_recheck_results r JOIN latest b ON b.id=r.recheck_id
                    WHERE b.finished_at IS NOT NULL AND r.workflow_id=a.workflow_id
                      AND r.version=a.version AND r.task=json_extract(s.value,'$.task')
                      AND r.check_id=json_extract(s.value,'$.id') AND r.head=?4
                      AND r.outcome='passed' AND r.clean_tree=1
                      AND NOT EXISTS(
                          SELECT 1 FROM run_recheck_results x WHERE x.recheck_id=b.id
                            AND x.check_id<>'contract' AND (x.head IS NOT ?4 OR x.clean_tree=0
                                OR COALESCE(x.outcome,'')<>'passed'))))",
        )
        .bind(&place.plan_id)
        .bind(&place.created_at)
        .bind(&place.id)
        .bind(head)
        .fetch_one(self.storage.reader())
        .await?)
    }

    /// A task commit alone does not establish that a command ran at this head.
    pub(crate) async fn passed_at(&self, place: &Place, head: &str) -> Result<bool, RunsError> {
        Ok(sqlx::query_scalar(
            "WITH latest AS (SELECT id FROM run_rechecks WHERE plan_id=?1 AND created_at>=?2
                AND (place_id IS NULL OR place_id=?4)
                ORDER BY created_at DESC,id DESC LIMIT 1)
            SELECT CASE WHEN EXISTS(SELECT 1 FROM latest) THEN
                EXISTS(SELECT 1 FROM run_recheck_results WHERE recheck_id IN latest AND head=?3
                    AND check_id<>'contract' AND outcome='passed' AND clean_tree=1)
                  AND NOT EXISTS(SELECT 1 FROM run_recheck_results WHERE recheck_id IN latest
                    AND check_id<>'contract' AND (head IS NOT ?3 OR clean_tree=0
                      OR COALESCE(outcome,'')<>'passed'))
            ELSE EXISTS(SELECT 1 FROM run_checks c JOIN run_attempts a ON a.id=c.attempt_id
                WHERE a.place_id=?4 AND c.head_before=?3 AND c.head_after=?3
                AND c.check_id<>'contract' AND c.outcome='passed' AND c.foreign_leftovers=0
                  AND c.clean_tree=1
                  AND a.commit_sha=?3 AND a.repair IS NULL
                  AND NOT EXISTS(SELECT 1 FROM run_checks other WHERE other.attempt_id=a.id
                    AND (COALESCE(other.outcome,'') <> 'passed'
                    OR (other.check_id<>'contract' AND (other.clean_tree=0
                      OR other.head_before IS NOT ?3 OR other.head_after IS NOT ?3)))))
            END",
        )
        .bind(&place.plan_id)
        .bind(&place.created_at)
        .bind(head)
        .bind(&place.id)
        .fetch_one(self.storage.reader())
        .await?)
    }

    /// Whether `commit` is a task's own work, which its checks ran on.
    pub async fn task_commit(&self, place: &Place, commit: &str) -> Result<bool, RunsError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM run_attempts
             WHERE place_id=? AND commit_sha=? AND repair IS NULL
               AND COALESCE(json_array_length(check_choice_json,'$.skipped'),0)=0)",
        )
        .bind(&place.id)
        .bind(commit)
        .fetch_one(self.storage.reader())
        .await?)
    }

    pub async fn insert_place(&self, new: NewPlace) -> Result<Place, RunsError> {
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let id = uuid::Uuid::new_v4().to_string();
                    let place: Place = sqlx::query_as(
                        "INSERT INTO plan_place (id,project_id,plan_id,workflow_id,task,number,
                           branch,base,base_sha,folder,worktree,created_at)
                         VALUES (?1,?2,?3,?4,?5,
                           (SELECT COALESCE(MAX(number),0)+1 FROM plan_place WHERE plan_id=?3),
                           ?6,?7,?8,?9,?10,?11) RETURNING *",
                    )
                    .bind(&id)
                    .bind(new.project.as_str())
                    .bind(new.plan.as_str())
                    .bind(new.workflow.as_str())
                    .bind(new.task)
                    .bind(&new.branch)
                    .bind(&new.base)
                    .bind(&new.base_sha)
                    .bind(&new.folder)
                    .bind(&new.worktree)
                    .bind(&ts)
                    .fetch_one(&mut *conn)
                    .await?;
                    let (project, plan) = (new.project.as_str(), new.plan.as_str());
                    branch_event_in(conn, project, Some(plan), &ts).await?;
                    Ok(place)
                })
            })
            .await
    }

    /// One change of a place and its event: `set` is this file's or its service's own SQL.
    pub(crate) async fn change_place(
        &self,
        place: &Place,
        change: PlaceChange,
    ) -> Result<Place, RunsError> {
        let (id, ts) = (place.id.clone(), Storage::now());
        let (project, plan) = (place.project_id.clone(), place.plan_id.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let query = match &change {
                        PlaceChange::Setup(digest) => {
                            sqlx::query("UPDATE plan_place SET setup=? WHERE id=?").bind(digest)
                        }
                        PlaceChange::Note(note) => {
                            sqlx::query("UPDATE plan_place SET note=? WHERE id=?").bind(note)
                        }
                        PlaceChange::Base(base) => {
                            sqlx::query("UPDATE plan_place SET base=? WHERE id=?").bind(base)
                        }
                        PlaceChange::Merging { anyway } => sqlx::query(
                            "UPDATE plan_place SET state='merging', note=NULL, repairs=0, anyway=?
                             WHERE id=? AND state='open'",
                        )
                        .bind(anyway),
                        PlaceChange::Open(note) => sqlx::query(
                            "UPDATE plan_place SET state='open', anyway=0, note=?
                             WHERE id=? AND ended_at IS NULL",
                        )
                        .bind(note),
                        PlaceChange::Repairs(count) => {
                            sqlx::query("UPDATE plan_place SET repairs=? WHERE id=?").bind(count)
                        }
                        PlaceChange::Merged { sha, kept, note } => sqlx::query(
                            "UPDATE plan_place SET state='merged', note=?4, merged_sha=?1,
                               kept=?2, ended_at=?3 WHERE id=?5 AND ended_at IS NULL",
                        )
                        .bind(sha)
                        .bind(kept)
                        .bind(&ts)
                        .bind(note),
                        PlaceChange::Closed { kept } => sqlx::query(
                            "UPDATE plan_place SET state='closed', note=NULL, kept=?1, ended_at=?2
                             WHERE id=?3 AND ended_at IS NULL",
                        )
                        .bind(kept)
                        .bind(&ts),
                    };
                    query.bind(&id).execute(&mut *conn).await?;
                    branch_event_in(conn, &project, Some(&plan), &ts).await?;
                    Ok(sqlx::query_as("SELECT * FROM plan_place WHERE id=?")
                        .bind(&id)
                        .fetch_one(&mut *conn)
                        .await?)
                })
            })
            .await
    }

    /// Whether this very command on a branch was carried out before.
    pub async fn branch_act_done(&self, command: &CommandContext) -> Result<bool, RunsError> {
        let mut read = (self.storage.reader().acquire().await).map_err(StorageError::from)?;
        Self::branch_act_in(&mut read, command).await
    }

    async fn branch_act_in(conn: &mut Tx, command: &CommandContext) -> Result<bool, RunsError> {
        match CommandContext::classify(conn, command, BRANCH_SCOPE, "").await {
            Ok(seen) => Ok(seen.is_some()),
            Err(StorageError::CommandConflict) => Err(RunsError::CommandConflict),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn record_branch_act(
        &self,
        command: CommandContext,
        place: &Place,
    ) -> Result<(), RunsError> {
        let (id, ts) = (place.id.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if !Self::branch_act_in(conn, &command).await? {
                        CommandContext::record_command(
                            conn,
                            &command,
                            BRANCH_SCOPE,
                            "",
                            "plan_place",
                            &id,
                            &ts,
                        )
                        .await?;
                    }
                    Ok(())
                })
            })
            .await
    }

    pub async fn branching(
        &self,
        project: &ProjectId,
    ) -> Result<Option<ProjectBranching>, RunsError> {
        let row: Option<(bool, bool, bool, bool)> = sqlx::query_as(
            "SELECT plan_branches, squash, auto_merge, pull_requests
             FROM project_branching WHERE project_id=?",
        )
        .bind(project.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        Ok(row.map(
            |(plan_branches, squash, auto_merge, pull_requests)| ProjectBranching {
                plan_branches,
                merge: if squash {
                    MergeHow::Squash
                } else {
                    MergeHow::Merge
                },
                auto_merge,
                pull_requests,
            },
        ))
    }

    pub async fn set_branching(
        &self,
        project: &ProjectId,
        chosen: ProjectBranching,
    ) -> Result<(), RunsError> {
        let (project, ts) = (project.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO project_branching
                           (project_id,plan_branches,squash,auto_merge,pull_requests,updated_at)
                         VALUES (?,?,?,?,?,?)
                         ON CONFLICT(project_id) DO UPDATE SET
                           plan_branches=excluded.plan_branches, squash=excluded.squash,
                           auto_merge=excluded.auto_merge,
                           pull_requests=excluded.pull_requests, updated_at=excluded.updated_at",
                    )
                    .bind(project.as_str())
                    .bind(chosen.plan_branches)
                    .bind(chosen.merge == MergeHow::Squash)
                    .bind(chosen.auto_merge)
                    .bind(chosen.pull_requests)
                    .bind(&ts)
                    .execute(&mut *conn)
                    .await?;
                    branch_event_in(conn, project.as_str(), None, &ts).await
                })
            })
            .await
    }

    pub async fn plan_choices(&self, plan: &PlanId) -> Result<PlanChoices, RunsError> {
        type Row = (Option<bool>, bool, String, Option<String>, Option<String>);
        let row: Option<Row> = sqlx::query_as(
            "SELECT auto_merge, separate_folder, own_tasks_json, title, body
             FROM plan_branching WHERE plan_id=?",
        )
        .bind(plan.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        let Some((auto_merge, separate_folder, own_tasks, title, body)) = row else {
            return Ok(PlanChoices::default());
        };
        Ok(PlanChoices {
            auto_merge,
            separate_folder,
            own_tasks: serde_json::from_str(&own_tasks)?,
            title,
            body,
        })
    }

    pub async fn set_plan_choices(
        &self,
        project: &ProjectId,
        plan: &PlanId,
        chosen: PlanChoices,
    ) -> Result<(), RunsError> {
        let (project, plan, ts) = (project.clone(), plan.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO plan_branching
                           (plan_id,auto_merge,separate_folder,own_tasks_json,title,body,updated_at)
                         VALUES (?,?,?,?,?,?,?)
                         ON CONFLICT(plan_id) DO UPDATE SET
                           auto_merge=excluded.auto_merge,
                           separate_folder=excluded.separate_folder,
                           own_tasks_json=excluded.own_tasks_json, title=excluded.title,
                           body=excluded.body, updated_at=excluded.updated_at",
                    )
                    .bind(plan.as_str())
                    .bind(chosen.auto_merge)
                    .bind(chosen.separate_folder)
                    .bind(serde_json::to_string(&chosen.own_tasks)?)
                    .bind(&chosen.title)
                    .bind(&chosen.body)
                    .bind(&ts)
                    .execute(&mut *conn)
                    .await?;
                    branch_event_in(conn, project.as_str(), Some(plan.as_str()), &ts).await
                })
            })
            .await
    }

    /// The task whose own branch `task` of version `workflow` works on, 0 for the plan's, and
    /// the plan.
    pub(crate) async fn place_key_in(
        conn: &mut Tx,
        plan: &PlanId,
        task: u32,
    ) -> Result<(PlanId, u32), RunsError> {
        let own: Option<String> =
            sqlx::query_scalar("SELECT own_tasks_json FROM plan_branching WHERE plan_id=?")
                .bind(plan.as_str())
                .fetch_optional(&mut *conn)
                .await?;
        let choices = PlanChoices {
            own_tasks: own
                .map(|json| serde_json::from_str(&json))
                .transpose()?
                .unwrap_or_default(),
            ..PlanChoices::default()
        };
        Ok((plan.clone(), choices.own_task(task)))
    }

    /// The branch that holds the finished work of `task` of version `workflow` and is not
    /// merged, unless the asking task works there too (`wanted`). Its last commit decides.
    pub(crate) async fn unmerged_in(
        conn: &mut Tx,
        workflow: &WorkflowId,
        task: u32,
        wanted: &crate::place::PlaceKey,
    ) -> Result<Option<String>, RunsError> {
        let row: Option<(String, u32, String, String)> = sqlx::query_as(
            "SELECT p.plan_id, p.task, p.branch, p.state FROM run_attempts a
             JOIN workflow w ON w.id=a.workflow_id
             LEFT JOIN plan_place p ON p.id=a.place_id
             WHERE w.plan_id=(SELECT plan_id FROM workflow WHERE id=?1)
               AND (a.task=?2 OR a.task BETWEEN 1000000+?2*1000 AND 1000000+?2*1000+999)
               AND a.state='committed' AND p.id IS NOT NULL
             ORDER BY a.started_at DESC, a.id DESC LIMIT 1",
        )
        .bind(workflow.as_str())
        .bind(task)
        .fetch_optional(&mut *conn)
        .await?;
        Ok(row.and_then(|(plan, own, branch, state)| {
            let here = wanted.0.as_str() == plan && wanted.1 == own;
            (state != "merged" && !here).then_some(branch)
        }))
    }
}

/// What may change of a place, one at a time.
pub(crate) enum PlaceChange {
    /// The setup script that prepared its worktree.
    Setup(String),
    Note(Option<String>),
    /// The new name of the branch it came from.
    Base(String),
    Merging {
        anyway: bool,
    },
    /// Back to open, with what stopped the merge.
    Open(Option<String>),
    Repairs(u32),
    Merged {
        sha: Option<String>,
        kept: Option<String>,
        /// What did not follow the merge.
        note: Option<String>,
    },
    Closed {
        kept: Option<String>,
    },
}
