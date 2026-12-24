//! One job: sending a session's model request to a saved provider.
//!
//! The session holds a pass of Shadows, never the key: an agent can print its own environment,
//! and what it prints becomes an entry. The key is added here, on the way out.
use super::{Providers, ProvidersError};
use reqwest::header::{self, HeaderMap, HeaderName, HeaderValue};
use std::time::Duration;

/// One request of a session's CLI, as its adapter received it.
pub struct RelayRequest {
    pub method: reqwest::Method,
    /// The path under the provider's base URL and its query: `/v1/messages?beta=true`.
    pub path: String,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

/// The provider's answer, its body still arriving.
pub type RelayAnswer = reqwest::Response;

/// What belongs to one connection, or to the session's pass, and never travels on.
const NOT_FORWARDED: [HeaderName; 10] = [
    header::AUTHORIZATION,
    HeaderName::from_static("x-api-key"),
    header::HOST,
    header::CONTENT_LENGTH,
    header::CONNECTION,
    header::TRANSFER_ENCODING,
    header::ACCEPT_ENCODING,
    header::COOKIE,
    header::ORIGIN,
    header::UPGRADE,
];

impl Providers {
    pub(super) fn relay_client() -> reqwest::Client {
        // A reply streams for as long as the model works, so only the connection is bounded.
        // No redirect: it would carry the key to an address nobody saved.
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(15))
            .build()
            .expect("the relay's client has no configurable part that can fail")
    }

    /// Sends `request` to `slug` with its stored key and answers what it says, body unread.
    pub async fn relay(
        &self,
        slug: &str,
        request: RelayRequest,
    ) -> Result<RelayAnswer, ProvidersError> {
        let provider = self.store.get(slug).await?;
        let key = self
            .secrets
            .resolve_provider_key(slug)
            .await?
            .ok_or_else(|| ProvidersError::KeyMissing(slug.into()))?;
        let url = format!(
            "{}{}",
            provider.base_url.trim_end_matches('/'),
            request.path
        );
        let mut headers = request.headers;
        for name in &NOT_FORWARDED {
            headers.remove(name);
        }
        let unusable = || ProvidersError::KeyMissing(slug.into());
        let anthropic = provider.base_url.trim_end_matches('/') == "https://api.anthropic.com";
        // Anthropic takes its API keys in `x-api-key` alone; the others document a bearer token,
        // and a gateway of the person's own may read either.
        if anthropic || Self::preset_at(&provider.base_url).is_none() {
            let mut value = HeaderValue::from_str(&key).map_err(|_| unusable())?;
            value.set_sensitive(true);
            headers.insert("x-api-key", value);
        }
        if !anthropic {
            let mut value =
                HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| unusable())?;
            value.set_sensitive(true);
            headers.insert(header::AUTHORIZATION, value);
        }
        self.relay
            .request(request.method, url)
            .headers(headers)
            .body(request.body)
            .send()
            .await
            .map_err(|error| ProvidersError::Unreachable {
                provider: provider.name,
                reason: error.without_url().to_string(),
            })
    }
}
