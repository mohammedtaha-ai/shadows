//! One job: the plan types callers meet.
//!
//! Pure: no storage, no I/O. A plan is changed only by
//! [`apply`](super::ops::Ops::apply)ing a batch of [`PlanOp`](super::ops::PlanOp)s,
//! and judged only by [`edit_problems`](super::rules::Rules::edit_problems) and
//! [`approval_problems`](super::rules::Rules::approval_problems),
//! so every writer — the Planner's MCP tools, the HTTP routes — and every reader
//! that lists what blocks approval share one set of rules.

use std::collections::BTreeMap;

use super::dependencies::{LinkedTask, TaskParent};
use super::rules::{Problem, UnprovenItem};
use core_db::newtype_id;
use core_grants::GrantId;
use core_projects::ProjectId;
use core_threads::ThreadId;

newtype_id! {
    /// One version of a plan.
    WorkflowId
}

newtype_id! {
    /// Storage identity only: tools and people name a task by its
    /// `number` within the version, never by this id.
    TaskId
}

newtype_id! {
    /// A plan of a project, owning a chain of versions.
    PlanId
}

/// An `Archived` plan is read, never written.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
pub enum PlanState {
    Active,
    Archived,
}

/// Who wrote a version, recorded once when it was created.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WrittenBy {
    /// The internal Planner: its conversation and the turn, when recorded.
    Planner {
        thread_id: ThreadId,
        thread_title: String,
        thread_removed: bool,
        /// The observed model, else the requested one; `None` without a turn.
        model: Option<String>,
        /// `agent_invocation.harness_kind`, e.g. `claude-code`.
        harness: Option<String>,
    },
    /// An external agent's project grant.
    External { grant_id: GrantId },
}

/// A `Draft` is edited; a `Frozen` version is approved and never
/// changes again. The web client shows `Frozen` as "Approved".
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
pub enum WorkflowState {
    Draft,
    Frozen,
}

/// How a link's `task` waits for its `after`.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    /// The task does not start until `after` is complete.
    Needs,
    /// The task may finish now, but the acceptance items the link names only
    /// hold once `after` is complete.
    CompletesAfter,
}

impl LinkKind {
    /// The wire name, as serde writes it.
    pub fn as_str(&self) -> &'static str {
        match self {
            LinkKind::Needs => "needs",
            LinkKind::CompletesAfter => "completes_after",
        }
    }
}

/// How a refusal names one link: `the needs link T2 → T1`, the arrow pointing
/// from the task that waits to the task it waits for.
impl Model {
    pub(super) fn link_name(task: u32, after: &TaskParent, kind: LinkKind) -> String {
        let task = crate::TaskLabel(task);
        format!("the {} link {task} → {after}", kind.as_str())
    }
}

/// One sentence someone can check, numbered within its task.
#[derive(
    Debug,
    Clone,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
pub struct AcceptanceItem {
    pub number: u32,
    pub text: String,
}

/// A task as the plan holds it, shown as `T{number}`.
#[derive(
    Debug,
    Clone,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
// A misspelt key is refused, never dropped: a dropped `contract` would
// leave the task with none.
#[serde(deny_unknown_fields)]
pub struct TaskContent {
    pub number: u32,
    pub title: String,
    pub goal: String,
    /// Paths the task reads (its declared scope).
    pub reads: Vec<String>,
    /// Paths the task may change (its declared scope).
    pub writes: Vec<String>,
    pub acceptance: Vec<AcceptanceItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phases: Vec<crate::Phase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract: Option<crate::TaskContract>,
}

/// `task` waits for `after`.
#[derive(
    Debug,
    Clone,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
pub struct Link {
    pub task: u32,
    pub after: TaskParent,
    pub kind: LinkKind,
    /// A few words saying what passes from `after` to `task`.
    pub label: String,
    /// The acceptance items of `task` that wait. Empty for `needs`.
    #[serde(default)]
    pub waiting_items: Vec<u32>,
}

/// One plan version's content. Tasks are keyed by their number; links keep
/// the order they were stored in, which is the order problems are reported in.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PlanContent {
    pub title: String,
    pub goal: String,
    pub tasks: BTreeMap<u32, TaskContent>,
    pub links: Vec<Link>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub bindings: Vec<super::AgreementBinding>,
}

/// One task of a stored version: its storage id beside its content.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PlanTask {
    pub id: TaskId,
    /// The task this one is a part of, when that task was divided after approval.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub part_of: Option<u32>,
    #[serde(flatten)]
    pub content: TaskContent,
}

/// The edit that set a version's current revision.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct LastEdit {
    pub revision: i64,
    pub summary: String,
    pub changed_tasks: Vec<u32>,
}

/// One stored version of a plan, as a reader sees it now.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct Plan {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linked_phases: Vec<crate::LinkedPhase>,
    #[serde(default)]
    pub approved_by: Option<core_grants::ApprovedBy>,
    pub id: WorkflowId,
    pub plan_id: PlanId,
    pub plan_state: PlanState,
    pub project_id: ProjectId,
    /// Who wrote this version.
    pub written_by: WrittenBy,
    /// Why this version was started: `None` for v1 or when no reason is recorded.
    /// From v2 on, a missing reason is displayed as "Reason not recorded".
    pub change_reason: Option<String>,
    pub version: i64,
    pub revision: i64,
    pub state: WorkflowState,
    pub title: String,
    pub goal: String,
    /// The version this one was copied from.
    pub previous: Option<WorkflowId>,
    /// The version copied from this one, once it exists.
    pub next: Option<WorkflowId>,
    pub tasks: Vec<PlanTask>,
    pub links: Vec<Link>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub bindings: Vec<super::AgreementBinding>,
    /// What blocks approval ([`approval_problems`]) for a `Draft`; empty for
    /// a `Frozen` version.
    pub blockers: Vec<Problem>,
    /// The acceptance items of a `Draft` that no check proves: a note beside the approval, which
    /// it never blocks. Empty for a `Frozen` version, whose tasks have results to read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub unproven: Vec<UnprovenItem>,
    /// How much could go wrong with each task, by the paths the plan names. Filled by the
    /// public plan reads only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub tiers: Vec<crate::TaskTier>,
    /// Live dependency metadata; never part of the frozen content digest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub linked_tasks: Vec<LinkedTask>,
    /// `None` until the version is first edited.
    pub last_edit: Option<LastEdit>,
    pub frozen_at: Option<String>,
    pub created_at: String,
    /// Filled by the public plan reads only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub delivery: Option<PlanDelivery>,
    /// The tasks divided after approval. `tasks` and `links` already show their parts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub splits: Vec<crate::TaskSplit>,
    /// The approved rows, kept only when a split lies over them.
    #[serde(skip)]
    #[schema(ignore)]
    pub(crate) approved: Option<Box<crate::split::Approved>>,
}

impl Plan {
    /// The content [`apply`](super::ops::Ops::apply) and the checks work on.
    pub fn content(&self) -> PlanContent {
        PlanContent {
            title: self.title.clone(),
            goal: self.goal.clone(),
            tasks: self
                .tasks
                .iter()
                .map(|t| (t.content.number, t.content.clone()))
                .collect(),
            links: self.links.clone(),
            bindings: self.bindings.clone(),
        }
    }
}

/// One task of a summary read: its number, title and how much it holds, never its content.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct TaskSummary {
    pub number: u32,
    /// The task this one is a part of, when that task was divided after approval.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub part_of: Option<u32>,
    pub title: String,
    pub reads: usize,
    pub writes: usize,
    pub acceptance: usize,
}

/// A plan version read in summary: what a large plan answers before its tasks are read one
/// by one.
#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct PlanSummary {
    pub id: WorkflowId,
    pub plan_id: PlanId,
    pub version: i64,
    pub revision: i64,
    pub state: WorkflowState,
    pub plan_state: PlanState,
    pub title: String,
    pub goal: String,
    pub links: Vec<Link>,
    pub blockers: Vec<Problem>,
    /// The acceptance items of a draft that no check proves; they block nothing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub unproven: Vec<UnprovenItem>,
    pub tasks: Vec<TaskSummary>,
}

impl From<&Plan> for PlanSummary {
    fn from(plan: &Plan) -> Self {
        Self {
            id: plan.id.clone(),
            plan_id: plan.plan_id.clone(),
            version: plan.version,
            revision: plan.revision,
            state: plan.state,
            plan_state: plan.plan_state,
            title: plan.title.clone(),
            goal: plan.goal.clone(),
            links: plan.links.clone(),
            blockers: plan.blockers.clone(),
            unproven: plan.unproven.clone(),
            tasks: plan
                .tasks
                .iter()
                .map(|task| TaskSummary {
                    number: task.content.number,
                    part_of: task.part_of,
                    title: task.content.title.clone(),
                    reads: task.content.reads.len(),
                    writes: task.content.writes.len(),
                    acceptance: task.content.acceptance.len(),
                })
                .collect(),
        }
    }
}

/// What an edit did, fixed when it committed, so a replay answers exactly
/// that and not the plan as it is later.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct EditOutcome {
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub revision: i64,
    pub summary: String,
    pub changed_tasks: Vec<u32>,
    /// Exact reads that were absent from the project at edit time and that no task writes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub warnings: Vec<String>,
}

/// What `draft_start` answered: the version, which never changes as the draft
/// is edited.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct DraftStarted {
    pub workflow_id: WorkflowId,
    pub plan_id: PlanId,
    pub version: i64,
}

/// What an approval did, fixed when it committed.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct Approved {
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub revision: i64,
    pub frozen_at: String,
}

/// A plan as a project's list shows it: its latest version (`id`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PlanListing {
    pub plan_id: PlanId,
    pub plan_state: PlanState,
    pub id: WorkflowId,
    pub title: String,
    pub version: i64,
    pub state: WorkflowState,
    pub updated_at: String,
}

/// One plan with every version, oldest first.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PlanVersions {
    pub plan_id: PlanId,
    pub project_id: ProjectId,
    pub state: PlanState,
    pub archived_at: Option<String>,
    pub versions: Vec<VersionLine>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct VersionLine {
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub state: WorkflowState,
    pub title: String,
    pub written_by: WrittenBy,
    pub change_reason: Option<String>,
    pub created_at: String,
}

pub struct Model;

impl PlanId {
    /// Reconstructs this owner identity retained by another service.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

impl WorkflowId {
    /// Reconstructs this owner identity retained by another service.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

impl TaskId {
    /// Reconstructs this owner identity retained by another service.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

/// One exact revision of a project decision a task contract follows.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct DecisionPin {
    pub id: String,
    pub version: i64,
}

/// An Active plan with its parts and its live version: what `live_versions` answers.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LiveVersion {
    pub plan_id: PlanId,
    /// The live version's title, else the Draft's.
    pub title: String,
    /// Its effective parts: saved links, then the parts its live tasks write into.
    pub parts: Vec<core_design::PartId>,
    /// The outcomes it serves now, ordered by outcome id.
    pub outcomes: Vec<DeliveryOutcome>,
    /// The highest Frozen version; none while the plan has only a Draft.
    pub live: Option<LiveFrozen>,
    /// The plan's Draft, when it has one: named, never read.
    pub draft: Option<WorkflowId>,
}

/// A plan's highest Frozen version and its tasks.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LiveFrozen {
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub tasks: Vec<LiveTask>,
}

/// One task of a live version, with the element pins its contract holds.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LiveTask {
    pub number: u32,
    pub title: String,
    pub elements: Vec<crate::ElementPin>,
    /// The task scope per access mode against the layout read with it.
    pub ownership: crate::TaskOwnership,
}

/// An Active plan with the shape of its tasks: what `outlines_in` answers.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanOutline {
    pub plan_id: PlanId,
    pub workflow_id: WorkflowId,
    pub version: i64,
    /// False for a plan with only a Draft.
    pub approved: bool,
    /// A newer Draft follows this version, so none of its tasks may start.
    pub superseded: bool,
    pub title: String,
    /// When the plan was started.
    pub created_at: String,
    /// Saved links in map order, then the parts its tasks write into.
    pub parts: Vec<core_design::PartId>,
    pub outcomes: Vec<core_design::OutcomeId>,
    pub tasks: Vec<TaskOutline>,
}

/// One task of an outline: what it waits for and the elements it works on.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskOutline {
    pub number: u32,
    /// The task this one is a part of, when that task was divided after approval.
    pub part_of: Option<u32>,
    pub title: String,
    pub needs: Vec<TaskParent>,
    pub elements: Vec<crate::ElementPin>,
}

/// What a plan still needs before approval: a part it changes, then a roadmap
/// outcome it serves.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum DeliveryRequirement {
    Part,
    Outcome,
}

/// An outcome a plan serves, as a read names it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct DeliveryOutcome {
    pub outcome_id: core_design::OutcomeId,
    pub title: String,
}

/// A part a plan or its tasks reach, as a read names it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct DeliveryPart {
    pub part_id: core_design::PartId,
    pub title: String,
}

/// One task's resolved scope ownership in the version read.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct TaskDelivery {
    pub number: u32,
    pub ownership: crate::task_context::TaskOwnership,
}

/// The delivery links of the version read: a read projection, never part of
/// the version's content or its approval record.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PlanDelivery {
    pub map_revision: i64,
    pub outcomes: Vec<DeliveryOutcome>,
    /// Every effective part: saved links, then the parts tasks write into.
    pub parts: Vec<DeliveryPart>,
    /// The read and write owners of this version's tasks.
    pub task_parts: Vec<DeliveryPart>,
    pub tasks: Vec<TaskDelivery>,
    /// Empty outside an Active plan's Draft.
    pub approval_missing: Vec<DeliveryRequirement>,
}

/// Approval preconditions a draft can satisfy before the person approves.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct DraftReadiness {
    pub blockers: Vec<crate::Problem>,
    pub bindings: Vec<crate::Problem>,
    pub missing: Vec<DeliveryRequirement>,
    /// What a person should know and `ready` does not ask: acceptance items no check proves.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unproven: Vec<UnprovenItem>,
}

impl DraftReadiness {
    /// Nothing of the draft's own keeps the person from approving it.
    pub fn ready(&self) -> bool {
        self.blockers.is_empty() && self.bindings.is_empty() && self.missing.is_empty()
    }
}

/// An Active plan's latest version, while it is a Draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatestDraft {
    pub project_id: ProjectId,
    pub workflow_id: WorkflowId,
    pub version: i64,
    pub title: String,
    /// The conversation that wrote it last; `None` for an external agent's.
    pub thread_id: Option<core_threads::ThreadId>,
    pub updated_at: String,
}

/// The approved version an Active plan's work goes by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LivePlan {
    pub project_id: ProjectId,
    pub plan_id: PlanId,
    pub workflow_id: WorkflowId,
    pub version: i64,
}
