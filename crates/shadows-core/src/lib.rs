mod app;
pub use core_extensions::{AccessChange, AccessEdit, AccessSaved, NativeAccess, SavedGrant};
pub use core_extensions::{ChangeState, NativeChange, NativeReceipt};
pub use core_extensions::{CodexPluginSwitch, LeftOut, NativeOpening};
pub use core_extensions::{NativeAction, NativeDetail, NativeRole};
pub use core_extensions::{
    NativeCli, NativeFilter, NativeItem, NativeOrder, NativePage, NativeProfiles, NativeStatus,
    NativeTab,
};
pub use core_runs::PlanUsage;
pub use core_runs::{AuthorReport, AuthorWait, ResultPhase, WaitOutcome};
pub use core_runs::{
    Branch, BranchAct, BranchChange, PlanBranch, PlanChoices, ProjectBranches, ProjectBranching,
};
pub use core_runs::{Chooser, ExecutorChoice, ExecutorInput};
pub use core_runs::{LastRecheck, RecheckBegan, RecheckCounts};
pub use core_runs::{LiveAttempt, ProjectExecution};
pub use core_runs::{ProjectRecheck, RecheckFailure, RecheckNotice};
pub use core_runs::{RecheckOutput, RecheckRow, RecheckWatch};
pub use core_runtime::RuntimeError;
pub use core_threads::OfferedScreen;
pub use core_threads::{DesignOrigin, DesignTaskRef, ScreenScope};
pub use core_turns::SetDesignTargets;
pub use core_turns::{CreateThread, DesignHandoff, HandoffResult};
pub use core_turns::{
    DesignPage, DesignTarget, ProjectRole, RoleCatalog, RoleChoice, TargetFilter, TaskEvidence,
};
mod error;
mod live;
pub use core_project_lifecycle::ProjectLifecycle;
#[cfg(feature = "test-support")]
pub mod testing;
pub use core_grants::{ApprovalRequest, ApprovedBy, Approver, PlannerApprover, Writer};

// The public surface: the application, its failure, the
// services, and every type an adapter names or serializes. Storage, the
// sessions, the live-turn registry and the runtime are private to the crate;
// tests reach what they need through `testing`, under `test-support`.
#[cfg(feature = "test-support")]
pub use app::CoreParts;
pub use app::{AppCore, StartConfig};
pub use codebase::{
    ActiveHold, Asker, CodeSymbol, Codebase, CodebaseConfig, IndexState, ProjectLink,
    ProjectStatus, Skipped, SymbolMatch, SymbolQuery,
};
// `StorageError`, `StartError` and `DirectoryError` are what `CoreError`
// carries, which each adapter maps.
pub use core_agents::{Agent, AgentEngine, AgentInput, AgentWorkspace, Agents, AgentsError};
pub use core_db::Actor;
pub use core_db::StorageError;
#[cfg(feature = "test-support")]
pub use core_design::ElementSeed;
pub use core_design::{
    AgreementContent, AgreementId, AgreementIssue, AgreementParty, AgreementRole, AgreementState,
    AgreementVersion, AgreementWriter, ContractHead, Design, DesignAnchor, DesignChange,
    DesignRevision, KindNeed, LayerNeed, MapAction, MapMisfit, MapNeeds, MapProposal, MapPropose,
    Outcome, OutcomeContent, OutcomeId, OutcomePage, Part, PartContent, PartId, PartLayer,
    PartPage, PartWaiver, ProposedPart, ProposedWaiver, Stage, StageView, VisionContent,
    VisionField, VisionItem, VisionView, WorkspaceView,
};
pub use core_design::{
    Alternative, Cardinality, ColumnRef, DesignElement, ElementContent, ElementDelete,
    ElementInput, ElementKind, FlowContent, FlowError, ScreenContent, ScreenLink, TableColumn,
    TableContent, TableRelation, TechnologyContent,
};
pub use core_design::{
    Analysis, AnalysisArea, ApprovalItem, ApprovalOutcome, AreaReadiness, AreaState,
    PendingApproval, Relation,
};
pub use core_design::{
    AnsweredItem, AnsweredOutcome, DecisionInput, DecisionRecord, DecisionState, Waiting,
    WaitingItem,
};
pub use core_design::{DeclineOutcome, DeclineTarget, Finding, MapRefusal};
pub use core_design::{
    Density, Identity, IdentityBrief, IdentityContent, IdentityImage, IdentityInput, IdentityType,
    IdentityView, LowContrast,
};
pub use core_design::{
    FileLines, MockupAction, MockupDigest, MockupFile, MockupFileContent, MockupFileInput,
    MockupNotes, MockupPage, MockupPageText, MockupQuery, MockupRegion, MockupRevision,
    MockupSaved, MockupSummary, MockupToken, RevisionDigest, SaveMockup,
};
pub use core_design::{ProposalStatus, VisionAction, VisionProposal, VisionPropose};
pub use core_design::{ProposedOutcome, RoadmapAction, RoadmapProposal, RoadmapPropose};
pub use core_events::{
    Delivery, Events, StoredEvent, StreamControlError, StreamItem, StreamKey, StreamLease,
    StreamPayload, StreamTarget, Subscription,
};
pub use core_extensions::{
    AgentExtensions, AgentItem, AgentTools, DesignerExtensions, ExtensionKind, ExtensionLibrary,
    Extensions, ExtensionsError, Item, McpInput, McpItem, McpTool, ToolRule, ToolRuleEntry,
};
pub use core_grants::{ExternalConnection, ExternalConnectionId, IssuedExternalConnection};
pub use core_grants::{Grant, GrantId, GrantKind, Grants, GrantsError};
pub use core_harness::{
    AylulConfig, AylulUsageSnapshot, CarriedContext, CatalogModel, ContextSource, Forget,
    GuideTopic, Harness, HarnessCatalog, HarnessError, HarnessInfo, LeaseError, OpenError,
    OpenSession, PermissionAnswer, PermissionOption, RELAY_PATH, RememberedSettings, Role,
    RoleModel, RoleModels, WaitingPermission, model_name, provider_model_id, split_provider_model,
};
pub use core_instructions::{DesignerInstructions, Instructions, InstructionsVersion};
pub use core_messages::{
    Address, Group, GroupId, Member, Message, MessageKind, MessagesError, Speaker,
};
pub use core_operations::{
    OperationId, OperationRecord, Operations, OperationsError, ReconcileReport, Transition,
};
pub use core_person::{Person, PersonPatch, PersonSettings, Theme};
pub use core_plans::UiSignal;
pub use core_plans::{
    AcceptanceItem, AgreementBinding, AgreementParticipantImpact, AgreementPartyReview,
    AgreementReview, Approved, BindingParticipant, ContractValue, DesignOp, DraftReadiness,
    DraftStart, DraftStarted, EditOutcome, FileAction, FileWork, Focus, LastEdit, Link, LinkKind,
    LinkedTask, MapLink, MapPlan, OutcomeView, PartView, Place, Plan, PlanContent, PlanEdit,
    PlanId, PlanListing, PlanMap, PlanOp, PlanShow, PlanShown, PlanState, PlanTask, PlanVersions,
    Plans, Problem, SymbolKind, SymbolWork, TaskCheck, TaskContent, TaskContract, TaskId,
    TaskParent, TaskPreview, VersionLine, WorkflowId, WorkflowState, WrittenBy,
};
pub use core_plans::{
    ConsumerRef, ContractFacts, ContractSelector, ContractSource, ContractTarget, ContractUse,
    ElementAction, ElementPin, ProducedOutput, ResolvedContract,
};
pub use core_projects::{
    DirectoryEntry, DirectoryError, DirectoryListing, Project, ProjectId, Projects, ToolAccess,
};
pub use core_providers::{
    ListedModel, PresetRegion, Provider, ProviderInput, ProviderModel, ProviderModelInput,
    ProviderPreset, ProviderTest, ProviderTestOutcome, Providers, RelayRequest, SavedProviderTest,
    TestRefusal,
};
pub use core_runtime::{RuntimeInstanceId, StopKind};
pub use core_secrets::{EnvEntry, KeySource, SecretKey, Secrets, SecretsError};
pub use core_speech::{
    LiveBriefing, LiveCall, LiveVoice, MAX_AUDIO_BYTES, Speech, SpeechAudio, SpeechChoice,
    SpeechError, SpeechLanguage, SpeechProvider, SpeechProviderId, SpeechProviderInput,
    SpeechService, SpeechTest,
};
pub use core_threads::{
    Attachment, AttachmentId, AttachmentRef, DesignOfferId, DesignScreenRef, DesignSessionOffer,
    EntryRef, MAX_IMAGE_BYTES, OperationRef, PlanningThread, TaskRef, ThreadEntry, ThreadEntryId,
    ThreadEntryKind, ThreadId, Threads, WorkflowRef,
};
pub use core_turns::{
    Asked, BegunBy, ChangeNoter, InvocationView, Notice, Operation, QuestionId, QuestionOption,
    Queued, QueuedMessage, QueuedMessageId, SendTurn, SentNow, StartError, Turns,
};
pub use core_usage::{ModelUsage, ProviderUsage, Usage, UsageReport};
pub use error::{CoreError, ErrorCode};
// `Harness`'s session methods answer `shadows-agent`'s `SessionChoices`, which
// `shadows-http` serializes. Re-exported so no adapter depends on
// `shadows-agent`; adapters serialize the same schema name.
pub use shadows_agent::choices::SessionChoices;
pub use shadows_agent::events::LimitCut;
pub use shadows_agent::events::{CallKind, CallStatus, DiffHunk, DiffLine, DiffOp, ToolCallCard};
pub use shadows_agent::events::{TodoItem, TodoListCard, TodoStatus, ToolLive};
pub use shadows_agent::profile::ClaudeProfile;
pub use shadows_agent::{AccountKey, ToolCallDetail};

pub use core_standards::{
    AdditionalPart, BaseStandards, EffectiveStandards, Enforce, ExceptionInput, ExceptionState,
    Held, LayerRef, LayerSpec, NewerVersion, PartKind, Presence, ProjectStructure, StandardRule,
    Standards, StandardsAdditions, StandardsAdditionsVersion, Structure, StructureChange,
    StructureChoice, StructureContent, StructureCreate, StructureException, StructureName,
    StructureProposal, StructureProposalStatus, StructurePropose, StructureRef, StructureSave,
    StructureSummary, StructureUser, StructureVersion, VersionRef,
};

/// Application error translation for the existing validation entry point.
pub fn validate_env_name(name: &str) -> Result<(), CoreError> {
    Secrets::validate_env_name(name).map_err(Into::into)
}

pub use core_providers::ProvidersError;

pub use core_projects::ProjectsError;

pub use core_usage::UsageError;

pub use core_person::PersonError;

pub use core_instructions::InstructionsError;

pub use core_standards::StandardsError;

pub use codebase::{
    AddedServer, CodebaseError, InventoryEntry, InventoryKind, InventoryPage, InventoryQuery,
    InventoryState, LspAnswer, LspOperation, LspQuestion, ServerState, ServerStatus, SourcePage,
    Survey,
};

pub use core_threads::{EntryPage, EntryWindow, ThreadsError};

pub use core_design::DesignError;

pub use core_plans::PlansError;

pub use core_turns::TurnsError;

pub use core_project_lifecycle::ProjectLifecycleError;

pub use core_events::EventsError;

pub use project_state::{
    Actor as NextActor, AgentStateView, ElementGap, ElementView, Galaxy, GalaxyLink, GalaxyNode,
    GalaxyProject, GalaxyRef, LinkRole, NextStep, NodeState, OutcomeDelivery, OutcomePlanProgress,
    OutcomeProgress, PartDetail, PartState, PlanProgress, PlanTasks, ProjectState,
    ProjectStateError, ProjectStateView, ScopeAccess, StateCounts, TaskCounts, TaskLine,
};

pub use core_intake::{
    AreaReport, ChoiceAdvice, CodeFinding, FlowRead, IntakeArea, IntakeChoice, IntakeError,
    IntakeLeft, IntakeReport, IntakeState, IntakeView, LayerPlace, NamedAt, ReaderChoice,
    ReadingState, StructureCandidate, StructureFit, TechnologyRead,
};
pub use project_intake::{
    CandidateInput, Intake, IntakeChoose, IntakeChosen, IntakeNotice, IntakeStart, IntakeWrite,
    ProjectIntakeError,
};

pub use code_record::{
    BuildState, CodeFile, CodeHit, CodeOutline, CodeRecord, CodeRecordError, CodeSymbols,
    Confirmation, ElementEntry, ElementState, ElementTask, FileEntry, FileTask, FolderCount, Live,
    OutlineFile, OwnedSymbol, Owner, Rank, SymbolEntry, UseLine, UsesLive, Violation, Violations,
    WhereAnswer, WhereEntry,
};

pub use core_design::{
    LayerName, LayoutLayer, LayoutPart, OwnedVia, PathOwner, ProjectLayout, RuleText,
};

pub use core_plans::{ContextPlan, ContextStandards, TaskContext, TaskPart, TaskPath};

pub use core_plans::DecisionPin;
pub use core_plans::PhaseDependency;
pub use core_plans::{LinkedPhase, PhaseEndpoint};
pub use core_plans::{Phase, PhaseId, PhaseInput, PhaseRef};

pub use core_plans::{SplitBy, SplitPart, SplitProposal, TaskLabel, TaskSplit};
pub use core_runs::AttemptChanges;
pub use core_runs::{
    Attempt, AttemptId, AttemptState, RecoverReport, Runs, RunsError, TaskProgress, TaskRun,
};
pub use core_runs::{AttemptBrief, ReportedCheck, ReportedOutcome, StartAnswer};
pub use core_runs::{AttemptFile, AttemptNotice, DoneMark, FileDiff, Need, ReadyGroup, ReadyTask};
pub use core_runs::{ClosingCheck, ClosingRun};
pub use core_runs::{ConflictDelivery, ConflictEvidence, ConflictInput, TaskConflict};
pub use core_runs::{PlannedScope, ProducerStatus, TaskAnswer, TaskQuestion};

pub use core_runs::AttemptChecks;
pub use core_runs::{AttemptOrigin, CheckOutcome, CheckResult};

pub use core_extensions::{AddOn, AddOnChoice, AddOnRole, ProjectAddOns};
pub use core_runs::{AgentMessage, AgentMessageId, AgentMessageState, AgentReplyNotice};
pub use project_environment::{
    CommandKind, CommandLine, Environment, EnvironmentContent, EnvironmentError, EnvironmentEvent,
    EnvironmentSource, EnvironmentSuggestion, EnvironmentView, RunCommand, RunOutput, RunState,
    RunView, SetupScripts, TerminalFrame, TerminalView, TerminalViewer, Variable,
};
