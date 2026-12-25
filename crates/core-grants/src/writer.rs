use crate::GrantId;
use core_db::Actor;
use core_threads::ThreadId;
/// The authenticated principal recorded for each write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Writer {
    Person,
    /// The internal Planner of `thread`, holding `grant`. Its principal is the
    /// thread, not the grant: the grant is replaced whenever an adapter opens,
    /// and a retry after a resume must still find the first result.
    Planner {
        thread: ThreadId,
        grant: GrantId,
    },
    /// The designer of `thread`: it writes the project's design, never its map, roadmap or plans.
    Designer {
        thread: ThreadId,
        grant: GrantId,
    },
    /// An external agent holding a project grant.
    External {
        grant: GrantId,
    },
}

impl Writer {
    /// `(principal_kind, principal_id)` of the command record.
    pub fn principal(&self) -> (&'static str, String) {
        match self {
            Writer::Person => ("User", "local".to_string()),
            Writer::Planner { thread, .. } | Writer::Designer { thread, .. } => {
                ("Thread", thread.to_string())
            }
            Writer::External { grant } => ("Grant", grant.to_string()),
        }
    }

    /// The actor of the events the writer's commands append: its principal.
    pub fn actor(&self) -> Actor {
        let (kind, id) = self.principal();
        Actor {
            kind: kind.to_string(),
            id,
        }
    }
    pub fn grant(&self) -> Option<&GrantId> {
        match self {
            Writer::Person => None,
            Writer::Planner { grant, .. }
            | Writer::Designer { grant, .. }
            | Writer::External { grant } => Some(grant),
        }
    }
}

impl Writer {
    /// The writer of the project's design: the designer too, beside the agents that plan.
    pub fn of_design(grant: &super::Grant) -> Result<Self, crate::GrantsError> {
        match (&grant.kind, &grant.thread_id) {
            (super::GrantKind::Designer, Some(thread)) => Ok(Self::Designer {
                thread: thread.clone(),
                grant: grant.id.clone(),
            }),
            _ => Self::from_grant(grant, Some("thread grant needs its conversation")),
        }
    }

    pub fn from_grant(
        grant: &super::Grant,
        missing_thread_message: Option<&str>,
    ) -> Result<Self, crate::GrantsError> {
        Ok(match grant.kind {
            super::GrantKind::Project => Self::External {
                grant: grant.id.clone(),
            },
            super::GrantKind::Thread => Self::Planner {
                grant: grant.id.clone(),
                thread: grant
                    .thread_id
                    .clone()
                    .ok_or_else(|| match missing_thread_message {
                        Some(message) => crate::GrantsError::GrantScopeMessage(message.into()),
                        None => super::GrantsError::GrantScope,
                    })?,
            },
            // An executor reads its task and writes no plan.
            super::GrantKind::Executor
            | super::GrantKind::Designer
            | super::GrantKind::Reader
            | super::GrantKind::Assistant => {
                return Err(super::GrantsError::GrantScope);
            }
        })
    }
}
