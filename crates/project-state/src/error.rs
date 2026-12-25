//! One job: the refusals of the project's state.

#[derive(Debug, thiserror::Error)]
pub enum ProjectStateError {
    /// The asked part is not in the project's approved map.
    #[error("{0}")]
    UnknownPart(String),
    /// Both a part and an outcome were asked in full.
    #[error("ask for one part or one outcome, not both")]
    ConflictingSelectors,
    #[error(transparent)]
    Storage(#[from] core_db::StorageError),
    #[error(transparent)]
    Projects(#[from] core_projects::ProjectsError),
    #[error(transparent)]
    Design(#[from] core_design::DesignError),
    #[error(transparent)]
    Plans(#[from] core_plans::PlansError),
    #[error(transparent)]
    Runs(#[from] core_runs::RunsError),
    #[error(transparent)]
    CodeRecord(#[from] code_record::CodeRecordError),
    #[error(transparent)]
    Grants(#[from] core_grants::GrantsError),
    #[error(transparent)]
    Threads(#[from] core_threads::ThreadsError),
    #[error(transparent)]
    Agents(#[from] core_agents::AgentsError),
    #[error(transparent)]
    Messages(#[from] core_messages::MessagesError),
}
