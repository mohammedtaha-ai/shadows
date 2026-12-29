use crate::core_connection::{config::LaunchConfig, programs::Found, ConnectionView};
use std::sync::Arc;

fn main_only(window: &tauri::Webview) -> Result<(), String> {
    if window.label() == "main" {
        Ok(())
    } else {
        Err("main_required".into())
    }
}
#[tauri::command]
pub fn desktop_connection(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
) -> Result<ConnectionView, String> {
    main_only(&window)?;
    let connection = desktop.connection();
    Ok(connection.snapshot())
}
#[tauri::command]
pub fn desktop_connection_config(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
) -> Result<Option<LaunchConfig>, String> {
    main_only(&window)?;
    let connection = desktop.connection();
    Ok(connection.configured())
}
#[tauri::command]
pub fn save_desktop_connection(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
    config: LaunchConfig,
) -> Result<bool, String> {
    main_only(&window)?;
    let connection = desktop.connection();
    let changed = connection.save(config).map_err(str::to_owned)?;
    if changed {
        let connection = connection.clone();
        tauri::async_runtime::spawn_blocking(move || connection.retry());
    }
    Ok(changed)
}
#[tauri::command]
pub async fn retry_desktop_connection(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
) -> Result<ConnectionView, String> {
    main_only(&window)?;
    let connection = desktop.connection();
    let connection = connection.clone();
    tauri::async_runtime::spawn_blocking(move || connection.retry())
        .await
        .map_err(|_| "core_unavailable".into())
}
#[tauri::command]
pub async fn restart_desktop_connection(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
) -> Result<ConnectionView, String> {
    main_only(&window)?;
    let connection = desktop.connection().clone();
    tauri::async_runtime::spawn_blocking(move || connection.restart())
        .await
        .map_err(|_| "core_unavailable".into())
}
#[tauri::command]
pub async fn found_programs(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
) -> Result<Found, String> {
    main_only(&window)?;
    let connection = desktop.connection().clone();
    tauri::async_runtime::spawn_blocking(move || Found::look(connection.root()))
        .await
        .map_err(|_| "core_unavailable".into())
}
/// Starts Core with what was found, in Shadows' own folder. No path crosses this boundary.
#[tauri::command]
pub async fn use_found_programs(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
) -> Result<bool, String> {
    main_only(&window)?;
    let connection = desktop.connection().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let origin = connection.configured().map(|config| config.origin);
        let config = Found::look(connection.root()).configuration(connection.root(), origin)?;
        let changed = connection.save(config)?;
        tauri::async_runtime::spawn_blocking(move || connection.retry());
        Ok(changed)
    })
    .await
    .map_err(|_| "core_unavailable")?
    .map_err(|error: &str| error.to_owned())
}
#[tauri::command]
pub async fn install_adapter(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
) -> Result<Found, String> {
    main_only(&window)?;
    let connection = desktop.connection().clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::core_connection::programs::install_adapter(connection.root())?;
        Ok(Found::look(connection.root()))
    })
    .await
    .map_err(|_| "adapter_install_failed")?
    .map_err(|error: &str| error.to_owned())
}
#[tauri::command]
pub fn open_external(window: tauri::Webview, url: String) -> Result<(), String> {
    main_only(&window)?;
    let parsed = url::Url::parse(&url).map_err(|_| "external_url_invalid")?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || url.len() > 4096
    {
        return Err("external_url_invalid".into());
    }
    crate::open_url::open(&parsed).map_err(|_| "external_open_failed".into())
}

#[tauri::command]
pub fn companion_binding(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
) -> Result<crate::presence::BindingView, String> {
    main_only(&window)?;
    let presence = desktop.presence();
    presence.snapshot().map_err(str::to_owned)
}
#[tauri::command]
pub async fn select_companion_agent(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
    agent: Option<String>,
) -> Result<crate::presence::BindingView, String> {
    super::companion::guard(&window, "select_companion_agent")?;
    desktop.presence().select_companion_agent(agent).await
}
#[tauri::command]
pub async fn target_companion_thread(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
    thread_id: String,
    expected_generation: u64,
) -> Result<crate::presence::BindingView, String> {
    main_only(&window)?;
    desktop
        .presence()
        .target_companion_thread(thread_id, expected_generation)
        .await
}
#[tauri::command]
pub fn set_companion_previews(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
    enabled: bool,
) -> Result<crate::presence::BindingView, String> {
    main_only(&window)?;
    let presence = desktop.presence();
    presence.previews(enabled).map_err(str::to_owned)
}
#[tauri::command]
pub fn navigation_snapshot(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
) -> Result<Option<crate::navigation::PendingNavigation>, String> {
    main_only(&window)?;
    let navigation = desktop.navigation();
    Ok(navigation.snapshot())
}
#[tauri::command]
pub fn ack_navigation(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
    revision: u64,
) -> Result<(), String> {
    main_only(&window)?;
    let navigation = desktop.navigation();
    navigation.ack(revision);
    Ok(())
}

#[tauri::command]
pub async fn refresh_companion_appearance(
    window: tauri::Webview,
    desktop: tauri::State<'_, Arc<crate::app::DesktopApp>>,
) -> Result<crate::presence::RefreshAppearanceReply, String> {
    main_only(&window)?;
    desktop
        .presence()
        .refresh_appearance()
        .await
        .map_err(str::to_owned)
}
