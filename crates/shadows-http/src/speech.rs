//! Speech HTTP translation: audio in and out, never written to a log.
use super::{AppState, Failure, failure::ErrorBody, transport::EnvJson};
use axum::{
    Json,
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use shadows_core::{
    CallSpeaker, CoreError, ErrorCode, LiveCall, LiveCut, Speech, SpeechCatalog, SpeechChoice,
    SpeechProviderId, SpeechProviderInput, SpeechTest, ThreadId,
};

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SpeechSave {
    command_id: String,
    #[serde(flatten)]
    input: SpeechProviderInput,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SpeechKey {
    command_id: String,
    value: String,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SpeechChoose {
    command_id: String,
    #[serde(flatten)]
    choice: SpeechChoice,
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct SpeechKeyRemoval {
    command_id: String,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct Utterance {
    text: String,
    /// A provider to hear; without it the chosen one speaks.
    provider: Option<SpeechProviderId>,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct Transcript {
    text: String,
}

#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub(super) struct Recording {
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
}

#[utoipa::path(get, path="/api/speech", tag="speech",
    responses((status=200,body=Speech),(status=500,body=ErrorBody)))]
pub(super) async fn speech_state(State(s): State<AppState>) -> Result<Json<Speech>, Failure> {
    Ok(Json(s.core.speech().speech().await?))
}

#[utoipa::path(get, path="/api/speech/providers/{id}/models", tag="speech",
    params(("id"=SpeechProviderId,Path)),
    responses((status=200,body=SpeechCatalog),(status=409,body=ErrorBody),
        (status=500,body=ErrorBody),(status=502,body=ErrorBody)))]
pub(super) async fn speech_models(
    State(s): State<AppState>,
    Path(id): Path<SpeechProviderId>,
) -> Result<Json<SpeechCatalog>, Failure> {
    Ok(Json(s.core.speech().models(id).await?))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct LiveModels {
    /// The identifier of a saved live key.
    key_id: String,
}

#[utoipa::path(get, path="/api/speech/live/models", tag="speech", params(LiveModels),
    responses((status=200,body=SpeechCatalog),(status=400,body=ErrorBody),
        (status=409,body=ErrorBody),(status=500,body=ErrorBody),(status=502,body=ErrorBody)))]
pub(super) async fn live_models(
    State(s): State<AppState>,
    Query(q): Query<LiveModels>,
) -> Result<Json<SpeechCatalog>, Failure> {
    Ok(Json(s.core.speech().live_models(&q.key_id).await?))
}

#[utoipa::path(put, path="/api/speech/providers/{id}", tag="speech",
    params(("id"=SpeechProviderId,Path)), request_body=SpeechSave,
    responses((status=200,body=Speech),(status=400,body=ErrorBody),(status=409,body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn save_speech_provider(
    State(s): State<AppState>,
    Path(id): Path<SpeechProviderId>,
    EnvJson(b): EnvJson<SpeechSave>,
) -> Result<Json<Speech>, Failure> {
    Ok(Json(s.core.speech().save(b.command_id, id, b.input).await?))
}

#[utoipa::path(put, path="/api/speech/choice", tag="speech", request_body=SpeechChoose,
    responses((status=200,body=Speech),(status=400,body=ErrorBody),(status=409,body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn choose_speech(
    State(s): State<AppState>,
    EnvJson(b): EnvJson<SpeechChoose>,
) -> Result<Json<Speech>, Failure> {
    Ok(Json(s.core.speech().choose(b.command_id, b.choice).await?))
}

#[utoipa::path(put, path="/api/speech/providers/{id}/key", tag="speech",
    params(("id"=SpeechProviderId,Path)), request_body=SpeechKey,
    responses((status=200,body=Speech),(status=400,body=ErrorBody),(status=409,body=ErrorBody),
        (status=503,body=ErrorBody),(status=500,body=ErrorBody)))]
pub(super) async fn set_speech_key(
    State(s): State<AppState>,
    Path(id): Path<SpeechProviderId>,
    EnvJson(b): EnvJson<SpeechKey>,
) -> Result<Json<Speech>, Failure> {
    Ok(Json(
        s.core.speech().set_key(b.command_id, id, &b.value).await?,
    ))
}

#[utoipa::path(delete, path="/api/speech/providers/{id}/key", tag="speech",
    params(("id"=SpeechProviderId,Path),SpeechKeyRemoval),
    responses((status=204),(status=409,body=ErrorBody),(status=503,body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn remove_speech_key(
    State(s): State<AppState>,
    Path(id): Path<SpeechProviderId>,
    Query(q): Query<SpeechKeyRemoval>,
) -> Result<StatusCode, Failure> {
    s.core.speech().remove_key(q.command_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path="/api/speech/providers/{id}/test", tag="speech",
    params(("id"=SpeechProviderId,Path)),
    responses((status=200,body=SpeechTest),(status=409,body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn test_speech_provider(
    State(s): State<AppState>,
    Path(id): Path<SpeechProviderId>,
) -> Result<Json<SpeechTest>, Failure> {
    Ok(Json(s.core.speech().test(id).await?))
}

#[utoipa::path(post, path="/api/speech/transcribe", tag="speech",
    request_body(content = Recording, content_type = "multipart/form-data"),
    responses((status=200,body=Transcript),(status=400,body=ErrorBody),(status=409,body=ErrorBody),
        (status=502,body=ErrorBody)))]
pub(super) async fn transcribe_speech(
    State(s): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<Transcript>, Failure> {
    let invalid = || CoreError::Refused {
        code: ErrorCode::InvalidCommand,
        message: "Expected one audio file of at most 10 MiB".into(),
    };
    let mut file = None;
    while let Some(field) = multipart.next_field().await.map_err(|_| invalid())? {
        if field.name() != Some("file") || file.is_some() {
            return Err(invalid().into());
        }
        let media = field.content_type().unwrap_or("").to_owned();
        let bytes = field.bytes().await.map_err(|_| invalid())?;
        file = Some((media, bytes.to_vec()));
    }
    let (media, bytes) = file.ok_or_else(invalid)?;
    Ok(Json(Transcript {
        text: s.core.speech().transcribe(bytes, &media).await?,
    }))
}

#[utoipa::path(post, path="/api/speech/speak", tag="speech", request_body=Utterance,
    responses((status=200,content_type="application/octet-stream",body=Vec<u8>),
        (status=400,body=ErrorBody),(status=409,body=ErrorBody),(status=502,body=ErrorBody)))]
pub(super) async fn speak_text(
    State(s): State<AppState>,
    EnvJson(b): EnvJson<Utterance>,
) -> Result<Response, Failure> {
    let audio = s.core.speech().speak(&b.text, b.provider).await?;
    Ok((
        [
            (header::CONTENT_TYPE, audio.media_type),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
            (header::CACHE_CONTROL, "no-store".into()),
        ],
        Body::from_stream(audio.chunks),
    )
        .into_response())
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct LiveVoiceChoice {
    command_id: String,
    voice: String,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct LiveCallRequest {
    thread_id: ThreadId,
    /// The call this one goes on from, when its key's limit cut it off.
    cut: Option<LiveCut>,
}

#[utoipa::path(put, path="/api/speech/live/voice", tag="speech", request_body=LiveVoiceChoice,
    responses((status=200,body=Speech),(status=400,body=ErrorBody),(status=409,body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn choose_live_voice(
    State(s): State<AppState>,
    EnvJson(b): EnvJson<LiveVoiceChoice>,
) -> Result<Json<Speech>, Failure> {
    Ok(Json(
        s.core
            .speech()
            .choose_live_voice(b.command_id, b.voice)
            .await?,
    ))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct LiveKeyNew {
    command_id: String,
    name: String,
    value: String,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct LiveKeyChange {
    command_id: String,
    name: String,
    /// Replaces the key; without it only the name changes.
    value: Option<String>,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct LiveKeyOrder {
    command_id: String,
    /// Every key's id once, the first to be tried first.
    ids: Vec<String>,
}

#[utoipa::path(post, path="/api/speech/live/keys", tag="speech", request_body=LiveKeyNew,
    responses((status=200,body=Speech),(status=400,body=ErrorBody),(status=409,body=ErrorBody),
        (status=503,body=ErrorBody),(status=500,body=ErrorBody)))]
pub(super) async fn add_live_key(
    State(s): State<AppState>,
    EnvJson(b): EnvJson<LiveKeyNew>,
) -> Result<Json<Speech>, Failure> {
    let speech = s.core.speech();
    Ok(Json(
        speech.add_live_key(b.command_id, &b.name, &b.value).await?,
    ))
}

#[utoipa::path(put, path="/api/speech/live/keys/{id}", tag="speech", request_body=LiveKeyChange,
    params(("id"=String,Path)),
    responses((status=200,body=Speech),(status=400,body=ErrorBody),(status=404,body=ErrorBody),
        (status=409,body=ErrorBody),(status=503,body=ErrorBody),(status=500,body=ErrorBody)))]
pub(super) async fn change_live_key(
    State(s): State<AppState>,
    Path(id): Path<String>,
    EnvJson(b): EnvJson<LiveKeyChange>,
) -> Result<Json<Speech>, Failure> {
    let speech = s.core.speech();
    Ok(Json(
        speech
            .change_live_key(b.command_id, id, &b.name, b.value.as_deref())
            .await?,
    ))
}

#[utoipa::path(delete, path="/api/speech/live/keys/{id}", tag="speech",
    params(("id"=String,Path),SpeechKeyRemoval),
    responses((status=204),(status=404,body=ErrorBody),(status=409,body=ErrorBody),
        (status=503,body=ErrorBody),(status=500,body=ErrorBody)))]
pub(super) async fn remove_live_key(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<SpeechKeyRemoval>,
) -> Result<StatusCode, Failure> {
    s.core.speech().remove_live_key(q.command_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(put, path="/api/speech/live/key-order", tag="speech", request_body=LiveKeyOrder,
    responses((status=200,body=Speech),(status=400,body=ErrorBody),(status=409,body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn order_live_keys(
    State(s): State<AppState>,
    EnvJson(b): EnvJson<LiveKeyOrder>,
) -> Result<Json<Speech>, Failure> {
    let speech = s.core.speech();
    Ok(Json(speech.order_live_keys(b.command_id, b.ids).await?))
}

/// Spends no call. What it finds is kept as the key's state.
#[utoipa::path(post, path="/api/speech/live/keys/{id}/test", tag="speech",
    params(("id"=String,Path)),
    responses((status=200,body=SpeechTest),(status=404,body=ErrorBody),
        (status=503,body=ErrorBody),(status=500,body=ErrorBody)))]
pub(super) async fn test_live_key(
    State(s): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<SpeechTest>, Failure> {
    Ok(Json(s.core.speech().test_live_key(&id).await?))
}

/// The answer holds a pass for this one call, so it is never cached.
#[utoipa::path(post, path="/api/speech/live/calls", tag="speech", request_body=LiveCallRequest,
    responses((status=200,body=LiveCall),(status=400,body=ErrorBody),(status=404,body=ErrorBody),
        (status=409,body=ErrorBody),(status=502,body=ErrorBody)))]
pub(super) async fn open_live_call(
    State(s): State<AppState>,
    EnvJson(b): EnvJson<LiveCallRequest>,
) -> Result<Response, Failure> {
    let call = s.core.open_live_call(&b.thread_id, b.cut).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(call)).into_response())
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct SpokenWords {
    command_id: String,
    by: CallSpeaker,
    text: String,
}

/// Keeps one utterance of a live call in its conversation. It starts no turn.
#[utoipa::path(post, path="/api/threads/{id}/spoken", tag="speech", request_body=SpokenWords,
    params(("id" = ThreadId, Path, description = "The thread")),
    responses((status=204),(status=400,body=ErrorBody),(status=404,body=ErrorBody),
        (status=409,body=ErrorBody),(status=500,body=ErrorBody)))]
pub(super) async fn keep_spoken(
    State(s): State<AppState>,
    Path(thread): Path<ThreadId>,
    EnvJson(b): EnvJson<SpokenWords>,
) -> Result<StatusCode, Failure> {
    let threads = s.core.threads();
    threads
        .keep_spoken(b.command_id, &thread, b.by, &b.text)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
