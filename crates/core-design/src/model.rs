//! The project workspace's public value shapes.

pub type DesignRevision = i64;

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct Waiting {
    pub items: Vec<WaitingItem>,
    pub answered: Vec<AnsweredItem>,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WaitingItem {
    Vision(crate::VisionProposal),
    Map(crate::MapProposal),
    Roadmap(crate::RoadmapProposal),
    Decision(DecisionRecord),
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct AnsweredItem {
    pub outcome: AnsweredOutcome,
    pub item: WaitingItem,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnsweredOutcome {
    Approved,
    Declined,
    Superseded,
    Outdated,
    /// The agent that proposed it withdrew it.
    Withdrawn,
}

core_db::newtype_id!(PartId);
core_db::newtype_id!(OutcomeId);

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
pub struct OutcomeContent {
    pub title: String,
    pub intended_result: String,
    pub acceptance: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct Outcome {
    pub id: OutcomeId,
    pub revision: i64,
    pub parent: Option<OutcomeId>,
    pub ordinal: i64,
    pub content: OutcomeContent,
}
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct OutcomeDetails {
    pub revision: DesignRevision,
    pub outcome: Outcome,
    pub ancestors: Vec<Outcome>,
    pub parts: Vec<PartId>,
}
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct OutcomePage {
    pub revision: DesignRevision,
    pub items: Vec<Outcome>,
    pub next: Option<OutcomeId>,
}

#[derive(
    Debug,
    Clone,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
pub struct PartContent {
    pub title: String,
    pub responsibility: String,
    pub design: String,
    pub kind: Option<String>,
    #[serde(default)]
    pub serves: Vec<String>,
    /// The one folder this part owns.
    #[serde(default)]
    pub folder: String,
    /// The layers of this part, each with its place in the chosen stack.
    #[serde(default)]
    pub layers: Vec<PartLayer>,
    #[serde(default)]
    pub contract: ContractHead,
}

/// One layer of a part: its catalog id, the place it owns and, when the
/// layer is not used, the reason a person approved.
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
pub struct PartLayer {
    pub layer: String,
    pub place: String,
    #[serde(default)]
    pub not_used: Option<String>,
}

#[derive(
    Debug,
    Clone,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    schemars::JsonSchema,
)]
pub struct ContractHead {
    pub header: String,
    pub rules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PartWaiver {
    pub part: String,
    pub reason: String,
    pub approved_by: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct Part {
    pub id: PartId,
    pub revision: i64,
    pub parent: Option<PartId>,
    pub ordinal: i64,
    pub content: PartContent,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PartDetails {
    pub revision: DesignRevision,
    pub part: Part,
    pub ancestors: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PartPage {
    pub revision: DesignRevision,
    pub items: Vec<Part>,
    pub next: Option<PartId>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", content = "id")]
pub enum DesignAnchor {
    Part(PartId),
    Outcome(OutcomeId),
}

#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
pub struct VisionContent {
    pub purpose: Vec<VisionItem>,
    pub users: Vec<VisionItem>,
    pub goals: Vec<VisionItem>,
    pub boundaries: Vec<VisionItem>,
    pub technical_direction: Vec<VisionItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct VisionItem {
    pub id: String,
    pub text: String,
    pub approved_from: Option<core_threads::ThreadId>,
    pub revision: i64,
}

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
pub enum VisionField {
    Purpose,
    Users,
    Goals,
    Boundaries,
    TechnicalDirection,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VisionCounters {
    pub purpose: u32,
    pub users: u32,
    pub goals: u32,
    pub boundaries: u32,
    pub technical_direction: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct VisionView {
    #[schema(value_type = i64, minimum = 0)]
    pub revision: DesignRevision,
    pub content: VisionContent,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct DesignChange {
    #[schema(value_type = i64, minimum = 0)]
    pub revision: DesignRevision,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind")]
pub enum WorkspaceOp {
    OutcomeCreate {
        id: OutcomeId,
        parent: Option<OutcomeId>,
        before: Option<OutcomeId>,
        content: OutcomeContent,
    },
    OutcomePut {
        id: OutcomeId,
        content: OutcomeContent,
    },
    OutcomeMove {
        id: OutcomeId,
        parent: Option<OutcomeId>,
        before: Option<OutcomeId>,
    },
    OutcomePartPut {
        outcome: OutcomeId,
        part: PartId,
    },
    OutcomePartRemove {
        outcome: OutcomeId,
        part: PartId,
    },
    VisionItemAdd {
        field: VisionField,
        text: String,
    },
    VisionItemPut {
        id: String,
        text: String,
    },
    VisionItemRemove {
        id: String,
    },
    PartCreate {
        id: PartId,
        parent: Option<PartId>,
        before: Option<PartId>,
        content: PartContent,
    },
    PartPut {
        id: PartId,
        content: PartContent,
    },
    PartMove {
        id: PartId,
        parent: Option<PartId>,
        before: Option<PartId>,
    },
    PlanLinkPut {
        anchor: DesignAnchor,
        plan: String,
    },
    PlanLinkRemove {
        anchor: DesignAnchor,
        plan: String,
    },
}

/// What a Planner reads before it plans: the vision, and the top-level parts
/// and outcomes, each a first page with its cursor.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct WorkspaceView {
    pub vision: VisionView,
    pub parts: PartPage,
    pub outcomes: OutcomePage,
}

impl PartId {
    /// Reconstructs this owner identity retained by another service.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

impl OutcomeId {
    /// Reconstructs this owner identity retained by another service.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

/// A Planner's proposed decision: a new id, or the next revision of `id`
/// when `expected_version` is its latest version.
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
pub struct DecisionInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub expected_version: Option<i64>,
    pub title: String,
    pub decision: String,
    pub rationale: String,
    #[serde(default)]
    pub source: String,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum DecisionState {
    Proposed,
    Accepted,
    Superseded,
    Declined,
}

/// One revision of a project decision as Design holds it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct DecisionRecord {
    pub id: String,
    pub version: i64,
    pub project_id: core_projects::ProjectId,
    pub title: String,
    pub decision: String,
    pub rationale: String,
    pub source: String,
    pub state: DecisionState,
    pub approved_by: Option<core_grants::ApprovedBy>,
    pub created_at: String,
    /// The Planner's conversation that proposed it, when a Planner did.
    #[serde(default)]
    #[schema(required = true)]
    pub thread_id: Option<core_threads::ThreadId>,
    /// The external agent's grant that proposed it, when one did.
    #[serde(default)]
    #[schema(required = true)]
    pub grant_id: Option<core_grants::GrantId>,
    /// The external connection of that grant, kept on the row when proposed.
    #[serde(default)]
    #[schema(required = true)]
    pub connection_id: Option<String>,
    /// The ordinal of the conversation entry holding the card, when a Planner proposed it:
    /// the web links to it there.
    #[serde(default)]
    #[schema(required = true)]
    pub entry_ordinal: Option<i64>,
    /// When the agent that proposed it withdrew it; its status is then Superseded.
    #[serde(default)]
    #[schema(required = true)]
    pub withdrawn_at: Option<String>,
}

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
#[serde(rename_all = "snake_case")]
pub enum ElementKind {
    Table,
    Screen,
}

impl ElementKind {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::Screen => "screen",
        }
    }
}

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
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ElementContent {
    Table(TableContent),
    Screen(ScreenContent),
}

impl ElementContent {
    pub fn kind(&self) -> ElementKind {
        match self {
            Self::Table(_) => ElementKind::Table,
            Self::Screen(_) => ElementKind::Screen,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Table(table) => &table.name,
            Self::Screen(screen) => &screen.name,
        }
    }
}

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
pub struct TableContent {
    pub name: String,
    pub purpose: String,
    pub columns: Vec<TableColumn>,
}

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
pub struct TableColumn {
    pub name: String,
    /// The type as the project's language or database writes it.
    pub type_name: String,
    #[serde(default)]
    pub meaning: String,
    #[serde(default)]
    pub primary_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub references: Option<ColumnRef>,
}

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
pub struct ColumnRef {
    /// The target table's element id.
    pub table: String,
    pub column: String,
}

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
pub struct ScreenContent {
    pub name: String,
    pub purpose: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    #[serde(default)]
    pub leads_to: Vec<ScreenLink>,
}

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
pub struct ScreenLink {
    /// The target screen's element id.
    pub screen: String,
    pub when: String,
}

/// One revision of a table or screen as Design holds it.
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
pub struct DesignElement {
    pub id: String,
    pub revision: i64,
    #[schemars(with = "String")]
    pub project_id: core_projects::ProjectId,
    #[schemars(with = "String")]
    pub part_id: PartId,
    #[schemars(with = "Vec<String>")]
    pub outcomes: Vec<OutcomeId>,
    pub content: ElementContent,
    pub deleted: bool,
    /// The Planner's thread id.
    pub written_by: String,
    pub created_at: String,
}

/// A new element, or a revision of an existing id with its expected revision.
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
pub struct ElementInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub expected_revision: Option<i64>,
    #[schemars(with = "String")]
    pub part_id: PartId,
    #[schemars(with = "Vec<String>")]
    pub outcomes: Vec<OutcomeId>,
    pub content: ElementContent,
}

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
pub struct ElementDelete {
    pub id: String,
    pub expected_revision: i64,
}

/// The parts and outcome created by the test seed.
#[cfg(feature = "test-support")]
#[derive(Debug, Clone)]
pub struct ElementSeed {
    pub database: PartId,
    pub frontend: PartId,
    pub outcome: OutcomeId,
}

/// The project's effective map catalog and the kinds already present.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct MapNeeds {
    pub kinds: Vec<KindNeed>,
    pub rules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct KindNeed {
    pub kind: String,
    pub required: bool,
    pub waivable: bool,
    pub present: bool,
    pub layers: Vec<LayerNeed>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LayerNeed {
    pub id: String,
    pub role: String,
    pub required: bool,
}
