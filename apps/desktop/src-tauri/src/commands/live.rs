//! A live call between the two windows: the main page holds it, the character shows it and asks
//! for it. Nothing is kept here; each message goes to the other window and is gone.
use super::companion::guard;
use tauri::{Emitter, Manager};

#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LiveCallView {
    phase: Phase,
    agent: Option<String>,
    speaker: Option<Speaker>,
    /// How loud the speaker is, 0 to 1.
    loudness: f32,
    working: bool,
    muted: bool,
    /// The voice's latest words.
    words: Option<String>,
    problem: Option<String>,
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    Calling,
    Talking,
    Ended,
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Speaker {
    Person,
    Voice,
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LiveRequest {
    Start,
    Mute,
    End,
}

impl LiveCallView {
    fn valid(&self) -> bool {
        let short = |text: &Option<String>, most: usize| {
            text.as_ref().is_none_or(|t| t.chars().count() <= most)
        };
        (0.0..=1.0).contains(&self.loudness)
            && short(&self.agent, 128)
            && short(&self.words, 240)
            && short(&self.problem, 240)
    }
}

/// The main page tells the character how its call stands; `None` when there is none.
#[tauri::command]
pub async fn share_live_call(
    window: tauri::Webview,
    call: Option<LiveCallView>,
) -> Result<(), String> {
    guard(&window, "share_live_call")?;
    if call.as_ref().is_some_and(|call| !call.valid()) {
        return Err("live_call_invalid".into());
    }
    window
        .app_handle()
        .emit_to("companion", "live-call", call)
        .map_err(|_| "live_call_failed".into())
}

/// The person pressed one of the character's call buttons.
#[tauri::command]
pub async fn request_live_call(window: tauri::Webview, request: LiveRequest) -> Result<(), String> {
    guard(&window, "request_live_call")?;
    window
        .app_handle()
        .emit_to("main", "live-request", request)
        .map_err(|_| "live_call_failed".into())
}

/// Opens the main window for a call that cannot start behind it: some webviews give the
/// microphone to a page only once it is seen.
#[tauri::command]
pub async fn show_main(window: tauri::Webview) -> Result<(), String> {
    guard(&window, "show_main")?;
    crate::windows::companion::on_ui(window.app_handle().clone(), |app| {
        crate::windows::open_main(app).map_err(|_| "main_open_failed".into())
    })
    .await
}
