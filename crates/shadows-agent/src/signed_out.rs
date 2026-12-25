//! One job: the words a failure carries when its CLI's account is signed out.

/// Each connection learns it from its provider's code (ACP's `auth_required`, Codex's
/// `unauthorized`) and marks the reason it answers; whoever keeps that reason asks here.
pub struct SignedOut;

impl SignedOut {
    /// ACP's own words for its `auth_required` code, so the reasons recorded before
    /// Codex's were marked read the same way.
    const MARK: &str = "Authentication required";

    /// `said` as a reason that `is_told_in` finds.
    pub(crate) fn reason(said: &str) -> String {
        if Self::is_told_in(said) {
            said.to_owned()
        } else {
            format!("{}: {said}", Self::MARK)
        }
    }

    /// Whether a failure's reason says the account is signed out.
    pub fn is_told_in(reason: &str) -> bool {
        reason.contains(Self::MARK)
    }
}
