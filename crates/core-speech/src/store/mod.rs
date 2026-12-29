//! SQL for the saved speech settings and the person's choice.
mod live_keys;

use super::{
    SpeechChoice, SpeechError, SpeechLanguage, SpeechProvider, SpeechProviderId,
    SpeechProviderInput,
};
use core_db::{CommandContext, Storage};
use sqlx::Row;
use std::sync::Arc;

const SCOPE: (&str, &str) = ("Speech", "speech");

pub(super) struct SpeechStore {
    storage: Arc<Storage>,
}

impl SpeechStore {
    pub(super) fn new(storage: Arc<Storage>) -> Self {
        Self { storage }
    }

    /// The saved providers; the preset fills what a row does not hold.
    pub(super) async fn providers(&self) -> Result<Vec<SpeechProvider>, SpeechError> {
        let rows = sqlx::query(
            "SELECT id, base_url, stt_model, tts_model, voice, language, speed
             FROM speech_provider ORDER BY id",
        )
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                let id = SpeechProviderId::parse(row.get("id"))?;
                Some(SpeechProvider {
                    base_url: row.get("base_url"),
                    stt_model: row.get("stt_model"),
                    tts_model: row.get("tts_model"),
                    voice: row.get("voice"),
                    language: SpeechLanguage::parse(row.get("language")),
                    speed: row.get("speed"),
                    ..id.preset()
                })
            })
            .collect())
    }

    pub(super) async fn choice(&self) -> Result<SpeechChoice, SpeechError> {
        let row = sqlx::query("SELECT listen, speak FROM speech_choice WHERE singleton = 1")
            .fetch_optional(self.storage.reader())
            .await?;
        Ok(row.map_or_else(SpeechChoice::default, |row| SpeechChoice {
            listen: row
                .get::<Option<String>, _>("listen")
                .and_then(|v| SpeechProviderId::parse(&v)),
            speak: row.get("speak"),
        }))
    }

    pub(super) async fn save(
        &self,
        command: CommandContext,
        id: SpeechProviderId,
        input: SpeechProviderInput,
    ) -> Result<(), SpeechError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if CommandContext::classify(conn, &command, SCOPE.0, SCOPE.1)
                        .await?
                        .is_some()
                    {
                        return Ok(());
                    }
                    sqlx::query(
                        "INSERT INTO speech_provider
                         (id, base_url, stt_model, tts_model, voice, language, speed, updated_at)
                         VALUES (?,?,?,?,?,?,?,?)
                         ON CONFLICT(id) DO UPDATE SET base_url=excluded.base_url,
                         stt_model=excluded.stt_model, tts_model=excluded.tts_model,
                         voice=excluded.voice, language=excluded.language,
                         speed=excluded.speed, updated_at=excluded.updated_at",
                    )
                    .bind(id.as_str())
                    .bind(&input.base_url)
                    .bind(&input.stt_model)
                    .bind(&input.tts_model)
                    .bind(&input.voice)
                    .bind(input.language.as_str())
                    .bind(input.speed)
                    .bind(Storage::now())
                    .execute(&mut *conn)
                    .await?;
                    CommandContext::record_command(
                        conn,
                        &command,
                        SCOPE.0,
                        SCOPE.1,
                        "Speech",
                        id.as_str(),
                        &Storage::now(),
                    )
                    .await?;
                    Ok::<_, SpeechError>(())
                })
            })
            .await
    }

    pub(super) async fn choose(
        &self,
        command: CommandContext,
        choice: SpeechChoice,
    ) -> Result<(), SpeechError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if CommandContext::classify(conn, &command, SCOPE.0, SCOPE.1)
                        .await?
                        .is_some()
                    {
                        return Ok(());
                    }
                    sqlx::query(
                        "INSERT INTO speech_choice (singleton, listen, speak) VALUES (1,?,?)
                         ON CONFLICT(singleton) DO UPDATE
                         SET listen=excluded.listen, speak=excluded.speak",
                    )
                    .bind(choice.listen.map(SpeechProviderId::as_str))
                    .bind(&choice.speak)
                    .execute(&mut *conn)
                    .await?;
                    CommandContext::record_command(
                        conn,
                        &command,
                        SCOPE.0,
                        SCOPE.1,
                        "Speech",
                        "choice",
                        &Storage::now(),
                    )
                    .await?;
                    Ok::<_, SpeechError>(())
                })
            })
            .await
    }

    pub(super) async fn live_voice(&self) -> Result<Option<String>, SpeechError> {
        Ok(
            sqlx::query_scalar("SELECT voice FROM live_voice WHERE singleton = 1")
                .fetch_optional(self.storage.reader())
                .await?,
        )
    }

    pub(super) async fn choose_live_voice(
        &self,
        command: CommandContext,
        voice: String,
    ) -> Result<(), SpeechError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if CommandContext::classify(conn, &command, SCOPE.0, SCOPE.1)
                        .await?
                        .is_some()
                    {
                        return Ok(());
                    }
                    sqlx::query(
                        "INSERT INTO live_voice (singleton, provider, voice, updated_at)
                         VALUES (1,'gemini',?,?)
                         ON CONFLICT(singleton) DO UPDATE SET provider=excluded.provider,
                         voice=excluded.voice, updated_at=excluded.updated_at",
                    )
                    .bind(&voice)
                    .bind(Storage::now())
                    .execute(&mut *conn)
                    .await?;
                    CommandContext::record_command(
                        conn,
                        &command,
                        SCOPE.0,
                        SCOPE.1,
                        "Speech",
                        "live_voice",
                        &Storage::now(),
                    )
                    .await?;
                    Ok::<_, SpeechError>(())
                })
            })
            .await
    }
}
