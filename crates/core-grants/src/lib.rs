//! Grant authorization, approval provenance and draft references.

mod approver;
mod error;
mod model;
mod writer;
pub use approver::{ApprovalRequest, ApprovedBy, Approver, ExternalApprover, PlannerApprover};
pub use error::GrantsError;
pub use writer::Writer;
mod approval;
mod external;
mod store;
#[cfg(feature = "test-support")]
mod testing;
mod tools;

use std::sync::Arc;

pub use external::{ExternalConnection, ExternalConnectionId, IssuedExternalConnection};
#[cfg(feature = "test-support")]
pub use model::IssuedGrant;
pub use model::{Grant, GrantId, GrantKind, TaskScope, Token};

use core_db::Storage;
use core_projects::ProjectId;

/// Grants: what storage holds, and the `/mcp` address a `claude mcp add`
/// line names.
#[derive(Clone)]
pub struct Grants {
    store: store::GrantsStore,
    /// `http://<bound address>/mcp`.
    mcp_url: String,
}

impl Grants {
    pub fn new(storage: Arc<Storage>, mcp_url: String) -> Self {
        Self {
            store: store::GrantsStore::with_storage(storage),
            mcp_url,
        }
    }

    /// The token of an `Authorization` header's value `Bearer <token>`: the
    /// scheme's case does not matter (RFC 9110), the token is trimmed, and an
    /// empty token is none. `/mcp` and the external wait both read it here.
    pub fn bearer(authorization: Option<&str>) -> Option<&str> {
        let (scheme, token) = authorization?.split_once(' ')?;
        let token = token.trim();
        (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
    }

    /// Project identity comes from the authenticated thread, never from a tool argument.
    pub async fn design_origin(
        &self,
        grant: &Grant,
    ) -> Result<Option<core_threads::DesignOrigin>, GrantsError> {
        if grant.kind != GrantKind::Designer {
            return Ok(None);
        }
        self.store.design_origin(grant).await.map(Some)
    }
    /// Resolves a bearer by its hash; unknown or revoked tokens return none.
    pub async fn authorize(&self, token: &str) -> Result<Option<Grant>, GrantsError> {
        Ok(self.store.grant_for_token(token).await?)
    }
    /// Whether `grant`, as a request authenticated it, is still the live grant
    /// `tx` reads: a caller rechecks it after awaited work, inside its own read
    /// or write.
    pub async fn check_live_in(tx: &mut core_db::Tx, grant: &Grant) -> Result<(), GrantsError> {
        store::GrantsStore::check_live_in(tx, grant).await
    }
    /// Revokes every live thread and executor grant during startup; project grants survive.
    pub async fn revoke_thread_grants(&self) -> Result<u64, GrantsError> {
        Ok(self.store.revoke_all_thread_grants().await?)
    }
}

impl Grants {
    pub async fn issue_thread_grant_in(
        conn: &mut sqlx::SqliteConnection,
        project: &ProjectId,
        thread: &core_threads::ThreadId,
    ) -> Result<(Grant, model::Token), core_db::StorageError> {
        store::GrantsStore::issue_thread_grant_in(conn, project, thread).await
    }
    /// The grant of one executor session, bound to one task.
    pub async fn issue_executor_grant_in(
        conn: &mut sqlx::SqliteConnection,
        project: &ProjectId,
        thread: &core_threads::ThreadId,
        scope: TaskScope,
    ) -> Result<(Grant, model::Token), core_db::StorageError> {
        store::GrantsStore::issue_executor_grant_in(conn, project, thread, scope).await
    }
    /// The grant of one reader's session: it only looks at the project, and reports.
    pub async fn issue_reader_grant_in(
        conn: &mut sqlx::SqliteConnection,
        project: &ProjectId,
        thread: &core_threads::ThreadId,
    ) -> Result<(Grant, model::Token), core_db::StorageError> {
        store::GrantsStore::issue_reader_grant_in(conn, project, thread).await
    }
    /// The grant of one conversation with the person's assistant; `project` is the one that
    /// holds its conversations.
    pub async fn issue_assistant_grant_in(
        conn: &mut sqlx::SqliteConnection,
        project: &ProjectId,
        thread: &core_threads::ThreadId,
    ) -> Result<(Grant, model::Token), core_db::StorageError> {
        store::GrantsStore::issue_assistant_grant_in(conn, project, thread).await
    }
    pub async fn revoke_thread_grant(&self, id: &GrantId) -> Result<(), core_db::StorageError> {
        self.store.revoke_thread_grant(id).await
    }
}

#[cfg(test)]
mod tests {
    use super::Grants;

    #[test]
    fn a_bearer_header_is_parsed_once() {
        assert_eq!(Grants::bearer(Some("Bearer x")), Some("x"));
        assert_eq!(Grants::bearer(Some("bearer  x ")), Some("x"));
        assert_eq!(Grants::bearer(Some("Basic x")), None);
        assert_eq!(Grants::bearer(Some("Bearer ")), None);
        assert_eq!(Grants::bearer(None), None);
    }
}
