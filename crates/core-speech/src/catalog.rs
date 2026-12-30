//! Audio model discovery for configured providers. Return identifiers and public rates only.
use super::{SpeechError, SpeechProviderId, SpeechService, live};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;
use utoipa::ToSchema;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AudioModelKind {
    Live,
    Transcription,
    Synthesis,
    Audio,
}

/// Published standard USD rates, independent of subscription and account credits.
#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "unit", rename_all = "snake_case")]
pub enum AudioRate {
    Minute { usd: f64 },
    Hour { usd: f64 },
    MillionCharacters { usd: f64 },
    MillionAudioTokens { input: f64, output: f64 },
    MillionTtsTokens { text: f64, audio: f64 },
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AudioModel {
    pub id: String,
    pub kind: AudioModelKind,
    pub rate: Option<AudioRate>,
    /// A documented option rather than an ID in the provider's response.
    pub reference: bool,
    /// The existing transcription or speech endpoint accepts this model.
    pub selectable: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SpeechCatalog {
    pub models: Vec<AudioModel>,
    pub pricing_url: Option<String>,
    pub call_model: Option<String>,
}

impl SpeechService {
    pub async fn live_models(&self, key_id: &str) -> Result<SpeechCatalog, SpeechError> {
        let key = self
            .stored(key_id)
            .await?
            .ok_or(SpeechError::LiveNotConfigured)?;
        let endpoint = self
            .live_endpoint(&key)
            .await?
            .ok_or(SpeechError::LiveNotConfigured)?;
        let rows = tokio::time::timeout(Duration::from_secs(12), endpoint.models())
            .await
            .ok()
            .flatten()
            .ok_or_else(unavailable)?;
        Ok(catalog(None, &rows))
    }

    pub async fn models(&self, id: SpeechProviderId) -> Result<SpeechCatalog, SpeechError> {
        if id == SpeechProviderId::Local
            && !self.store.providers().await?.iter().any(|p| p.id == id)
        {
            return Err(SpeechError::NotConfigured);
        }
        let body = self.endpoint(id).await?.models().await?;
        let rows = match id {
            SpeechProviderId::Elevenlabs => body.as_array(),
            _ => body["data"].as_array(),
        }
        .ok_or_else(unavailable)?;
        Ok(catalog(Some(id), rows))
    }
}

fn unavailable() -> SpeechError {
    SpeechError::Provider("Could not read the provider's model list.".into())
}

fn catalog(provider: Option<SpeechProviderId>, rows: &[Value]) -> SpeechCatalog {
    use SpeechProviderId::*;
    let url = match provider {
        None => Some("https://ai.google.dev/gemini-api/docs/pricing"),
        Some(Openai) => Some("https://developers.openai.com/api/docs/pricing"),
        Some(Groq) => Some("https://groq.com/pricing"),
        Some(Elevenlabs) => Some("https://elevenlabs.io/pricing/api"),
        Some(Minimax) => Some("https://platform.minimax.io/docs/pricing/overview"),
        Some(Local) => None,
    };
    let field = match provider {
        None => "name",
        Some(Elevenlabs) => "model_id",
        _ => "id",
    };
    let mut models = BTreeMap::new();
    for row in rows {
        let Some(raw) = row[field].as_str() else {
            continue;
        };
        let id = raw.strip_prefix("models/").unwrap_or(raw);
        if id.is_empty()
            || id.len() > 128
            || id.contains("..")
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_./:".contains(c))
        {
            continue;
        }
        if let Some((kind, selectable)) = classify(provider, id, row) {
            models.insert(
                id,
                AudioModel {
                    id: id.into(),
                    kind,
                    selectable,
                    reference: false,
                    rate: rate(provider, id),
                },
            );
        }
    }
    // These providers' model lists may cover only chat or synthesis. Their speech
    // documentation is not proof of access, even after a successful authenticated read.
    let documented: &[&str] = match provider {
        Some(Minimax) => &[
            "asr-1.0",
            "speech-2.8-hd",
            "speech-2.8-turbo",
            "speech-2.6-hd",
            "speech-2.6-turbo",
            "speech-02-hd",
            "speech-02-turbo",
            "speech-01-hd",
            "speech-01-turbo",
        ],
        Some(Elevenlabs) => &["scribe_v2", "scribe_v3"],
        _ => &[],
    };
    for &id in documented {
        if let Some((kind, selectable)) = classify(provider, id, &Value::Null) {
            models.entry(id).or_insert_with(|| AudioModel {
                id: id.into(),
                kind,
                selectable,
                reference: true,
                rate: rate(provider, id),
            });
        }
    }
    SpeechCatalog {
        models: models.into_values().collect(),
        pricing_url: url.map(str::to_owned),
        call_model: provider.is_none().then(|| live::MODEL.into()),
    }
}

fn classify(
    provider: Option<SpeechProviderId>,
    id: &str,
    row: &Value,
) -> Option<(AudioModelKind, bool)> {
    use AudioModelKind::*;
    use SpeechProviderId::*;
    let id = id.to_ascii_lowercase();
    let id = id.as_str();
    let has = |word| id.split(['-', '_', '/']).any(|s| s == word);
    match provider {
        None if has("transcribe") => Some((Transcription, false)),
        None if has("tts") => Some((Synthesis, false)),
        None if has("live")
            || id.contains("native-audio")
            || row["supportedGenerationMethods"]
                .as_array()
                .is_some_and(|methods| methods.iter().any(|m| m == "bidiGenerateContent")) =>
        {
            Some((Live, false))
        }
        Some(Elevenlabs) if id.starts_with("scribe_") => {
            Some((Transcription, !has("realtime") && !has("live")))
        }
        Some(Elevenlabs) if row["can_do_text_to_speech"] == true => Some((Synthesis, true)),
        Some(Minimax) if id.starts_with("asr-") => Some((Transcription, true)),
        Some(Minimax) if id.starts_with("speech-") => Some((Synthesis, true)),
        Some(Openai | Groq | Local) if has("transcribe") || has("whisper") => Some((
            Transcription,
            !has("realtime") && !has("live") && !has("diarize"),
        )),
        Some(Openai | Groq | Local) if has("tts") || has("orpheus") => Some((Synthesis, true)),
        Some(Openai) if has("realtime") || has("live") => Some((Live, false)),
        Some(Local) if id == "small" => Some((Transcription, true)),
        Some(Local) if has("piper") => Some((Synthesis, true)),
        Some(Local) => Some((Audio, false)),
        _ if has("audio") => Some((Audio, false)),
        _ => None,
    }
}

// Standard rates from the provider pages linked above. No guessing by similar name.
fn rate(provider: Option<SpeechProviderId>, id: &str) -> Option<AudioRate> {
    use AudioRate::*;
    use SpeechProviderId::*;
    Some(match (provider, id) {
        (
            None,
            "gemini-live-1"
            | "gemini-3.8-live"
            | "gemini-3.8-live-extended-thinking"
            | "gemini-3.1-flash-live-preview"
            | "gemini-2.5-flash-native-audio-preview-12-2025",
        ) => MillionAudioTokens {
            input: 3.0,
            output: 12.0,
        },
        (None, "gemini-live-duplex-1") => Minute { usd: 0.09 },
        (None, "gemini-transcribe-live-1") => Minute { usd: 0.0064 },
        (None, "gemini-transcribe-1") => Minute { usd: 0.0032 },
        (None, "gemini-3.8-flash-tts" | "gemini-3.8-flash-lite-tts") => {
            let promo = time::OffsetDateTime::now_utc().year() < 2027;
            let factor = if promo { 0.5 } else { 1.0 };
            let audio = if id.contains("lite") { 12.0 } else { 18.0 };
            MillionTtsTokens {
                text: factor,
                audio: audio * factor,
            }
        }
        (None, "gemini-2.5-flash-preview-tts") => MillionTtsTokens {
            text: 0.5,
            audio: 10.0,
        },
        (None, "gemini-2.5-pro-preview-tts" | "gemini-3.1-flash-tts-preview") => MillionTtsTokens {
            text: 1.0,
            audio: 20.0,
        },
        (Some(Openai), "gpt-4o-mini-transcribe") => Minute { usd: 0.003 },
        (Some(Openai), "gpt-4o-transcribe" | "whisper-1") => Minute { usd: 0.006 },
        (Some(Openai), "gpt-transcribe") => Minute { usd: 0.0045 },
        (Some(Openai), "gpt-live-transcribe" | "gpt-realtime-whisper") => Minute { usd: 0.017 },
        (Some(Openai), "gpt-4o-mini-tts") => MillionTtsTokens {
            text: 0.6,
            audio: 12.0,
        },
        (Some(Openai), "tts-1") => MillionCharacters { usd: 15.0 },
        (Some(Openai), "tts-1-hd") => MillionCharacters { usd: 30.0 },
        (Some(Groq), "whisper-large-v3") => Hour { usd: 0.111 },
        (Some(Groq), "whisper-large-v3-turbo") => Hour { usd: 0.04 },
        (Some(Groq), "canopylabs/orpheus-v1-english") => MillionCharacters { usd: 22.0 },
        (Some(Groq), "canopylabs/orpheus-arabic-saudi") => MillionCharacters { usd: 40.0 },
        (Some(Elevenlabs), "scribe_v2" | "scribe_v3") => Hour { usd: 0.2 },
        (Some(Elevenlabs), "eleven_v3" | "eleven_v4" | "eleven_multilingual_v2") => {
            MillionCharacters { usd: 80.0 }
        }
        (
            Some(Elevenlabs),
            "eleven_flash_v2_5" | "eleven_turbo_v2_5" | "eleven_flash_v2" | "eleven_turbo_v2"
            | "eleven_v4_turbo",
        ) => MillionCharacters { usd: 40.0 },
        (Some(Minimax), "asr-1.0") => Hour { usd: 0.38 },
        (Some(Minimax), "speech-2.8-hd" | "speech-2.6-hd" | "speech-02-hd" | "speech-01-hd") => {
            MillionCharacters { usd: 100.0 }
        }
        (
            Some(Minimax),
            "speech-2.8-turbo" | "speech-2.6-turbo" | "speech-02-turbo" | "speech-01-turbo",
        ) => MillionCharacters { usd: 60.0 },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn audio_options_exclude_chat_and_keep_streaming_models_out_of_file_transcription() {
        let result = catalog(
            Some(SpeechProviderId::Openai),
            &[
                json!({"id":"gpt-chat"}),
                json!({"id":"gpt-realtime-whisper"}),
                json!({"id":"gpt-4o-mini-transcribe"}),
                json!({"id":"gpt-4o-mini-transcribe"}),
            ],
        );
        assert_eq!(result.models.len(), 2);
        assert!(result.models[0].selectable);
        assert!(!result.models[1].selectable);
        assert!(
            result
                .models
                .iter()
                .all(|m| m.kind == AudioModelKind::Transcription)
        );
    }

    #[test]
    fn elevenlabs_uses_capabilities_and_distinguishes_documented_scribe_from_listed_models() {
        let result = catalog(
            Some(SpeechProviderId::Elevenlabs),
            &[
                json!({"model_id":"new_voice","can_do_text_to_speech":true}),
                json!({"model_id":"converter","can_do_voice_conversion":true}),
                json!({"model_id":"scribe_v2"}),
            ],
        );
        assert!(!result.models.iter().any(|m| m.id == "converter"));
        let find = |id: &str| result.models.iter().find(|m| m.id == id).unwrap();
        assert_eq!(find("new_voice").kind, AudioModelKind::Synthesis);
        assert!(!find("scribe_v2").reference);
        assert!(find("scribe_v3").reference);
    }
}
