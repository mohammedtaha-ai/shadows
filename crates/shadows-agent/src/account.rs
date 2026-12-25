//! One job: what a CLI says of the account it is signed in to.
//!
//! The key tells two accounts apart and names neither: it is a hash, so no email
//! is stored, logged or served.
use serde_json::Value;
use sha2::{Digest, Sha256};

/// A CLI's own word on its sign-in. A yes is no proof that the provider still takes it: Claude
/// Code gives it for an expired sign-in left in its folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliAccount {
    /// Whether it holds a sign-in Shadows can run it on; `None` when it did not say.
    pub stored: Option<bool>,
    pub how: Option<SignInMethod>,
    /// `None` when the sign-in has no stable identity.
    pub key: Option<AccountKey>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SignInMethod {
    Subscription,
    ApiKey,
    /// Another service keeps the credentials, such as a cloud account.
    Elsewhere,
}

impl CliAccount {
    /// From `claude auth status --json`.
    pub fn from_claude_status(stdout: &str) -> Self {
        let status: Value = serde_json::from_str(stdout).unwrap_or_default();
        let stored = status["loggedIn"].as_bool();
        let provider = status["apiProvider"].as_str();
        let how = match (provider, status["authMethod"].as_str()) {
            _ if stored != Some(true) => None,
            (Some("firstParty"), Some("claude.ai")) => Some(SignInMethod::Subscription),
            (Some("firstParty"), Some("api_key" | "api_key_helper")) => Some(SignInMethod::ApiKey),
            (Some("firstParty") | None, _) => None,
            (Some(_), _) => Some(SignInMethod::Elsewhere),
        };
        Self {
            stored,
            how,
            key: AccountKey::from_claude_status(stdout),
        }
    }

    /// From the result of Codex's `account/read`. Shadows runs Codex on a ChatGPT account
    /// alone, so any other kind is no sign-in to it.
    pub fn from_codex_account(answer: &Value) -> Self {
        let stored = match answer["account"]["type"].as_str() {
            Some(kind) => Some(kind == "chatgpt"),
            None => answer["requiresOpenaiAuth"].as_bool().map(|_| false),
        };
        Self {
            stored,
            how: (stored == Some(true)).then_some(SignInMethod::Subscription),
            key: AccountKey::from_codex_account(answer),
        }
    }
}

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
    fn a_cli_says_whether_it_holds_a_sign_in_and_which() {
        use SignInMethod::{ApiKey, Elsewhere, Subscription};
        let status = |on: bool, method: &str, provider: &str| {
            json!({"loggedIn": on, "authMethod": method, "apiProvider": provider}).to_string()
        };
        for (said, stored, how) in [
            (status(false, "none", "firstParty"), Some(false), None),
            (
                status(true, "claude.ai", "firstParty"),
                Some(true),
                Some(Subscription),
            ),
            (
                status(true, "api_key", "firstParty"),
                Some(true),
                Some(ApiKey),
            ),
            (
                status(true, "third_party", "bedrock"),
                Some(true),
                Some(Elsewhere),
            ),
            ("Not logged in".into(), None, None),
        ] {
            let read = CliAccount::from_claude_status(&said);
            assert_eq!((read.stored, read.how), (stored, how), "{said}");
        }
        for (account, stored) in [
            (json!({"type": "chatgpt"}), true),
            (json!({"type": "apiKey"}), false),
            (Value::Null, false),
        ] {
            let answer = json!({"account": account, "requiresOpenaiAuth": true});
            assert_eq!(CliAccount::from_codex_account(&answer).stored, Some(stored));
        }
        assert_eq!(CliAccount::from_codex_account(&Value::Null).stored, None);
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
