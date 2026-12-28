//! One job: why a project is not taken in, or a report not kept.

#[derive(Debug, thiserror::Error)]
pub enum ProjectIntakeError {
    #[error("{0}")]
    Invalid(String),
    /// A harness, model or effort the machine does not offer.
    #[error("the reader is not offered: {0}")]
    NotOffered(String),
    #[error(transparent)]
    Record(#[from] core_intake::IntakeError),
    #[error(transparent)]
    Storage(#[from] core_db::StorageError),
    #[error(transparent)]
    Projects(#[from] core_projects::ProjectsError),
    #[error(transparent)]
    Code(#[from] codebase::CodebaseError),
    #[error(transparent)]
    CodeRecord(#[from] code_record::CodeRecordError),
    #[error(transparent)]
    Standards(#[from] core_standards::StandardsError),
    #[error(transparent)]
    Grants(#[from] core_grants::GrantsError),
    #[error(transparent)]
    Harness(#[from] core_harness::HarnessError),
}
