//! One job: whether a CLI's sign-in works.
//!
//! The CLI's own yes is no proof: it gives one for an expired sign-in left in its folder. What
//! proves it is a turn the provider answered, so the two are read together and a sign-in no turn
//! has shown yet is unknown.
use core_operations::{OperationId, StopCause};
use shadows_agent::{AccountKey, CliAccount, SignInMethod};

use crate::{Harness, HarnessError};

/// How many of the CLI's turns are looked through for one that shows it.
const TURNS: u32 = 50;

/// The account a CLI is signed in to, and whether that sign-in works.
#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct SignedInAccount {
    /// An opaque key, null when no stable account is known.
    #[schema(required)]
    pub account: Option<AccountKey>,
    pub sign_in: SignIn,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct SignIn {
    pub state: SignInState,
    /// Whether the CLI says it holds a sign-in; null when it did not answer.
    #[schema(required)]
    pub stored: Option<bool>,
    #[schema(required)]
    pub how: Option<SignInMethod>,
    /// When the provider last answered a turn on it, if no refusal came after.
    #[schema(required)]
    pub worked_at: Option<String>,
    /// When the provider last refused a turn for it, if none was answered after.
    #[schema(required)]
    pub refused_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SignInState {
    /// The CLI holds a sign-in and the provider answered a turn on it.
    SignedIn,
    /// The CLI holds none.
    SignedOut,
    /// The CLI did not say, no turn has shown its sign-in to work, or the last one was refused.
    Unknown,
}

/// What one turn showed of the sign-in it ran on.
enum Shown {
    Worked(String),
    Refused(String),
}

impl Harness {
    /// The account `kind` is signed in to and whether that sign-in works, asked of the CLI now,
    /// at most 5 seconds. It starts no turn, spends nothing and writes nothing.
    pub async fn signed_in_account(&self, kind: &str) -> Result<SignedInAccount, HarnessError> {
        let said = self.cli_account(kind).await;
        let shown = match said.stored {
            Some(true) => self.shown_by_turns(kind, said.key.as_ref()).await?,
            Some(false) | None => None,
        };
        Ok(SignedInAccount {
            sign_in: Self::judged(&said, shown),
            account: said.key,
        })
    }

    fn judged(said: &CliAccount, shown: Option<Shown>) -> SignIn {
        let state = match (said.stored, &shown) {
            (Some(false), _) => SignInState::SignedOut,
            (Some(true), Some(Shown::Worked(_))) => SignInState::SignedIn,
            _ => SignInState::Unknown,
        };
        let (worked_at, refused_at) = match shown {
            Some(Shown::Worked(at)) => (Some(at), None),
            Some(Shown::Refused(at)) => (None, Some(at)),
            None => (None, None),
        };
        SignIn {
            state,
            stored: said.stored,
            how: said.how,
            worked_at,
            refused_at,
        }
    }

    /// What the turn that ended last showed of `account`, of those that show anything.
    async fn shown_by_turns(
        &self,
        kind: &str,
        account: Option<&AccountKey>,
    ) -> Result<Option<Shown>, HarnessError> {
        let mut turns = self.store.latest_turns_on(kind, TURNS).await?;
        turns.retain(
            |turn| !matches!((account, &turn.account), (Some(now), Some(then)) if now != then),
        );
        let ids: Vec<_> = (turns.iter())
            .map(|turn| OperationId::from_recorded(turn.operation.clone()))
            .collect();
        let records = self.operations.records(&ids).await?;
        let ended = records.into_iter().filter_map(|record| {
            // A command the CLI answers itself completes too, and reaches no provider.
            let answered = turns
                .iter()
                .any(|turn| turn.model_answered && turn.operation == record.id.as_str());
            let worked = match record.stop_cause() {
                Some(StopCause::SignIn) => false,
                // Told of an account the provider knows.
                Some(StopCause::Limit) => true,
                None if answered && record.status_kind == "Completed" => true,
                _ => return None,
            };
            record.finished_at.map(|at| (at, worked))
        });
        Ok(ended.max().map(|(at, worked)| match worked {
            true => Shown::Worked(at),
            false => Shown::Refused(at),
        }))
    }
}
