/// SQLite assigns sequence numbers while holding the write lock, so journal
/// sequence order equals commit order. Other backends must preserve this guarantee.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct EventCursor(pub i64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StreamKey {
    Thread(core_threads::ThreadId),
    Project(core_projects::ProjectId),
    Recheck(String),
    /// A project's commands: what runs, and what each prints.
    Environment(core_projects::ProjectId),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamTarget {
    pub key: StreamKey,
    /// Chosen by the client, so one connection can follow a key from two positions.
    pub view: u64,
    pub generation: u64,
    pub after: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndedTurn {
    pub seq: i64,
    pub thread_id: core_threads::ThreadId,
    pub operation_id: core_operations::OperationId,
    pub outcome: EndedOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndedOutcome {
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}
