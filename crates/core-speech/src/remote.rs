//! Bounded requests to one speech provider. Neither a key, nor audio, nor anything the
//! provider answered leaves this file in an error or a log.
use super::{SpeechAudio, SpeechError, SpeechProvider, SpeechProviderId, SpeechTest};
use futures_core::Stream;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

/// The largest recording taken: well over five minutes of compressed speech.
pub const MAX_AUDIO_BYTES: usize = 10 * 1024 * 1024;
const MAX_REPLY_BYTES: usize = 20 * 1024 * 1024;
/// MiniMax sends its audio inside JSON, two letters a byte.
const MAX_HEX_REPLY_BYTES: usize = 2 * MAX_REPLY_BYTES;
const MAX_TRANSCRIPT_BYTES: usize = 1024 * 1024;

pub(super) struct Endpoint {
    settings: SpeechProvider,
    key: Option<String>,
}

impl Endpoint {
    pub(super) fn new(settings: SpeechProvider, key: Option<String>) -> Self {
        Self { settings, key }
    }

    fn authorized(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::RequestBuilder, SpeechError> {
        let Some(key) = &self.key else {
            return Ok(request);
        };
        if self.settings.id == SpeechProviderId::Elevenlabs {
            let mut header = reqwest::header::HeaderValue::from_str(key).map_err(|_| {
                SpeechError::Invalid("The key holds characters a header cannot.".into())
            })?;
            header.set_sensitive(true);
            Ok(request.header("xi-api-key", header))
        } else {
            Ok(request.bearer_auth(key))
        }
    }

    async fn send(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, SpeechError> {
        let response = self
            .authorized(request)?
            .send()
            .await
            .map_err(|_| unreachable_provider())?;
        let status = response.status().as_u16();
        if response.status().is_success() {
            return Ok(response);
        }
        let label = &self.settings.label;
        Err(SpeechError::Provider(match status {
            401 | 403 => format!("{label} refused the key."),
            404 => format!("{label} does not know this address, model or voice."),
            429 => format!("{label} says the usage limit is reached. Try again shortly."),
            _ => format!("{label} answered with error {status}."),
        }))
    }

    pub(super) async fn models(&self) -> Result<serde_json::Value, SpeechError> {
        let base = &self.settings.base_url;
        let url = if self.settings.id == SpeechProviderId::Minimax {
            format!(
                "{}/anthropic/v1/models?limit=100",
                base.trim_end_matches("/v1")
            )
        } else {
            format!("{base}/models")
        };
        json(self.send(client(8)?.get(url)).await?, 2 * 1024 * 1024).await
    }

    pub(super) async fn test(&self) -> SpeechTest {
        let base = &self.settings.base_url;
        let url = match self.settings.id {
            SpeechProviderId::Elevenlabs => format!("{base}/voices"),
            // Its models are listed beside the chat API only.
            SpeechProviderId::Minimax => {
                let root = base.trim_end_matches("/v1");
                format!("{root}/anthropic/v1/models?limit=1")
            }
            _ => format!("{base}/models"),
        };
        let answer = match client(10) {
            Ok(client) => self.send(client.get(url)).await,
            Err(error) => Err(error),
        };
        match answer {
            Ok(_) => SpeechTest {
                ok: true,
                message: format!("{} answers.", self.settings.label),
            },
            // Small local servers serve the audio routes and no model list.
            Err(SpeechError::Provider(message))
                if self.settings.id == SpeechProviderId::Local
                    && message.contains("does not know") =>
            {
                SpeechTest {
                    ok: true,
                    message: "The server answers.".into(),
                }
            }
            Err(error) => SpeechTest {
                ok: false,
                message: error.to_string(),
            },
        }
    }

    pub(super) async fn transcribe(
        &self,
        audio: Vec<u8>,
        media_type: &str,
    ) -> Result<String, SpeechError> {
        if audio.is_empty() || audio.len() > MAX_AUDIO_BYTES {
            return Err(SpeechError::Invalid(
                "A recording is from 1 byte to 10 MiB.".into(),
            ));
        }
        // Providers tell the format by the file's extension.
        let media = media_type.split(';').next().unwrap_or("").trim();
        let minimax = self.settings.id == SpeechProviderId::Minimax;
        let extension = match media {
            "audio/webm" | "video/webm" if minimax => {
                return Err(SpeechError::Invalid(
                    "MiniMax does not take WebM. Reload this window and record again.".into(),
                ));
            }
            "audio/webm" | "video/webm" => "webm",
            "audio/ogg" => "ogg",
            "audio/mp4" | "audio/x-m4a" | "audio/aac" => "m4a",
            "audio/mpeg" => "mp3",
            "audio/wav" | "audio/x-wav" | "audio/wave" => "wav",
            _ => return Err(SpeechError::Invalid("That is not an audio format.".into())),
        };
        let file = reqwest::multipart::Part::bytes(audio)
            .file_name(format!("speech.{extension}"))
            .mime_str(media)
            .map_err(|_| SpeechError::Invalid("That is not an audio format.".into()))?;
        let elevenlabs = self.settings.id == SpeechProviderId::Elevenlabs;
        let mut form = reqwest::multipart::Form::new().part("file", file).text(
            if elevenlabs { "model_id" } else { "model" },
            self.settings.stt_model.clone(),
        );
        if self.settings.language != super::SpeechLanguage::Auto && !minimax {
            form = form.text(
                if elevenlabs {
                    "language_code"
                } else {
                    "language"
                },
                self.settings.language.as_str(),
            );
        }
        let path = match self.settings.id {
            SpeechProviderId::Elevenlabs => "speech-to-text",
            SpeechProviderId::Minimax => "speech_to_text",
            _ => "audio/transcriptions",
        };
        let url = format!("{}/{path}", self.settings.base_url);
        // A small machine of the person's own transcribes slower than a hosted one.
        let seconds = if self.settings.id == SpeechProviderId::Local {
            180
        } else {
            60
        };
        let mut request = client(seconds)?.post(url).multipart(form);
        if minimax && self.settings.language != super::SpeechLanguage::Auto {
            request = request.header("language", self.settings.language.as_str());
        }
        let answer = json(self.send(request).await?, MAX_TRANSCRIPT_BYTES).await?;
        (answer.get("text").and_then(|t| t.as_str()))
            .map(|text| text.trim().to_owned())
            .ok_or_else(unexpected)
    }

    pub(super) async fn speak(&self, text: &str) -> Result<SpeechAudio, SpeechError> {
        let text = text.trim();
        let limit = self.settings.max_chars as usize;
        if text.is_empty() || text.chars().count() > limit {
            return Err(SpeechError::Invalid(format!(
                "Text to speak is from 1 to {limit} characters."
            )));
        }
        let arabic = text.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c));
        let s = &self.settings;
        if s.id == SpeechProviderId::Minimax {
            return self.speak_minimax(text, arabic).await;
        }
        let request = match s.id {
            SpeechProviderId::Elevenlabs => {
                let mut body = serde_json::json!({ "text": text, "model_id": s.tts_model });
                if s.language != super::SpeechLanguage::Auto {
                    body["language_code"] = s.language.as_str().into();
                }
                client(60)?
                    .post(format!(
                        "{}/text-to-speech/{}/stream?output_format=mp3_44100_128",
                        s.base_url, s.voice
                    ))
                    .json(&body)
            }
            id => {
                // Groq has one model and its own voices for each language.
                let (model, voice) = match id {
                    SpeechProviderId::Groq => {
                        let saudi = "canopylabs/orpheus-arabic-saudi";
                        let english = "canopylabs/orpheus-v1-english";
                        let model = or_auto(&s.tts_model, if arabic { saudi } else { english });
                        let voice = if model == saudi { "lulwa" } else { "hannah" };
                        (model, or_auto(&s.voice, voice))
                    }
                    _ => (s.tts_model.as_str(), s.voice.as_str()),
                };
                let format = if id == SpeechProviderId::Openai {
                    "mp3"
                } else {
                    "wav"
                };
                client(60)?
                    .post(format!("{}/audio/speech", s.base_url))
                    .json(&serde_json::json!({
                        "model": model, "voice": voice, "input": text,
                        "response_format": format,
                    }))
            }
        };
        let response = self.send(request).await?;
        let media_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .filter(|v| v.starts_with("audio/"))
            .ok_or_else(unexpected)?
            .to_owned();
        Ok(SpeechAudio {
            media_type,
            chunks: Box::pin(Bounded {
                inner: Box::pin(response.bytes_stream()),
                taken: 0,
            }),
        })
    }
}

impl Endpoint {
    /// MiniMax answers whole, as hex inside JSON, and names a refusal there under HTTP 200.
    async fn speak_minimax(&self, text: &str, arabic: bool) -> Result<SpeechAudio, SpeechError> {
        let s = &self.settings;
        let voice = if arabic {
            "Arabic_CalmWoman"
        } else {
            "English_expressive_narrator"
        };
        let language = match s.language {
            super::SpeechLanguage::Ar => "Arabic",
            super::SpeechLanguage::En => "English",
            super::SpeechLanguage::Auto => "auto",
        };
        let request = client(60)?
            .post(format!("{}/t2a_v2", s.base_url))
            .json(&serde_json::json!({
                "model": s.tts_model, "text": text, "stream": false,
                "language_boost": language, "output_format": "hex",
                "voice_setting": { "voice_id": or_auto(&s.voice, voice) },
                "audio_setting": { "format": "mp3" },
            }));
        let answer = json(self.send(request).await?, MAX_HEX_REPLY_BYTES).await?;
        match answer["base_resp"]["status_code"].as_i64() {
            Some(0) => {}
            Some(1004 | 2049) => return Err(self.refused("refused the key.")),
            Some(1002 | 1039) => {
                return Err(self.refused("says the usage limit is reached. Try again shortly."));
            }
            Some(code) => return Err(self.refused(&format!("answered with error {code}."))),
            None => return Err(unexpected()),
        }
        let audio = (answer["data"]["audio"].as_str())
            .filter(|audio| !audio.is_empty())
            .and_then(from_hex)
            .ok_or_else(unexpected)?;
        Ok(SpeechAudio {
            media_type: "audio/mpeg".into(),
            chunks: Box::pin(Once(Some(audio))),
        })
    }

    fn refused(&self, why: &str) -> SpeechError {
        SpeechError::Provider(format!("{} {why}", self.settings.label))
    }
}

pub(super) fn client(seconds: u64) -> Result<reqwest::Client, SpeechError> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(seconds))
        .build()
        .map_err(|_| unreachable_provider())
}

/// A provider's JSON answer, refused past `most` bytes.
pub(super) async fn json(
    mut response: reqwest::Response,
    most: usize,
) -> Result<serde_json::Value, SpeechError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| unreachable_provider())? {
        if body.len() + chunk.len() > most {
            return Err(unexpected());
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).map_err(|_| unexpected())
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| char::from(b).to_digit(16);
    text.len().is_multiple_of(2).then_some(())?;
    (text.as_bytes().as_chunks::<2>().0.iter())
        .map(|[high, low]| u8::try_from(digit(*high)? * 16 + digit(*low)?).ok())
        .collect()
}

/// Audio that arrived whole, as the one chunk of a stream.
struct Once(Option<Vec<u8>>);

impl Stream for Once {
    type Item = Result<Vec<u8>, SpeechError>;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.0.take().map(Ok))
    }
}

fn or_auto<'a>(chosen: &'a str, fallback: &'a str) -> &'a str {
    if chosen == "auto" { fallback } else { chosen }
}

pub(super) fn unreachable_provider() -> SpeechError {
    SpeechError::Provider("Could not reach the speech provider.".into())
}

pub(super) fn unexpected() -> SpeechError {
    SpeechError::Provider("The speech provider returned an unexpected response.".into())
}

/// The provider's audio as it arrives, cut off past the largest answer taken.
struct Bounded<S> {
    inner: Pin<Box<S>>,
    taken: usize,
}

impl<S, B> Stream for Bounded<S>
where
    S: Stream<Item = reqwest::Result<B>>,
    B: AsRef<[u8]>,
{
    type Item = Result<Vec<u8>, SpeechError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match self.inner.as_mut().poll_next(cx) {
            Poll::Ready(Some(Ok(chunk))) => {
                self.taken += chunk.as_ref().len();
                Poll::Ready(Some(if self.taken > MAX_REPLY_BYTES {
                    Err(unexpected())
                } else {
                    Ok(chunk.as_ref().to_vec())
                }))
            }
            Poll::Ready(Some(Err(_))) => Poll::Ready(Some(Err(unreachable_provider()))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

#[cfg(test)]
#[path = "../tests/shape/requests.rs"]
mod tests;
