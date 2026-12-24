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
const MAX_TRANSCRIPT_BYTES: usize = 1024 * 1024;

pub(super) struct Endpoint {
    settings: SpeechProvider,
    key: Option<String>,
}

impl Endpoint {
    pub(super) fn new(settings: SpeechProvider, key: Option<String>) -> Self {
        Self { settings, key }
    }

    fn client(seconds: u64) -> Result<reqwest::Client, SpeechError> {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(seconds))
            .build()
            .map_err(|_| unreachable_provider())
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

    pub(super) async fn test(&self) -> SpeechTest {
        let url = format!(
            "{}/{}",
            self.settings.base_url,
            match self.settings.id {
                SpeechProviderId::Elevenlabs => "voices",
                _ => "models",
            }
        );
        let answer = match Self::client(10) {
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
        let extension = match media {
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
        if self.settings.language != super::SpeechLanguage::Auto {
            form = form.text(
                if elevenlabs {
                    "language_code"
                } else {
                    "language"
                },
                self.settings.language.as_str(),
            );
        }
        let path = if elevenlabs {
            "speech-to-text"
        } else {
            "audio/transcriptions"
        };
        let url = format!("{}/{path}", self.settings.base_url);
        let mut response = self
            // A small machine of the person's own transcribes slower than a hosted one.
            .send(
                Self::client(if self.settings.id == SpeechProviderId::Local {
                    180
                } else {
                    60
                })?
                .post(url)
                .multipart(form),
            )
            .await?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| unreachable_provider())? {
            if body.len() + chunk.len() > MAX_TRANSCRIPT_BYTES {
                return Err(unexpected());
            }
            body.extend_from_slice(&chunk);
        }
        serde_json::from_slice::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("text")?.as_str().map(|t| t.trim().to_owned()))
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
        let request = match s.id {
            SpeechProviderId::Elevenlabs => {
                let mut body = serde_json::json!({ "text": text, "model_id": s.tts_model });
                if s.language != super::SpeechLanguage::Auto {
                    body["language_code"] = s.language.as_str().into();
                }
                Self::client(60)?
                    .post(format!(
                        "{}/text-to-speech/{}/stream?output_format=mp3_44100_128",
                        s.base_url, s.voice
                    ))
                    .json(&body)
            }
            id => {
                // Groq has one model and its own voices for each language.
                let (model, voice) = match id {
                    SpeechProviderId::Groq if arabic => (
                        or_auto(&s.tts_model, "canopylabs/orpheus-arabic-saudi"),
                        or_auto(&s.voice, "lulwa"),
                    ),
                    SpeechProviderId::Groq => (
                        or_auto(&s.tts_model, "canopylabs/orpheus-v1-english"),
                        or_auto(&s.voice, "hannah"),
                    ),
                    _ => (s.tts_model.as_str(), s.voice.as_str()),
                };
                let format = if id == SpeechProviderId::Openai {
                    "mp3"
                } else {
                    "wav"
                };
                Self::client(60)?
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

fn or_auto<'a>(chosen: &'a str, fallback: &'a str) -> &'a str {
    if chosen == "auto" { fallback } else { chosen }
}

fn unreachable_provider() -> SpeechError {
    SpeechError::Provider("Could not reach the speech provider.".into())
}

fn unexpected() -> SpeechError {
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
