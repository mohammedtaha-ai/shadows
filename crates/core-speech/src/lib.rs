//! Speech: which provider hears the person and which one speaks to them. Audio passes
//! through in memory only: it is never stored and never logged.
mod catalog;
mod error;
mod live;
mod live_keys;
mod model;
mod remote;
mod store;

pub use catalog::{AudioModel, AudioModelKind, AudioRate, SpeechCatalog};
pub use error::SpeechError;
pub use live::{LiveBriefing, LiveCall, LiveVoice, LiveVoiceOption};
pub use live_keys::{LiveCut, LiveKey, LiveKeyState};
pub use model::{
    Speech, SpeechAudio, SpeechChoice, SpeechLanguage, SpeechProvider, SpeechProviderId,
    SpeechProviderInput, SpeechTest,
};
pub use remote::MAX_AUDIO_BYTES;

use core_db::{CommandContext, Storage};
use core_secrets::{Secrets, SecretsError};
use live::LiveEndpoint;
use live_keys::{StoredKey, Trouble};
use remote::Endpoint;
use std::sync::Arc;
use std::time::{Duration, Instant};
use store::SpeechStore;

const KEY_NAME: &str = "SPEECH_API_KEY";
const LIVE_SCOPE: &str = "speech/gemini";
/// All the time an opening has, inside the route's own deadline of 30 s.
const OPENING: Duration = Duration::from_secs(26);
/// The least one key gets of it while others wait for their turn.
const ONE_KEY: Duration = Duration::from_secs(8);

pub struct SpeechService {
    store: SpeechStore,
    secrets: Arc<Secrets>,
    /// Where live calls are opened.
    live_base: String,
}

impl SpeechService {
    pub fn new(storage: Arc<Storage>, secrets: Arc<Secrets>) -> Arc<Self> {
        Arc::new(Self {
            store: SpeechStore::new(storage),
            secrets,
            live_base: live::base(),
        })
    }

    /// Every provider with its settings, and the one in use for each direction.
    pub async fn speech(&self) -> Result<Speech, SpeechError> {
        let saved = self.store.providers().await?;
        let mut providers = Vec::new();
        for id in SpeechProviderId::ALL {
            let row = saved.iter().find(|p| p.id == id);
            let mut provider = row.cloned().unwrap_or_else(|| id.preset());
            provider.saved = row.is_some();
            provider.key_set = self.key_set(id).await?;
            provider.ready = if id.needs_key() {
                provider.key_set
            } else {
                provider.saved
            };
            providers.push(provider);
        }
        let choice = self.store.choice().await?;
        let ready = |id: &SpeechProviderId| providers.iter().any(|p| p.id == *id && p.ready);
        let first = SpeechProviderId::ALL.into_iter().find(|id| ready(id));
        let listen = choice.listen.filter(|id| ready(id)).or(first);
        // `browser` is a choice too: it keeps the system's voice with a provider set up.
        let speak = match choice.speak.as_deref() {
            Some("browser") => None,
            named => named
                .and_then(SpeechProviderId::parse)
                .filter(|id| ready(id))
                .or(first),
        };
        Ok(Speech {
            providers,
            listen,
            listen_wav: listen == Some(SpeechProviderId::Minimax),
            speak,
            live: self.live_voice().await?,
        })
    }

    /// The voice the person's live calls speak with.
    pub async fn choose_live_voice(
        &self,
        command_id: String,
        voice: String,
    ) -> Result<Speech, SpeechError> {
        if !live::known(&voice) {
            return Err(SpeechError::Invalid("There is no such voice.".into()));
        }
        let command = CommandContext::user(
            command_id,
            "speech.live_voice",
            serde_json::json!({ "voice": voice }),
        );
        self.store.choose_live_voice(command, voice).await?;
        self.speech().await
    }

    async fn live_voice(&self) -> Result<LiveVoice, SpeechError> {
        let now = time::OffsetDateTime::now_utc();
        let keys: Vec<_> = (self.store.live_keys().await?.iter())
            .map(|key| key.shown(now))
            .collect();
        // Without a master key no key can be read.
        let key_set = !keys.is_empty() && self.secrets.available();
        Ok(live::voice(self.store.live_voice().await?, key_set, keys))
    }

    /// Adds a key after the others.
    pub async fn add_live_key(
        &self,
        command_id: String,
        name: &str,
        value: &str,
    ) -> Result<Speech, SpeechError> {
        let name = live_keys::valid_name(name)?;
        let id = uuid::Uuid::new_v4().to_string();
        let scope = live_scope(&id);
        let value = (self.secrets).env_write(command_id.clone(), &scope, KEY_NAME, value.trim())?;
        let command = CommandContext::user(
            command_id,
            "speech.live_key.add",
            serde_json::json!({ "name": name, "value_mac": value.value_mac() }),
        );
        (self.store.add_live_key(command, id, name, scope, value)).await?;
        self.speech().await
    }

    /// Renames a key and, with `value`, replaces what it holds.
    pub async fn change_live_key(
        &self,
        command_id: String,
        id: String,
        name: &str,
        value: Option<&str>,
    ) -> Result<Speech, SpeechError> {
        let name = live_keys::valid_name(name)?;
        let scope = (self.stored(&id).await?).map_or_else(|| live_scope(&id), |k| k.secret_scope);
        let value = value
            .map(|value| {
                (self.secrets).env_write(command_id.clone(), &scope, KEY_NAME, value.trim())
            })
            .transpose()?;
        let command = CommandContext::user(
            command_id,
            "speech.live_key.change",
            serde_json::json!({
                "id": id, "name": name,
                "value_mac": value.as_ref().map(core_secrets::EnvWrite::value_mac),
            }),
        );
        (self.store.change_live_key(command, id, name, value)).await?;
        self.speech().await
    }

    pub async fn remove_live_key(&self, command_id: String, id: String) -> Result<(), SpeechError> {
        let value = (self.stored(&id).await?)
            .map(|key| (self.secrets).env_removal(command_id.clone(), &key.secret_scope, KEY_NAME))
            .transpose()?;
        let command = CommandContext::user(
            command_id,
            "speech.live_key.remove",
            serde_json::json!({ "id": id }),
        );
        self.store.remove_live_key(command, id, value).await
    }

    /// Puts the keys in the order of `ids`, which names every key once.
    pub async fn order_live_keys(
        &self,
        command_id: String,
        ids: Vec<String>,
    ) -> Result<Speech, SpeechError> {
        let command = CommandContext::user(
            command_id,
            "speech.live_key.order",
            serde_json::json!({ "ids": ids }),
        );
        self.store.order_live_keys(command, ids).await?;
        self.speech().await
    }

    /// Asks the provider about the key without spending a call, and keeps what it says.
    pub async fn test_live_key(&self, id: &str) -> Result<SpeechTest, SpeechError> {
        let key = (self.stored(id).await?).ok_or(core_db::StorageError::NotFound("live key"))?;
        let mut tested = match self.live_endpoint(&key).await? {
            Some(endpoint) => endpoint.test().await,
            None => Err(Trouble::Unreadable),
        };
        // The model's card asks nothing of ours that could be wrong.
        if tested == Err(Trouble::Rejected(400)) {
            tested = Err(Trouble::Refused);
        }
        let limited = key.shown(time::OffsetDateTime::now_utc()).state == LiveKeyState::Limited;
        let message = match tested {
            // The card is read whether or not a call is still allowed.
            Ok(()) if limited => {
                format!(
                    "{} takes the key. It is passed over until its limit ends.",
                    live::LABEL
                )
            }
            Ok(()) => format!("{} answers.", live::LABEL),
            Err(trouble) => trouble.told(&key.name),
        };
        if !(tested.is_ok() && limited) {
            self.note(&key, tested).await?;
        }
        Ok(SpeechTest {
            ok: tested.is_ok(),
            message,
        })
    }

    /// Opens a call the client joins with the pass it is given; the keys stay here. The first
    /// key that can opens it. With `cut`, it goes on from a call its key's limit cut off.
    pub async fn open_live_call(
        &self,
        briefing: LiveBriefing,
        cut: Option<LiveCut>,
    ) -> Result<LiveCall, SpeechError> {
        let now = time::OffsetDateTime::now_utc();
        if let Some(cut) = &cut
            && let Some(key) = self.stored(&cut.key).await?
        {
            let ends = live_keys::limit_ends(&cut.error, now);
            self.note(&key, Err(Trouble::Limit(ends))).await?;
        }
        let keys = self.store.live_keys().await?;
        if keys.is_empty() {
            return Err(SpeechError::LiveNotConfigured);
        }
        if !self.secrets.available() {
            return Err(SecretsError::Unavailable.into());
        }
        let voice = live::chosen(self.store.live_voice().await?);
        let (tried, passed) = live_keys::to_try(&keys, cut.as_ref(), now);
        let started = Instant::now();
        let mut troubles: Vec<(&StoredKey, Trouble)> = Vec::new();
        for (at, key) in tried.iter().enumerate() {
            let left = OPENING.saturating_sub(started.elapsed());
            let waiting = u32::try_from(tried.len() - at).unwrap_or(1);
            let share = (left / waiting).max(ONE_KEY).min(left);
            let opened = match self.live_endpoint(key).await? {
                _ if left.is_zero() => Err(Trouble::NoTime),
                None => Err(Trouble::Unreadable),
                Some(endpoint) => tokio::time::timeout(share, endpoint.open(&voice, &briefing))
                    .await
                    .unwrap_or(Err(Trouble::Unreachable)),
            };
            self.note(key, opened.as_ref().map(drop).map_err(|t| *t))
                .await?;
            match opened {
                Ok((id, socket)) => {
                    // The same request was taken with this key, so the others' were at fault.
                    for (key, trouble) in &troubles {
                        if matches!(trouble, Trouble::Rejected(_)) {
                            self.note(key, Err(Trouble::Refused)).await?;
                        }
                    }
                    return Ok(LiveCall {
                        id,
                        socket,
                        agent: briefing.agent,
                        key: key.id.clone(),
                    });
                }
                Err(trouble) => troubles.push((*key, trouble)),
            }
        }
        troubles.extend(passed);
        Err(live_keys::told(&troubles))
    }

    /// Keeps what an answer says about the key; one that says nothing about it leaves it.
    async fn note(&self, key: &StoredKey, answer: Result<(), Trouble>) -> Result<(), SpeechError> {
        let (state, until) = match answer {
            Ok(()) => (LiveKeyState::Works, None),
            Err(Trouble::Limit(until)) => (LiveKeyState::Limited, until),
            Err(Trouble::Refused) => (LiveKeyState::Refused, None),
            Err(_) => return Ok(()),
        };
        self.store.note_live_key(key, state, until).await
    }

    async fn stored(&self, id: &str) -> Result<Option<StoredKey>, SpeechError> {
        Ok((self.store.live_keys().await?.into_iter()).find(|key| key.id == id))
    }

    /// `None` when this Core cannot decrypt the key's value.
    async fn live_endpoint(&self, key: &StoredKey) -> Result<Option<LiveEndpoint>, SpeechError> {
        match self.key(&key.secret_scope).await {
            Ok(value) => Ok(value.map(|value| LiveEndpoint::new(self.live_base.clone(), value))),
            Err(SpeechError::Secrets(SecretsError::Unreadable(_))) => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub async fn save(
        &self,
        command_id: String,
        id: SpeechProviderId,
        input: SpeechProviderInput,
    ) -> Result<Speech, SpeechError> {
        let input = id.validated(input)?;
        let command = CommandContext::user(
            command_id,
            "speech.save",
            serde_json::json!({ "id": id, "input": input }),
        );
        self.store.save(command, id, input).await?;
        self.speech().await
    }

    pub async fn choose(
        &self,
        command_id: String,
        choice: SpeechChoice,
    ) -> Result<Speech, SpeechError> {
        if choice
            .speak
            .as_deref()
            .is_some_and(|s| s != "browser" && SpeechProviderId::parse(s).is_none())
        {
            return Err(SpeechError::Invalid("unknown speech provider".into()));
        }
        let command = CommandContext::user(command_id, "speech.choose", serde_json::json!(choice));
        self.store.choose(command, choice).await?;
        self.speech().await
    }

    pub async fn set_key(
        &self,
        command_id: String,
        id: SpeechProviderId,
        value: &str,
    ) -> Result<Speech, SpeechError> {
        self.secrets
            .set_env(command_id, &scope(id), KEY_NAME, value.trim())
            .await?;
        self.speech().await
    }

    pub async fn remove_key(
        &self,
        command_id: String,
        id: SpeechProviderId,
    ) -> Result<(), SpeechError> {
        self.secrets
            .remove_env(command_id, &scope(id), KEY_NAME)
            .await?;
        Ok(())
    }

    /// Asks the provider for its model list: it proves the address and the key.
    pub async fn test(&self, id: SpeechProviderId) -> Result<SpeechTest, SpeechError> {
        let endpoint = self.endpoint(id).await?;
        Ok(endpoint.test().await)
    }

    /// What the person said, as text. `audio` is dropped when this returns.
    pub async fn transcribe(
        &self,
        audio: Vec<u8>,
        media_type: &str,
    ) -> Result<String, SpeechError> {
        let id = self
            .speech()
            .await?
            .listen
            .ok_or(SpeechError::NotConfigured)?;
        self.endpoint(id).await?.transcribe(audio, media_type).await
    }

    /// `text` as audio, streamed as the provider sends it. `with` names a provider to
    /// hear; without it the chosen one speaks.
    pub async fn speak(
        &self,
        text: &str,
        with: Option<SpeechProviderId>,
    ) -> Result<SpeechAudio, SpeechError> {
        let id = match with {
            Some(id) => id,
            None => self
                .speech()
                .await?
                .speak
                .ok_or(SpeechError::NotConfigured)?,
        };
        self.endpoint(id).await?.speak(text).await
    }

    async fn endpoint(&self, id: SpeechProviderId) -> Result<Endpoint, SpeechError> {
        let settings = self
            .store
            .providers()
            .await?
            .into_iter()
            .find(|p| p.id == id)
            .unwrap_or_else(|| id.preset());
        let key = self.key(&scope(id)).await?;
        if id.needs_key() && key.is_none() {
            return Err(SpeechError::NotConfigured);
        }
        Ok(Endpoint::new(settings, key))
    }

    async fn key_set(&self, id: SpeechProviderId) -> Result<bool, SpeechError> {
        self.has_key(&scope(id)).await
    }

    /// Without a master key no key can be stored, and a keyless local server still works.
    async fn has_key(&self, scope: &str) -> Result<bool, SpeechError> {
        match self.secrets.list_env(scope).await {
            Ok(entries) => Ok(entries.iter().any(|e| e.name == KEY_NAME)),
            Err(SecretsError::Unavailable) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    async fn key(&self, scope: &str) -> Result<Option<String>, SpeechError> {
        if !self.has_key(scope).await? {
            return Ok(None);
        }
        let values = self.secrets.resolve_env(scope).await?;
        Ok(values
            .into_iter()
            .find(|(name, _)| name == KEY_NAME)
            .map(|(_, value)| value))
    }
}

fn scope(id: SpeechProviderId) -> String {
    format!("speech/{}", id.as_str())
}

/// Where the value of a live key added now is kept.
fn live_scope(id: &str) -> String {
    format!("{LIVE_SCOPE}/{id}")
}

#[cfg(test)]
#[path = "../tests/shape/live_calls.rs"]
mod live_calls_tests;
