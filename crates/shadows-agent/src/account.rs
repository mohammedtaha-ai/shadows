//! One job: the key of the account a CLI is signed in to.
//!
//! The key tells two accounts apart and names neither: it is a hash, so no email
//! is stored, logged or served.
use serde_json::Value;
use sha2::{Digest, Sha256};

/// An opaque key of one account of one CLI.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(transparent)]
pub struct AccountKey(String);

impl AccountKey {
    /// From `claude auth status --json`. A subscription alone has a stable identity:
    /// an API key or a cloud provider is no account, and neither is half an answer.
    pub fn from_claude_status(stdout: &str) -> Option<AccountKey> {
        let status: Value = serde_json::from_str(stdout).ok()?;
        let subscription = status["authMethod"] == "claude.ai"
            && status["apiProvider"] == "firstParty"
            && status["loggedIn"] != false;
        if !subscription {
            return None;
        }
        Self::hashed(
            crate::policy::CLAUDE_CODE,
            [&status["email"], &status["orgId"]],
        )
    }

    /// From the result of Codex's `account/read`: the user and the workspace the work
    /// is billed to. The workspace's name may change, so it is not part of the key.
    pub fn from_codex_account(answer: &Value) -> Option<AccountKey> {
        if answer["account"]["type"] != "chatgpt" {
            return None;
        }
        Self::hashed(
            crate::policy::CODEX,
            [
                &answer["userId"],
                &answer["workspaceRouting"]["chatgptAccountId"],
            ],
        )
    }

    /// An AYLUL thread's account is its provider, whose slug names no person.
    pub fn of_provider(slug: &str) -> AccountKey {
        Self(slug.to_owned())
    }

    /// The key as a store kept it; the empty text is the unknown account.
    pub fn from_recorded(key: String) -> Option<AccountKey> {
        (!key.is_empty()).then_some(Self(key))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn hashed(kind: &str, parts: [&Value; 2]) -> Option<AccountKey> {
        let mut hash = Sha256::new();
        hash.update(kind);
        for part in parts {
            let part = part.as_str().map(str::trim).filter(|p| !p.is_empty())?;
            hash.update([0]);
            hash.update(part);
        }
        Some(Self(format!("{:x}", hash.finalize())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn claude(email: &str, org: &str) -> String {
        json!({"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty",
            "email": email, "orgId": org, "orgName": "Home"})
        .to_string()
    }

    fn codex(user: &str, workspace: &str, name: &str) -> Value {
        json!({"account": {"type": "chatgpt", "email": "a@example.com", "planType": "plus"},
            "requiresOpenaiAuth": true, "userId": user,
            "workspaceRouting": {"chatgptAccountId": workspace, "workspaceName": name}})
    }

    #[test]
    fn two_accounts_have_two_keys() {
        let claude = |email, org| AccountKey::from_claude_status(&claude(email, org)).unwrap();
        let first = claude("a@example.com", "org-1");
        assert_ne!(first, claude("a@example.com", "org-2"));
        assert_ne!(first, claude("b@example.com", "org-1"));
        assert_eq!(first, claude("a@example.com", "org-1"));
        let codex =
            |user, space, name| AccountKey::from_codex_account(&codex(user, space, name)).unwrap();
        let first = codex("user-1", "space-1", "");
        assert_ne!(first, codex("user-1", "space-2", ""));
        assert_eq!(first, codex("user-1", "space-1", "Renamed"));
    }

    #[test]
    fn an_account_without_a_stable_id_is_unknown() {
        let good: Value = serde_json::from_str(&claude("a@example.com", "org-1")).unwrap();
        for (field, value) in [
            ("authMethod", json!("api_key")),
            ("apiProvider", json!("bedrock")),
            ("email", Value::Null),
            ("orgId", Value::Null),
            ("orgId", json!("")),
        ] {
            let mut status = good.clone();
            status[field] = value;
            let key = AccountKey::from_claude_status(&status.to_string());
            assert_eq!(key, None, "{field}");
        }
        let good = codex("user-1", "space-1", "");
        for (at, value) in [
            ("/account", json!({"type": "apiKey"})),
            ("/account", Value::Null),
            ("/userId", Value::Null),
            ("/workspaceRouting", Value::Null),
        ] {
            let mut answer = good.clone();
            *answer.pointer_mut(at).unwrap() = value;
            assert_eq!(AccountKey::from_codex_account(&answer), None, "{at}");
        }
    }

    #[test]
    fn a_key_never_holds_the_email() {
        let key = AccountKey::from_claude_status(&claude("someone@example.com", "org-1")).unwrap();
        assert!(!format!("{key:?}").contains("someone"));
        assert_eq!(key.as_str().len(), 64);
        assert_eq!(serde_json::to_value(&key).unwrap(), json!(key.as_str()));
    }

    #[test]
    fn signed_out_and_unreadable_are_no_account() {
        let signed_out = r#"{"loggedIn":false,"authMethod":"none","apiProvider":"firstParty"}"#;
        for status in [signed_out, "", "Not logged in", "[]"] {
            assert_eq!(AccountKey::from_claude_status(status), None, "{status}");
        }
        assert_eq!(AccountKey::from_codex_account(&Value::Null), None);
    }
}
