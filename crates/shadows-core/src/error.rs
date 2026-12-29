use core_db::StorageError;

impl From<core_runtime::RuntimeError> for CoreError {
    fn from(error: core_runtime::RuntimeError) -> Self {
        match error {
            core_runtime::RuntimeError::Storage(error) => error.into(),
        }
    }
}
use core_harness::OpenError;
use core_projects::DirectoryError;
use core_turns::StartError;

/// Stable codes clients pattern-match on. Never match on human text.
/// `Blocked`/`Rejected` are domain outcomes and never appear here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    ContextNotCarried,
    MapRefused,
    PermissionNotFound,
    PermissionSettled,
    PermissionOptionNotOffered,
    ExtensionNotFound,
    ExtensionNameConflict,
    /// Desktop identity was not configured; HTTP readiness only.
    RuntimeNotConfigured,
    AylulProfileNotFound,
    AylulProviderNotFound,
    ProviderInUse,
    ProfileInvalid,
    SecretNameReserved,
    SecretNameInvalid,
    SecretValueInvalid,
    SecretUnreadable,
    SecretsUnavailable,
    AylulKeyMissing,
    AylulNotConfigured,
    /// No speech provider is set up for what was asked; 409.
    SpeechNotConfigured,
    /// The speech provider refused or could not be reached; 502.
    SpeechProviderFailed,
    StageBlocked,
    /// A decision revision is not the latest, or not proposed; 409.
    DecisionStale,
    /// A decision text is empty or too long; 422.
    InvalidDecision,
    // These codes are only carried by MCP until the elements HTTP surface ships.
    #[serde(skip_deserializing)]
    InvalidElement,
    #[serde(skip_deserializing)]
    ElementStale,
    HarnessStartFailed,
    ProcessSpawnFailed,
    ProcessTerminationFailed,
    RuntimeStopping,
    StorageUnavailable,
    StorageConstraintViolation,
    CommandConflict,
    InvalidCommand,
    InvalidCursor,
    /// The file list changed since the cursor's page; 409.
    InventoryStale,
    PathInvalid,
    PathNotFound,
    PathNotADirectory,
    PathAccessDenied,
    PathAlreadyExists,
    PathUnavailable,
    OriginRefused,
    /// The thread's harness is listed but not runnable.
    HarnessUnavailable,
    /// A project's language server could not answer a question; the text says how
    /// it stands (running but silent, failed with its last error line, not startable).
    LanguageServerUnavailable,
    /// A model, mode or effort the session does not offer, or a mode outside
    /// Shadows' policy.
    SettingNotOffered,
    /// The project does not allow this mode.
    ModeNotAllowed,
    /// The thread already ran a turn on its harness.
    HarnessLocked,
    /// The thread has a turn running.
    ThreadBusy,
    /// The waiting message was already sent or removed; 404.
    QueuedMessageGone,
    /// An executor's notice is not removed from the queue; 409.
    QueuedNoticeKept,
    /// Fork from anything but the last completed entry.
    ForkPointNotSupported,
    /// A change to a frozen plan version; 409.
    WorkflowFrozenImmutable,
    /// Plan validation failed; the answer lists each problem; 422.
    WorkflowValidationFailed,
    /// `expected_revision` is stale; the answer carries the current
    /// revision; 409.
    RevisionConflict,
    /// A project that holds a planning thread is not removed; 409.
    ProjectHasThreads,
    /// An MCP call outside its grant's thread or project. MCP tool
    /// results only: no HTTP route answers it.
    GrantScope,
    /// An MCP grant unknown, or revoked while its call was in flight.
    /// MCP tool results only: no HTTP route answers it.
    GrantInvalid,
    /// A request names a protocol version this Core does not serve; 400, with the
    /// versions it does.
    ProtocolUnsupported,
    /// An HTTP request ran past its route's deadline; 504. HTTP only: no
    /// service returns it.
    RequestTimeout,
    /// An HTTP request found no free slot to run in; 503 with `Retry-After`.
    /// HTTP only: no service returns it.
    RequestBusy,
}

/// The one failure a service returns, in words no adapter owns.
/// Each adapter maps it to its own shape — `Failure` for HTTP, `Refusal` for
/// MCP — and the codes and texts clients see stay exactly what they were.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("permission request is unknown")]
    PermissionNotFound,
    #[error("permission request is settled")]
    PermissionSettled,
    #[error("permission option was not offered")]
    PermissionOptionNotOffered,
    #[error("{message}")]
    ValidationFailed {
        message: String,
        problems: Vec<String>,
    },
    #[error("a new version needs its reason")]
    ReasonMissing,
    #[error("{0}")]
    Unavailable(String),
    #[error("extension not found")]
    ExtensionNotFound,
    #[error("extension name is already in use")]
    ExtensionNameConflict,
    #[error("AYLUL agent not found: {0}")]
    AylulProfileNotFound(String),
    #[error("AYLUL provider not found: {0}")]
    AylulProviderNotFound(String),
    #[error("provider is used by: {0}")]
    ProviderInUse(String),
    #[error("invalid profile: {0}")]
    ProfileInvalid(String),
    #[error("{message}")]
    ProfileInvalidField { field: String, message: String },
    #[error("reserved environment name: {0}")]
    SecretNameReserved(String),
    #[error("invalid environment variable name: {0}")]
    SecretNameInvalid(String),
    #[error("invalid environment variable value for {0}")]
    SecretValueInvalid(String),
    #[error("cannot decrypt {0}; replace it in Settings")]
    SecretUnreadable(String),
    #[error("encrypted environment storage is unavailable")]
    SecretsUnavailable,
    #[error("no key is saved for {0}: add it in Settings, Providers")]
    AylulKeyMissing(String),
    #[error("AYLUL is not configured")]
    AylulNotConfigured,
    #[error(transparent)]
    Storage(StorageError),
    #[error(transparent)]
    Start(#[from] StartError),
    #[error(transparent)]
    Directory(#[from] DirectoryError),
    /// The project's directory cannot be run in; the text is the reason.
    #[error("{0}")]
    ProjectDirectoryUnusable(String),
    #[error("the harness could not start: {0}")]
    HarnessStartFailed(String),
    #[error("the {0} harness is not available yet")]
    HarnessUnavailable(String),
    /// `detail`, when given, is the harness's own refusal.
    #[error("{what} {id} is not offered")]
    SettingNotOffered {
        what: String,
        id: String,
        detail: Option<String>,
    },
    #[error("this project does not allow the {0} mode")]
    ModeNotAllowed(String),
    #[error("the daemon is stopping")]
    RuntimeStopping,
    #[error("the turn's process tree could not be terminated")]
    TerminationFailed,
    /// A refusal whose code and exact text a service writes, as the MCP tools do today.
    #[error("{message}")]
    Refused { code: ErrorCode, message: String },
}

impl From<StorageError> for CoreError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<OpenError> for CoreError {
    fn from(e: OpenError) -> Self {
        match e {
            OpenError::Env(e) => e.into(),
            OpenError::Secrets(error) => error.into(),
            OpenError::Provider(error) => error.into(),
            OpenError::Person(error) => error.into(),
            OpenError::Agent(error) => error.into(),
            OpenError::Storage(e) => CoreError::Storage(e),
            OpenError::Start(reason) => CoreError::HarnessStartFailed(reason),
            OpenError::Workspace(reason) => CoreError::ProjectDirectoryUnusable(reason),
        }
    }
}

impl From<sqlx::Error> for CoreError {
    fn from(error: sqlx::Error) -> Self {
        StorageError::from(error).into()
    }
}
impl From<serde_json::Error> for CoreError {
    fn from(error: serde_json::Error) -> Self {
        StorageError::from(error).into()
    }
}

impl CoreError {
    /// Classifies a failure independently of its transport envelope.
    pub fn code(&self) -> ErrorCode {
        let e = self;
        match e {
            CoreError::PermissionNotFound => ErrorCode::PermissionNotFound,
            CoreError::PermissionSettled => ErrorCode::PermissionSettled,
            CoreError::PermissionOptionNotOffered => ErrorCode::PermissionOptionNotOffered,
            CoreError::ValidationFailed { .. } => ErrorCode::WorkflowValidationFailed,
            CoreError::ReasonMissing | CoreError::Unavailable(_) => ErrorCode::StorageUnavailable,
            CoreError::ExtensionNotFound => ErrorCode::ExtensionNotFound,
            CoreError::ExtensionNameConflict => ErrorCode::ExtensionNameConflict,
            CoreError::AylulProfileNotFound(_) => ErrorCode::AylulProfileNotFound,
            CoreError::AylulProviderNotFound(_) => ErrorCode::AylulProviderNotFound,
            CoreError::ProviderInUse(_) => ErrorCode::ProviderInUse,
            CoreError::ProfileInvalid(_) | CoreError::ProfileInvalidField { .. } => {
                ErrorCode::ProfileInvalid
            }
            CoreError::SecretNameReserved(_) => ErrorCode::SecretNameReserved,
            CoreError::SecretNameInvalid(_) => ErrorCode::SecretNameInvalid,
            CoreError::SecretValueInvalid(_) => ErrorCode::SecretValueInvalid,
            CoreError::SecretUnreadable(_) => ErrorCode::SecretUnreadable,
            CoreError::SecretsUnavailable => ErrorCode::SecretsUnavailable,
            CoreError::AylulKeyMissing(_) => ErrorCode::AylulKeyMissing,
            CoreError::AylulNotConfigured => ErrorCode::AylulNotConfigured,
            CoreError::Storage(error) | CoreError::Start(StartError::Storage(error)) => match error
            {
                StorageError::CommandConflict => ErrorCode::CommandConflict,
                StorageError::NotFound(_) => ErrorCode::InvalidCommand,
                StorageError::RevisionConflict { .. } => ErrorCode::RevisionConflict,
                StorageError::Constraint(_) | StorageError::TransitionConflict { .. } => {
                    ErrorCode::StorageConstraintViolation
                }
                StorageError::Unavailable(_)
                | StorageError::Migration(_)
                | StorageError::Json(_)
                | StorageError::Database(_) => ErrorCode::StorageUnavailable,
            },
            CoreError::Refused { code, .. } => *code,
            CoreError::Start(StartError::RuntimeStopping) | CoreError::RuntimeStopping => {
                ErrorCode::RuntimeStopping
            }
            CoreError::Directory(d) => Self::directory_code(d),
            CoreError::ProjectDirectoryUnusable(_) => ErrorCode::PathNotFound,
            CoreError::HarnessStartFailed(_) => ErrorCode::HarnessStartFailed,
            CoreError::HarnessUnavailable(_) => ErrorCode::HarnessUnavailable,
            CoreError::SettingNotOffered { .. } => ErrorCode::SettingNotOffered,
            CoreError::ModeNotAllowed(_) => ErrorCode::ModeNotAllowed,
            CoreError::TerminationFailed => ErrorCode::ProcessTerminationFailed,
        }
    }

    fn directory_code(e: &DirectoryError) -> ErrorCode {
        match e {
            DirectoryError::NotAbsolute(_)
            | DirectoryError::NotUtf8
            | DirectoryError::InvalidName { .. } => ErrorCode::PathInvalid,
            DirectoryError::AlreadyExists(_) => ErrorCode::PathAlreadyExists,
            DirectoryError::NotFound(_) => ErrorCode::PathNotFound,
            DirectoryError::NotADirectory(_) => ErrorCode::PathNotADirectory,
            DirectoryError::AccessDenied(_) => ErrorCode::PathAccessDenied,
            DirectoryError::Unavailable { .. } => ErrorCode::PathUnavailable,
        }
    }
}

impl From<core_secrets::SecretsError> for CoreError {
    fn from(error: core_secrets::SecretsError) -> Self {
        use core_secrets::SecretsError;
        match error {
            SecretsError::NameReserved(name) => Self::SecretNameReserved(name),
            SecretsError::NameInvalid(name) => Self::SecretNameInvalid(name),
            SecretsError::ValueInvalid(name) => Self::SecretValueInvalid(name),
            SecretsError::Unreadable(name) => Self::SecretUnreadable(name),
            SecretsError::Unavailable | SecretsError::MasterKeyUnavailable(_) => {
                Self::SecretsUnavailable
            }
            SecretsError::Storage(error) => Self::Storage(error),
        }
    }
}

impl From<project_environment::EnvironmentError> for CoreError {
    fn from(error: project_environment::EnvironmentError) -> Self {
        use project_environment::EnvironmentError as E;
        let code = match error {
            E::Secrets(error) => return error.into(),
            E::Storage(error) => return error.into(),
            E::Grants(error) => return error.into(),
            E::Stopping => return Self::RuntimeStopping,
            E::NoDirectory => {
                return Self::ProjectDirectoryUnusable(
                    "the project's directory is missing or no longer a directory".into(),
                );
            }
            E::Stale { .. } => ErrorCode::RevisionConflict,
            E::Invalid(_) | E::NoCommand(_) => ErrorCode::InvalidCommand,
            E::NotStarted(_) => ErrorCode::ProcessSpawnFailed,
        };
        Self::Refused {
            code,
            message: error.to_string(),
        }
    }
}

impl From<core_providers::ProvidersError> for CoreError {
    fn from(error: core_providers::ProvidersError) -> Self {
        use core_providers::ProvidersError;
        match error {
            ProvidersError::NotFound(slug) => Self::AylulProviderNotFound(slug),
            ProvidersError::InvalidProfile(message) => Self::ProfileInvalid(message),
            ProvidersError::InvalidField { field, message } => {
                Self::ProfileInvalidField { field, message }
            }
            ProvidersError::KeyMissing(slug) => Self::AylulKeyMissing(slug),
            error @ ProvidersError::Unreachable { .. } => {
                Self::HarnessStartFailed(error.to_string())
            }
            ProvidersError::Secrets(error) => error.into(),
            ProvidersError::Storage(error) => error.into(),
        }
    }
}

impl From<core_projects::ProjectsError> for CoreError {
    fn from(error: core_projects::ProjectsError) -> Self {
        use core_projects::ProjectsError;
        match error {
            ProjectsError::Directory(error) => Self::Directory(error),
            ProjectsError::SettingNotOffered { what, id, detail } => {
                Self::SettingNotOffered { what, id, detail }
            }
            ProjectsError::Storage(error) => Self::Storage(error),
        }
    }
}

impl From<core_usage::UsageError> for CoreError {
    fn from(error: core_usage::UsageError) -> Self {
        match error {
            core_usage::UsageError::InvalidPeriod => {
                Self::ProfileInvalid("invalid usage period".into())
            }
            core_usage::UsageError::UnknownTimeZone => {
                Self::ProfileInvalid("unknown time zone".into())
            }
            core_usage::UsageError::Storage(error) => Self::Storage(error),
        }
    }
}

impl From<core_person::PersonError> for CoreError {
    fn from(error: core_person::PersonError) -> Self {
        use core_person::PersonError;
        match error {
            PersonError::EmptyPatch => Self::ProfileInvalid("person patch has no fields".into()),
            PersonError::InvalidName => Self::ProfileInvalid("invalid person name".into()),
            PersonError::NameTooLong => Self::ProfileInvalid("person name is too long".into()),
            PersonError::InvalidLanguage => Self::ProfileInvalid("invalid language tag".into()),
            PersonError::Storage(error) => Self::Storage(error),
        }
    }
}

impl From<core_instructions::InstructionsError> for CoreError {
    fn from(error: core_instructions::InstructionsError) -> Self {
        match error {
            core_instructions::InstructionsError::Storage(error) => Self::Storage(error),
        }
    }
}

impl From<core_standards::StandardsError> for CoreError {
    fn from(error: core_standards::StandardsError) -> Self {
        match error {
            core_standards::StandardsError::InvalidAdditions(message)
            | core_standards::StandardsError::Invalid(message)
            | core_standards::StandardsError::InvalidException(message) => Self::Refused {
                code: ErrorCode::InvalidCommand,
                message,
            },
            core_standards::StandardsError::Grants(error) => error.into(),
            core_standards::StandardsError::Storage(error) => Self::Storage(error),
        }
    }
}

impl From<codebase::CodebaseError> for CoreError {
    fn from(error: codebase::CodebaseError) -> Self {
        use codebase::CodebaseError;
        match error {
            CodebaseError::InvalidCommand(message) => Self::Refused {
                code: ErrorCode::InvalidCommand,
                message,
            },
            CodebaseError::GrantScope(message) => Self::Refused {
                code: ErrorCode::GrantScope,
                message,
            },
            CodebaseError::InventoryStale => Self::Refused {
                code: ErrorCode::InventoryStale,
                message: error.to_string(),
            },
            CodebaseError::LanguageServer(message) => Self::Refused {
                code: ErrorCode::LanguageServerUnavailable,
                message,
            },
            CodebaseError::Projects(error) => error.into(),
            CodebaseError::Storage(error) => Self::Storage(error),
        }
    }
}

impl From<core_agents::AgentsError> for CoreError {
    fn from(error: core_agents::AgentsError) -> Self {
        use core_agents::AgentsError;
        match error {
            AgentsError::NotFound(slug) => Self::AylulProfileNotFound(slug),
            AgentsError::ProviderInUse(names) => Self::ProviderInUse(names),
            AgentsError::Invalid(reason) => Self::ProfileInvalid(reason),
            AgentsError::NotConfigured => Self::AylulNotConfigured,
            AgentsError::Provider(error) => error.into(),
            AgentsError::Secrets(error) => error.into(),
            AgentsError::Projects(error) => error.into(),
            AgentsError::Storage(error) => error.into(),
        }
    }
}

impl From<core_extensions::ExtensionsError> for CoreError {
    fn from(error: core_extensions::ExtensionsError) -> Self {
        use core_extensions::ExtensionsError;
        match error {
            ExtensionsError::NotFound => Self::ExtensionNotFound,
            ExtensionsError::InvalidNative(message) => Self::Refused {
                code: ErrorCode::InvalidCommand,
                message,
            },
            ExtensionsError::ListingMoved => Self::Refused {
                code: ErrorCode::InvalidCursor,
                message: error.to_string(),
            },
            ExtensionsError::NativeConflict => Self::Refused {
                code: ErrorCode::RevisionConflict,
                message: error.to_string(),
            },
            ExtensionsError::NameConflict => Self::ExtensionNameConflict,
            ExtensionsError::Invalid(reason) => Self::ProfileInvalid(reason),
            ExtensionsError::NotConfigured => Self::AylulNotConfigured,
            ExtensionsError::Agent(error) => error.into(),
            ExtensionsError::Secrets(error) => error.into(),
            ExtensionsError::Storage(error) => error.into(),
        }
    }
}

impl From<core_speech::SpeechError> for CoreError {
    fn from(error: core_speech::SpeechError) -> Self {
        use core_speech::SpeechError;
        let code = match &error {
            SpeechError::Invalid(_) => ErrorCode::InvalidCommand,
            SpeechError::NotConfigured | SpeechError::LiveNotConfigured => {
                ErrorCode::SpeechNotConfigured
            }
            SpeechError::Provider(_) => ErrorCode::SpeechProviderFailed,
            SpeechError::Secrets(_) | SpeechError::Storage(_) => {
                return match error {
                    SpeechError::Secrets(error) => error.into(),
                    SpeechError::Storage(error) => error.into(),
                    _ => unreachable!("only owner errors are passed on"),
                };
            }
        };
        Self::Refused {
            code,
            message: error.to_string(),
        }
    }
}

impl From<core_threads::ThreadsError> for CoreError {
    fn from(error: core_threads::ThreadsError) -> Self {
        use core_threads::ThreadsError;
        let code = match error {
            ThreadsError::HarnessLocked => ErrorCode::HarnessLocked,
            ThreadsError::ForkPointNotSupported => ErrorCode::ForkPointNotSupported,
            ThreadsError::InvalidCommand(message) => {
                return Self::Refused {
                    code: ErrorCode::InvalidCommand,
                    message,
                };
            }
            ThreadsError::InvalidProfile(message) => return Self::ProfileInvalid(message),
            ThreadsError::Projects(error) => return error.into(),
            ThreadsError::Agent(error) => return error.into(),
            ThreadsError::Storage(error) => return error.into(),
        };
        Self::Refused {
            code,
            message: error.to_string(),
        }
    }
}

impl From<core_grants::GrantsError> for CoreError {
    fn from(error: core_grants::GrantsError) -> Self {
        use core_grants::GrantsError;
        let code = match error {
            GrantsError::GrantInvalid => ErrorCode::GrantInvalid,
            GrantsError::GrantScope => ErrorCode::GrantScope,
            GrantsError::GrantScopeMessage(message) => {
                return Self::Refused {
                    code: ErrorCode::GrantScope,
                    message,
                };
            }
            GrantsError::Storage(error) => return error.into(),
        };
        Self::Refused {
            code,
            message: error.to_string(),
        }
    }
}

impl From<core_operations::OperationsError> for CoreError {
    fn from(error: core_operations::OperationsError) -> Self {
        use core_operations::OperationsError;
        match error {
            OperationsError::ThreadBusy => Self::Refused {
                code: ErrorCode::ThreadBusy,
                message: "the thread has a turn running".into(),
            },
            OperationsError::Threads(error) => error.into(),
            OperationsError::Storage(error) => error.into(),
        }
    }
}

impl From<core_harness::HarnessError> for CoreError {
    fn from(error: core_harness::HarnessError) -> Self {
        use core_harness::HarnessError;
        match error {
            HarnessError::PermissionNotFound => Self::PermissionNotFound,
            HarnessError::PermissionSettled => Self::PermissionSettled,
            HarnessError::PermissionOptionNotOffered => Self::PermissionOptionNotOffered,
            HarnessError::AylulProfileNotFound(value) => Self::AylulProfileNotFound(value),
            HarnessError::AylulKeyMissing(value) => Self::AylulKeyMissing(value),
            HarnessError::ProfileInvalid(value) => Self::ProfileInvalid(value),
            HarnessError::SecretNameReserved(value) => Self::SecretNameReserved(value),
            HarnessError::HarnessStartFailed(value) => Self::HarnessStartFailed(value),
            HarnessError::ProjectDirectoryUnusable(value) => Self::ProjectDirectoryUnusable(value),
            HarnessError::HarnessUnavailable(value) => Self::HarnessUnavailable(value),
            HarnessError::ModeNotAllowed(value) => Self::ModeNotAllowed(value),
            HarnessError::AylulNotConfigured => Self::AylulNotConfigured,
            HarnessError::SecretsUnavailable => Self::SecretsUnavailable,
            HarnessError::SettingNotOffered { what, id, detail } => {
                Self::SettingNotOffered { what, id, detail }
            }
            HarnessError::ThreadBusy => Self::Refused {
                code: ErrorCode::ThreadBusy,
                message: "the thread has a turn running".into(),
            },
            HarnessError::InvalidCommand(message) | HarnessError::ImagesUnsupported(message) => {
                Self::Refused {
                    code: ErrorCode::InvalidCommand,
                    message,
                }
            }
            HarnessError::Agents(error) => error.into(),
            HarnessError::Extensions(error) => error.into(),
            HarnessError::Grants(error) => error.into(),
            HarnessError::Instructions(error) => error.into(),
            HarnessError::Operations(error) => error.into(),
            HarnessError::Person(error) => error.into(),
            HarnessError::Projects(error) => error.into(),
            HarnessError::Providers(error) => error.into(),
            HarnessError::Secrets(error) => error.into(),
            HarnessError::Threads(error) => error.into(),
            HarnessError::Storage(error) => error.into(),
        }
    }
}

impl From<core_design::DesignError> for CoreError {
    fn from(error: core_design::DesignError) -> Self {
        use core_design::DesignError;
        match error {
            DesignError::MapRefused(refusal) => Self::Refused {
                code: ErrorCode::MapRefused,
                message: refusal.to_string(),
            },
            DesignError::StageBlocked(message) => Self::Refused {
                code: ErrorCode::StageBlocked,
                message,
            },
            DesignError::InvalidCommand(message) => Self::Refused {
                code: ErrorCode::InvalidCommand,
                message,
            },
            DesignError::GrantScope(message) => Self::Refused {
                code: ErrorCode::GrantScope,
                message,
            },
            DesignError::InvalidDecision(message) => Self::Refused {
                code: ErrorCode::InvalidDecision,
                message,
            },
            DesignError::DecisionStale(message) => Self::Refused {
                code: ErrorCode::DecisionStale,
                message,
            },
            DesignError::InvalidElement(message) => Self::Refused {
                code: ErrorCode::InvalidElement,
                message,
            },
            DesignError::ElementStale(message) => Self::Refused {
                code: ErrorCode::ElementStale,
                message,
            },
            DesignError::ReasonMissing => Self::ReasonMissing,
            DesignError::Grants(error) => error.into(),
            DesignError::Storage(error) => error.into(),
        }
    }
}

impl From<core_plans::PlansError> for CoreError {
    fn from(error: core_plans::PlansError) -> Self {
        use core_plans::PlansError;
        let message = error.to_string();
        match error {
            PlansError::PlanInvalid(problems) => Self::ValidationFailed {
                message,
                problems: problems.into_iter().map(|p| p.message).collect(),
            },
            PlansError::ReasonMissing => Self::ReasonMissing,
            PlansError::NotLatestVersion(_) => Self::Unavailable(message),
            PlansError::WorkflowFrozen => Self::Refused {
                code: ErrorCode::WorkflowFrozenImmutable,
                message,
            },
            PlansError::GrantScope(message) => Self::Refused {
                code: ErrorCode::GrantScope,
                message,
            },
            PlansError::OutsideGrant => Self::Refused {
                code: ErrorCode::GrantScope,
                message,
            },
            PlansError::GrantInvalid => Self::Refused {
                code: ErrorCode::GrantInvalid,
                message,
            },
            PlansError::LanguageServer(message) => Self::Refused {
                code: ErrorCode::LanguageServerUnavailable,
                message,
            },
            PlansError::Design(error) => error.into(),
            PlansError::Projects(error) => error.into(),
            PlansError::Storage(error) => error.into(),
            PlansError::PlanLinkInvalid(_)
            | PlansError::TaskNotInPlan(_)
            | PlansError::PlanArchived(_)
            | PlansError::InvalidCommand(_) => Self::Refused {
                code: ErrorCode::InvalidCommand,
                message,
            },
        }
    }
}

impl From<core_turns::TurnsError> for CoreError {
    fn from(error: core_turns::TurnsError) -> Self {
        use core_turns::TurnsError;
        let message = error.to_string();
        match error {
            TurnsError::ThreadBusy => Self::Refused {
                code: ErrorCode::ThreadBusy,
                message,
            },
            TurnsError::QueuedMessageGone => Self::Refused {
                code: ErrorCode::QueuedMessageGone,
                message,
            },
            TurnsError::QueuedNoticeKept => Self::Refused {
                code: ErrorCode::QueuedNoticeKept,
                message,
            },
            TurnsError::RuntimeStopping => Self::RuntimeStopping,
            TurnsError::TerminationFailed => Self::TerminationFailed,
            TurnsError::InvalidCommand(message) => Self::Refused {
                code: ErrorCode::InvalidCommand,
                message,
            },
            TurnsError::HarnessStartFailed(message) => Self::HarnessStartFailed(message),
            TurnsError::SettingNotOffered { what, id, detail } => {
                Self::SettingNotOffered { what, id, detail }
            }
            TurnsError::ModeNotAllowed(mode) => Self::ModeNotAllowed(mode),
            TurnsError::Start(error) => error.into(),
            TurnsError::Harness(error) => error.into(),
            TurnsError::Plans(error) => error.into(),
            TurnsError::Projects(error) => error.into(),
            TurnsError::Threads(error) => error.into(),
            TurnsError::Instructions(error) => error.into(),
            TurnsError::Standards(error) => error.into(),
            TurnsError::Storage(error) => error.into(),
        }
    }
}

impl From<core_project_lifecycle::ProjectLifecycleError> for CoreError {
    fn from(error: core_project_lifecycle::ProjectLifecycleError) -> Self {
        match error {
            core_project_lifecycle::ProjectLifecycleError::ProjectHasThreads => Self::Refused {
                code: ErrorCode::ProjectHasThreads,
                message: "the project has planning threads; it cannot be removed".into(),
            },
            core_project_lifecycle::ProjectLifecycleError::Projects(error) => error.into(),
            core_project_lifecycle::ProjectLifecycleError::Storage(error) => error.into(),
        }
    }
}

impl From<project_intake::ProjectIntakeError> for CoreError {
    fn from(error: project_intake::ProjectIntakeError) -> Self {
        use core_intake::IntakeError;
        use project_intake::ProjectIntakeError as E;
        let message = error.to_string();
        match error {
            E::Invalid(_) | E::Record(IntakeError::Invalid(_)) => Self::Refused {
                code: ErrorCode::InvalidCommand,
                message,
            },
            E::NotOffered(_) => Self::Refused {
                code: ErrorCode::SettingNotOffered,
                message,
            },
            E::Record(IntakeError::NotYet(_)) => Self::Refused {
                code: ErrorCode::StageBlocked,
                message,
            },
            E::Record(IntakeError::Storage(error)) | E::Storage(error) => error.into(),
            E::Projects(error) => error.into(),
            E::Code(error) => error.into(),
            E::CodeRecord(error) => error.into(),
            E::Standards(error) => error.into(),
            E::Grants(error) => error.into(),
            E::Harness(error) => error.into(),
        }
    }
}

/// The state's refusal is its inner owner's; an unknown part is the request's.
impl From<project_state::ProjectStateError> for CoreError {
    fn from(error: project_state::ProjectStateError) -> Self {
        use core_runs::RunsError;
        use project_state::ProjectStateError;
        match error {
            ProjectStateError::UnknownPart(message) => Self::Refused {
                code: ErrorCode::InvalidCommand,
                message,
            },
            ProjectStateError::ConflictingSelectors => Self::Refused {
                code: ErrorCode::InvalidCommand,
                message: ProjectStateError::ConflictingSelectors.to_string(),
            },
            ProjectStateError::Storage(error) => error.into(),
            ProjectStateError::Design(error) => error.into(),
            ProjectStateError::Plans(error) => error.into(),
            ProjectStateError::Standards(error) => error.into(),
            ProjectStateError::Turns(error) => error.into(),
            ProjectStateError::Runs(RunsError::Storage(error)) => error.into(),
            ProjectStateError::Runs(RunsError::Grants(error)) => error.into(),
            ProjectStateError::Runs(RunsError::Code(error)) => error.into(),
            ProjectStateError::Runs(other) => Self::Refused {
                code: ErrorCode::InvalidCommand,
                message: other.to_string(),
            },
            ProjectStateError::CodeRecord(error) => error.into(),
        }
    }
}

/// A bad topic is the request's; Design's refusal and storage are their own.
impl From<code_record::CodeRecordError> for CoreError {
    fn from(error: code_record::CodeRecordError) -> Self {
        use code_record::CodeRecordError;
        match error {
            CodeRecordError::InvalidTopic(message) => Self::Refused {
                code: ErrorCode::InvalidCommand,
                message,
            },
            CodeRecordError::Design(error) => error.into(),
            CodeRecordError::Code(error) => error.into(),
            CodeRecordError::Standards(error) => error.into(),
            CodeRecordError::Storage(error) => error.into(),
        }
    }
}

impl From<core_events::EventsError> for CoreError {
    fn from(error: core_events::EventsError) -> Self {
        match error {
            core_events::EventsError::Projects(error) => error.into(),
            core_events::EventsError::Storage(error) => error.into(),
        }
    }
}
