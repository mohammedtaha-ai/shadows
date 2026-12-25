//! Speech types: the provider presets, their settings and the rules for them.
use super::SpeechError;
use futures_core::stream::BoxStream;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum SpeechProviderId {
    Openai,
    Groq,
    Elevenlabs,
    Minimax,
    Local,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum SpeechLanguage {
    Auto,
    Ar,
    En,
}

impl SpeechLanguage {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Ar => "ar",
            Self::En => "en",
        }
    }

    pub(crate) fn parse(value: &str) -> Self {
        match value {
            "ar" => Self::Ar,
            "en" => Self::En,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct SpeechProvider {
    pub id: SpeechProviderId,
    pub label: String,
    /// The fixed address of a hosted provider; the person's own for a local server.
    pub base_url: String,
    pub stt_model: String,
    /// `auto` lets Groq's model and voice follow the text's language.
    pub tts_model: String,
    pub voice: String,
    pub language: SpeechLanguage,
    /// The playback rate the client applies: every provider speaks at its own pace.
    pub speed: f64,
    pub needs_key: bool,
    pub key_set: bool,
    pub saved: bool,
    /// It can be used: it has its key, or is a local server the person saved.
    pub ready: bool,
    /// The longest text one `speak` takes.
    pub max_chars: u32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct SpeechProviderInput {
    /// Read for the local server only.
    pub base_url: Option<String>,
    pub stt_model: String,
    pub tts_model: String,
    pub voice: String,
    pub language: SpeechLanguage,
    pub speed: f64,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct SpeechChoice {
    pub listen: Option<SpeechProviderId>,
    /// A provider id, or `browser` for the system's own voice.
    pub speak: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct Speech {
    pub providers: Vec<SpeechProvider>,
    pub listen: Option<SpeechProviderId>,
    /// The provider that hears takes no WebM, the browsers' own recording: send it WAV.
    pub listen_wav: bool,
    /// `null`: the client speaks with the system's own voice.
    pub speak: Option<SpeechProviderId>,
    /// Who the person talks to in a live call.
    pub live: super::LiveVoice,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct SpeechTest {
    pub ok: bool,
    pub message: String,
}

/// One spoken answer: its media type and the bytes as they arrive.
pub struct SpeechAudio {
    pub media_type: String,
    pub chunks: BoxStream<'static, Result<Vec<u8>, SpeechError>>,
}

impl SpeechProviderId {
    pub const ALL: [Self; 5] = [
        Self::Openai,
        Self::Groq,
        Self::Elevenlabs,
        Self::Minimax,
        Self::Local,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Openai => "openai",
            Self::Groq => "groq",
            Self::Elevenlabs => "elevenlabs",
            Self::Minimax => "minimax",
            Self::Local => "local",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.as_str() == value)
    }

    pub(crate) fn needs_key(self) -> bool {
        self != Self::Local
    }

    pub(crate) fn preset(self) -> SpeechProvider {
        let (label, base_url, stt, tts, voice, max_chars) = match self {
            Self::Openai => (
                "OpenAI",
                "https://api.openai.com/v1",
                "gpt-4o-mini-transcribe",
                "gpt-4o-mini-tts",
                "alloy",
                4096,
            ),
            // Groq's speech models take 200 characters a request.
            Self::Groq => (
                "Groq",
                "https://api.groq.com/openai/v1",
                "whisper-large-v3-turbo",
                "auto",
                "auto",
                200,
            ),
            Self::Elevenlabs => (
                "ElevenLabs",
                "https://api.elevenlabs.io/v1",
                "scribe_v2",
                "eleven_flash_v2_5",
                "JBFqnCBsd6RMkjVDRZzb",
                4096,
            ),
            Self::Minimax => (
                "MiniMax",
                "https://api.minimax.io/v1",
                "asr-1.0",
                "speech-2.8-turbo",
                "auto",
                3000,
            ),
            Self::Local => (
                "Local server",
                "http://127.0.0.1:8000/v1",
                "small",
                "piper",
                "auto",
                4096,
            ),
        };
        SpeechProvider {
            id: self,
            label: label.into(),
            base_url: base_url.into(),
            stt_model: stt.into(),
            tts_model: tts.into(),
            voice: voice.into(),
            language: SpeechLanguage::Auto,
            speed: 1.0,
            needs_key: self.needs_key(),
            key_set: false,
            saved: false,
            ready: false,
            max_chars,
        }
    }

    /// The input trimmed, or why it is refused. A hosted provider's address is never
    /// the caller's, so a stored key cannot be sent anywhere else.
    pub(crate) fn validated(
        self,
        mut input: SpeechProviderInput,
    ) -> Result<SpeechProviderInput, SpeechError> {
        let preset = self.preset();
        input.base_url = Some(match self {
            Self::Local => local_url(input.base_url.as_deref().unwrap_or(&preset.base_url))?,
            _ => preset.base_url,
        });
        for value in [&mut input.stt_model, &mut input.tts_model, &mut input.voice] {
            *value = value.trim().to_owned();
            if value.is_empty()
                || value.len() > 128
                || !value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_./:".contains(c))
                || value.contains("..")
            {
                return Err(SpeechError::Invalid(
                    "A model or voice is 1 to 128 letters, digits or -_./: with no spaces.".into(),
                ));
            }
        }
        if !(0.5..=2.0).contains(&input.speed) {
            return Err(SpeechError::Invalid("Speed is from 0.5 to 2.".into()));
        }
        Ok(input)
    }
}

fn local_url(url: &str) -> Result<String, SpeechError> {
    let url = url.trim().trim_end_matches('/');
    let refused = || {
        SpeechError::Invalid(
            "The address is https, or http on this machine (127.0.0.1 or localhost).".into(),
        )
    };
    let parsed = reqwest::Url::parse(url).map_err(|_| refused())?;
    let loopback = matches!(parsed.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    let secure = parsed.scheme() == "https" || (parsed.scheme() == "http" && loopback);
    if !secure
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(refused());
    }
    Ok(url.to_owned())
}
