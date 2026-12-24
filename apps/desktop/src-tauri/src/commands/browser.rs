//! The browser pane's commands. Only the main page has them; a page in the pane has none.
use crate::browser::{Act, Browser, Picture, Place, View};
use std::sync::Arc;
use tauri::Manager;

type Desktop<'a> = tauri::State<'a, Arc<crate::app::DesktopApp>>;

fn owned(webview: &tauri::Webview, desktop: &Desktop<'_>) -> Result<Arc<Browser>, String> {
    if webview.label() != "main" {
        return Err("main_required".into());
    }
    Ok(desktop.browser().clone())
}

#[tauri::command]
pub async fn browser_open(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    url: String,
) -> Result<View, String> {
    let browser = owned(&webview, &desktop)?;
    browser.open(webview.app_handle(), &url).await
}
#[tauri::command]
pub async fn browser_state(webview: tauri::Webview, desktop: Desktop<'_>) -> Result<View, String> {
    let browser = owned(&webview, &desktop)?;
    Ok(browser.read(webview.app_handle()).await)
}
#[tauri::command]
pub async fn browser_navigate(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    tab: u32,
    url: String,
) -> Result<(), String> {
    owned(&webview, &desktop)?.navigate(webview.app_handle(), tab, &url)
}
#[tauri::command]
pub async fn browser_act(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    tab: u32,
    act: Act,
) -> Result<(), String> {
    let browser = owned(&webview, &desktop)?;
    browser.act(webview.app_handle(), tab, act).await
}
#[tauri::command]
pub async fn browser_place(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    place: Option<Place>,
) -> Result<(), String> {
    let browser = owned(&webview, &desktop)?;
    browser.place(webview.app_handle(), place).await;
    Ok(())
}
#[tauri::command]
pub async fn browser_picture(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    tab: u32,
) -> Result<Picture, String> {
    let browser = owned(&webview, &desktop)?;
    browser.picture(webview.app_handle(), tab).await
}
#[tauri::command]
pub async fn browser_pick(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    tab: u32,
) -> Result<Option<Picture>, String> {
    let browser = owned(&webview, &desktop)?;
    browser.pick(webview.app_handle(), tab).await
}
#[tauri::command]
pub async fn browser_pick_stop(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
) -> Result<(), String> {
    owned(&webview, &desktop)?.stop_picking();
    Ok(())
}
