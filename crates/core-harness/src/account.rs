//! One job: which account each CLI is signed in to.
//!
//! A login changes outside Shadows, in a terminal, so the CLI is asked. A session
//! reads its login when it opens: one opened under another account is closed and
//! resumed before a turn, and a turn is always counted for the account it runs on.
use std::time::Duration;

use shadows_agent::connection::ManagedConnection;
use shadows_agent::{AccountKey, CliAccount, acp::PermissionPolicy, policy};

use super::sessions::{LeaseError, OpenError, OpenSession, Sessions};
use crate::{Harness, HarnessError};
use core_threads::ThreadId;

/// How long a CLI has to name its account; later than this it is unknown.
const ACCOUNT_BOUND: Duration = Duration::from_secs(5);

impl Harness {
    /// The account `kind` is signed in to, asked of the CLI now, at most 5 seconds.
    /// `None` when it has no stable account or did not say. It writes nothing, since a GET
    /// asks it: the account last seen is the one a session last opened or ran a turn on.
    pub async fn current_account(&self, kind: &str) -> Option<AccountKey> {
        self.cli_account(kind).await.key
    }

    /// What `kind` says of its sign-in, within the same bound; nothing for a harness with none.
    pub(super) async fn cli_account(&self, kind: &str) -> CliAccount {
        if ![policy::CLAUDE_CODE, policy::CODEX].contains(&kind) {
            return CliAccount::default();
        }
        self.sessions.cli_account(kind).await
    }

    /// Signs `kind` in to `account` as a person does in a terminal.
    #[cfg(feature = "test-support")]
    pub fn sign_in_for_test(&self, kind: &str, account: Option<AccountKey>) {
        let stored = account.is_some().then_some(true);
        let key = account;
        self.cli_says_for_test(
            kind,
            CliAccount {
                stored,
                how: None,
                key,
            },
        );
    }

    #[cfg(feature = "test-support")]
    pub fn cli_says_for_test(&self, kind: &str, account: CliAccount) {
        let mut signed_in = self.sessions.signed_in.lock().unwrap();
        signed_in.insert(kind.into(), account);
    }
}

impl Sessions {
    #[cfg(feature = "test-support")]
    fn test_account(&self, kind: &str) -> Option<CliAccount> {
        self.signed_in.lock().unwrap().get(kind).cloned()
    }

    pub(super) async fn signed_in(&self, kind: &str) -> Option<AccountKey> {
        self.cli_account(kind).await.key
    }

    /// Asks the CLI on a process of its own.
    async fn cli_account(&self, kind: &str) -> CliAccount {
        #[cfg(feature = "test-support")]
        if let Some(account) = self.test_account(kind) {
            return account;
        }
        let asked = async {
            match kind {
                policy::CODEX => self.codex_account().await,
                _ => self.adapter.account().await,
            }
        };
        let answered = tokio::time::timeout(ACCOUNT_BOUND, asked)
            .await
            .unwrap_or_else(|_| {
                tracing::warn!(kind, "harness.account_timeout");
                None
            });
        answered.unwrap_or_default()
    }

    async fn codex_account(&self) -> Option<CliAccount> {
        let checked = self.codex_checked().await.ok()?;
        let spec = self
            .config
            .codex
            .as_ref()?
            .catalog_spec(&self.config.catalog_root)
            .ok()?;
        // Dropped at the bound, the handle ends the process.
        let mut handle = shadows_process::spawn(spec).ok()?;
        let connection = ManagedConnection::open(
            &mut handle,
            Some(&checked.version),
            PermissionPolicy::Refuse,
            |_| {},
        )
        .await
        .ok()?;
        let account = connection.account().await;
        let _ = Self::stop_handle(&mut handle).await;
        account
    }

    /// The account an open session's next work would run on: Codex answers on the
    /// session's own connection, Claude's CLI beside it. An AYLUL session's never moves.
    pub(super) async fn account_now(&self, opened: &OpenSession) -> Option<AccountKey> {
        if opened.aylul_usage.is_some() {
            return opened.account.clone();
        }
        let ManagedConnection::Codex(connection) = opened.connection() else {
            return self.signed_in(policy::CLAUDE_CODE).await;
        };
        #[cfg(feature = "test-support")]
        if let Some(account) = self.test_account(policy::CODEX) {
            return account.key;
        }
        let answered = tokio::time::timeout(ACCOUNT_BOUND, connection.account()).await;
        answered.ok().flatten().and_then(|account| account.key)
    }

    /// Keeps the account `kind` was last seen signed in to; the empty key is unknown.
    pub(super) async fn saw_account(&self, kind: &str, account: Option<&AccountKey>) {
        let store = super::store::HarnessStore::with_storage(self.storage.clone());
        if let Err(error) = store.see_account(kind, account).await {
            tracing::error!(%error, kind, "harness.account_not_kept");
        }
    }

    /// Opens the thread's session for a turn. One already open under another known
    /// account is closed and resumed, so the CLI reads the new login; an unknown
    /// account, then or now, says nothing and keeps the process.
    pub(super) async fn open_for_turn(
        &self,
        thread: &ThreadId,
        has_images: bool,
    ) -> Result<OpenSession, OpenError> {
        let Some(before) = self.live_opened(thread).await else {
            return self.open_with_images(thread, has_images).await;
        };
        let (opened, now) = tokio::join!(
            self.open_with_images(thread, has_images),
            self.account_now(&before)
        );
        let opened = opened?;
        if opened.generation != before.generation || opened.aylul_usage.is_some() {
            return Ok(opened);
        }
        let kind = match opened.connection() {
            ManagedConnection::Codex(_) => policy::CODEX,
            ManagedConnection::Acp(_) => policy::CLAUDE_CODE,
        };
        self.saw_account(kind, now.as_ref()).await;
        match (&opened.account, &now) {
            (Some(then), Some(now)) if then != now => {}
            _ => return Ok(opened),
        }
        // Held as a turn holds it, so a setting change in flight finishes first.
        match self.lease_events(thread, &opened).await {
            Ok(_) | Err(LeaseError::Closed) => {}
            Err(LeaseError::Busy) => return Err(HarnessError::ThreadBusy.into()),
        }
        tracing::info!(thread_id = %thread, "sessions.account_changed");
        self.terminate_adapter(thread, &opened)
            .await
            .map_err(|error| OpenError::Start(error.to_string()))?;
        self.open_with_images(thread, has_images).await
    }
}
