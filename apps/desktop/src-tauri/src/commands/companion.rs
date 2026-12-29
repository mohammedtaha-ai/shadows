use crate::windows::companion::{self, state::CompanionState};
use tauri::Manager;
pub fn allowed_caller(label: &str, command: &str) -> bool {
    match command {
        "companion_state" | "select_companion_agent" => matches!(label, "main" | "companion"),
        "companion_send"
        | "companion_panel"
        | "answer_companion_permission"
        | "companion_input"
        | "companion_ready"
        | "companion_failed"
        | "drag_companion"
        | "request_live_call"
        | "open_main_from_companion" => label == "companion",
        "share_live_call"
        | "show_main"
        | "set_companion_visible"
        | "set_companion_paused"
        | "auth_action"
        | "aylul_call"
        | "cancel_login"
        | "companion_binding"
        | "target_companion_thread"
        | "set_companion_previews"
        | "navigation_snapshot"
        | "desktop_preferences"
        | "set_desktop_preferences"
        | "refresh_companion_appearance"
        | "ack_navigation"
        | "hide_main" => label == "main",
        _ => false,
    }
}
pub(super) fn guard(window: &tauri::Webview, name: &str) -> Result<(), String> {
    if !allowed_caller(window.label(), name) {
        return Err("surface_refused".into());
    }
    if window.label() == "companion" {
        let current = window
            .app_handle()
            .get_webview_window("companion")
            .ok_or("surface_refused")?;
        #[cfg(windows)]
        if window.window().hwnd().ok() != current.hwnd().ok() {
            return Err("surface_refused".into());
        }
        #[cfg(not(windows))]
        let _ = current;
    }
    Ok(())
}
#[tauri::command]
pub async fn companion_panel(
    window: tauri::Webview,
    desktop: tauri::State<'_, std::sync::Arc<crate::app::DesktopApp>>,
    open: bool,
) -> Result<CompanionState, String> {
    guard(&window, "companion_panel")?;
    desktop.presence().companion_panel(open).await
}
#[tauri::command]
pub async fn answer_companion_permission(
    window: tauri::Webview,
    desktop: tauri::State<'_, std::sync::Arc<crate::app::DesktopApp>>,
    thread_id: String,
    request_id: String,
    option_id: String,
    command_id: String,
) -> Result<crate::presence::PermissionAnswerReply, String> {
    guard(&window, "answer_companion_permission")?;
    desktop
        .presence()
        .answer_companion_permission(thread_id, request_id, option_id, command_id)
        .await
}
#[tauri::command]
pub async fn companion_state(
    window: tauri::Webview,
    desktop: tauri::State<'_, std::sync::Arc<crate::app::DesktopApp>>,
) -> Result<CompanionState, String> {
    guard(&window, "companion_state")?;
    let store = desktop.companion();
    companion::on_ui(window.app_handle().clone(), move |_app| {
        Ok(companion::snapshot(&store))
    })
    .await
}
#[tauri::command]
pub async fn companion_send(
    window: tauri::Webview,
    desktop: tauri::State<'_, std::sync::Arc<crate::app::DesktopApp>>,
    submission: crate::presence::Submission,
) -> Result<crate::presence::Sent, String> {
    guard(&window, "companion_send")?;
    let owner = desktop.presence().clone();
    tauri::async_runtime::spawn_blocking(move || owner.send(submission).map_err(str::to_owned))
        .await
        .map_err(|_| "companion_send_failed".to_string())?
}
#[tauri::command]
pub async fn companion_input(
    window: tauri::Webview,
    desktop: tauri::State<'_, std::sync::Arc<crate::app::DesktopApp>>,
    open: bool,
) -> Result<CompanionState, String> {
    guard(&window, "companion_input")?;
    let store = desktop.companion();
    companion::on_ui(window.app_handle().clone(), move |app| {
        companion::input::set_input(app, &store, open)
    })
    .await
}
#[tauri::command]
pub async fn companion_ready(
    window: tauri::Webview,
    desktop: tauri::State<'_, std::sync::Arc<crate::app::DesktopApp>>,
) -> Result<CompanionState, String> {
    guard(&window, "companion_ready")?;
    let store = desktop.companion();
    companion::on_ui(window.app_handle().clone(), move |app| {
        companion::ready(app, &store)
    })
    .await
}
#[tauri::command]
pub async fn companion_failed(
    window: tauri::Webview,
    desktop: tauri::State<'_, std::sync::Arc<crate::app::DesktopApp>>,
) -> Result<CompanionState, String> {
    guard(&window, "companion_failed")?;
    let store = desktop.companion();
    companion::on_ui(window.app_handle().clone(), move |app| {
        companion::failed(app, &store)
    })
    .await
}
#[tauri::command]
pub async fn set_companion_visible(
    window: tauri::Webview,
    desktop: tauri::State<'_, std::sync::Arc<crate::app::DesktopApp>>,
    visible: bool,
) -> Result<CompanionState, String> {
    guard(&window, "set_companion_visible")?;
    let store = desktop.companion();
    companion::on_ui(window.app_handle().clone(), move |app| {
        companion::set_visible(app, &store, visible)
    })
    .await
}
#[tauri::command]
pub async fn set_companion_paused(
    window: tauri::Webview,
    desktop: tauri::State<'_, std::sync::Arc<crate::app::DesktopApp>>,
    paused: bool,
) -> Result<CompanionState, String> {
    guard(&window, "set_companion_paused")?;
    let store = desktop.companion();
    companion::on_ui(window.app_handle().clone(), move |app| {
        companion::set_paused(app, &store, paused)
    })
    .await
}
#[tauri::command]
pub async fn drag_companion(
    window: tauri::Webview,
    desktop: tauri::State<'_, std::sync::Arc<crate::app::DesktopApp>>,
) -> Result<(), String> {
    guard(&window, "drag_companion")?;
    let store = desktop.companion();
    companion::on_ui(window.app_handle().clone(), move |app| {
        companion::drag(app, &store)
    })
    .await
}
#[tauri::command]
pub async fn open_main_from_companion(
    window: tauri::Webview,
    desktop: tauri::State<'_, std::sync::Arc<crate::app::DesktopApp>>,
    target: Option<String>,
) -> Result<(), String> {
    guard(&window, "open_main_from_companion")?;
    desktop.presence().open_main_from_companion(target).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn companion_callers_are_restricted_for_every_operation() {
        for label in ["main", "companion", "unknown"] {
            for name in [
                "companion_send",
                "companion_panel",
                "answer_companion_permission",
                "companion_input",
                "companion_ready",
                "companion_failed",
                "companion_state",
                "set_companion_visible",
                "set_companion_paused",
                "drag_companion",
                "open_main_from_companion",
                "request_live_call",
                "share_live_call",
                "show_main",
                "auth_action",
                "aylul_call",
                "cancel_login",
                "hide_main",
                "companion_binding",
                "select_companion_agent",
                "target_companion_thread",
                "set_companion_previews",
                "navigation_snapshot",
                "ack_navigation",
                "refresh_companion_appearance",
                "desktop_preferences",
                "set_desktop_preferences",
            ] {
                let expected = match name {
                    "companion_state" | "select_companion_agent" => {
                        label == "main" || label == "companion"
                    }
                    "companion_send"
                    | "companion_panel"
                    | "answer_companion_permission"
                    | "companion_input"
                    | "companion_ready"
                    | "companion_failed"
                    | "drag_companion"
                    | "request_live_call"
                    | "open_main_from_companion" => label == "companion",
                    _ => label == "main",
                };
                assert_eq!(allowed_caller(label, name), expected, "{label} {name}");
            }
        }
        assert!(!allowed_caller("main", "unknown_operation"));
    }
}
