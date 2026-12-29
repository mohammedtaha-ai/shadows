//! Speech: which provider hears the person and which one speaks to them. Audio passes
//! through in memory only: it is never stored and never logged.
mod error;
mod live;
mod model;
mod remote;
mod store;

pub use error::SpeechError;
pub use live::{LiveBriefing, LiveCall, LiveVoice, LiveVoiceOption};
pub use model::{
    Speech, SpeechAudio, SpeechChoice, SpeechLanguage, SpeechProvider, SpeechProviderId,
    SpeechProviderInput, SpeechTest,
};
pub use remote::MAX_AUDIO_BYTES;

use core_db::{CommandContext, Storage};
use core_secrets::{Secrets, SecretsError};
use live::LiveEndpoint;
use remote::Endpoint;
use std::sync::Arc;
use store::SpeechStore;

const KEY_NAME: &str = "SPEECH_API_KEY";
const LIVE_SCOPE: &str = "speech/gemini";

pub struct SpeechService {
    store: SpeechStore,
    secrets: Arc<Secrets>,
}

impl SpeechService {
    pub fn new(storage: Arc<Storage>, secrets: Arc<Secrets>) -> Arc<Self> {
        Arc::new(Self {
            store: SpeechStore::new(storage),
            secrets,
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
            live: live::voice(
                self.store.live_voice().await?,
                self.has_key(LIVE_SCOPE).await?,
            ),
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

    pub async fn set_live_key(
        &self,
        command_id: String,
        value: &str,
    ) -> Result<Speech, SpeechError> {
        self.secrets
            .set_env(command_id, LIVE_SCOPE, KEY_NAME, value.trim())
            .await?;
        self.speech().await
    }

    pub async fn remove_live_key(&self, command_id: String) -> Result<(), SpeechError> {
        self.secrets
            .remove_env(command_id, LIVE_SCOPE, KEY_NAME)
            .await?;
        Ok(())
    }

    pub async fn test_live(&self) -> Result<SpeechTest, SpeechError> {
        self.live().await?.test().await
    }

    /// Opens a call the client joins with the pass it is given; the key stays here.
    pub async fn open_live_call(&self, briefing: LiveBriefing) -> Result<LiveCall, SpeechError> {
        let endpoint = self.live().await?;
        let voice = live::voice(self.store.live_voice().await?, true).voice;
        endpoint.open(&voice, briefing).await
    }

    async fn live(&self) -> Result<LiveEndpoint, SpeechError> {
        let key = self
            .key(LIVE_SCOPE)
            .await?
            .ok_or(SpeechError::LiveNotConfigured)?;
        Ok(LiveEndpoint::new(key))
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
