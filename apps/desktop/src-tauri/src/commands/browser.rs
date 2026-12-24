//! The browser pane's commands. Only the main page has them; a page in the pane has none.
use crate::browser::{Act, MarkChange, Picture, Place, View};
use std::{collections::HashMap, sync::Arc};
use tauri::Manager;

type Desktop<'a> = tauri::State<'a, Arc<crate::app::DesktopApp>>;

fn main_only(webview: &tauri::Webview) -> Result<(), String> {
    if webview.label() != "main" {
        return Err("main_required".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn browser_open(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    url: String,
) -> Result<View, String> {
    main_only(&webview)?;
    let browser = desktop.browser().clone();
    browser.open(webview.app_handle(), &url).await
}
#[tauri::command]
pub async fn browser_state(webview: tauri::Webview, desktop: Desktop<'_>) -> Result<View, String> {
    main_only(&webview)?;
    let browser = desktop.browser().clone();
    Ok(browser.read(webview.app_handle()).await)
}
#[tauri::command]
pub async fn browser_navigate(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    tab: u32,
    url: String,
) -> Result<(), String> {
    main_only(&webview)?;
    desktop.browser().navigate(webview.app_handle(), tab, &url)
}
#[tauri::command]
pub async fn browser_act(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    tab: u32,
    act: Act,
) -> Result<(), String> {
    main_only(&webview)?;
    let browser = desktop.browser().clone();
    browser.act(webview.app_handle(), tab, act).await
}
#[tauri::command]
pub async fn browser_place(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    place: Option<Place>,
) -> Result<(), String> {
    main_only(&webview)?;
    let browser = desktop.browser().clone();
    browser.place(webview.app_handle(), place).await;
    Ok(())
}
#[tauri::command]
pub async fn browser_picture(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    tab: u32,
) -> Result<Picture, String> {
    main_only(&webview)?;
    let browser = desktop.browser().clone();
    browser.picture(webview.app_handle(), tab).await
}
/// Starts marking the page. `theme` is the shell's own colours, `next` the first number.
#[tauri::command]
pub async fn browser_mark(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    tab: u32,
    theme: HashMap<String, String>,
    next: u32,
) -> Result<(), String> {
    main_only(&webview)?;
    let browser = desktop.browser().clone();
    browser.mark(webview.app_handle(), tab, theme, next).await
}
#[tauri::command]
pub async fn browser_mark_change(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    tab: u32,
    change: MarkChange,
) -> Result<(), String> {
    main_only(&webview)?;
    let browser = desktop.browser().clone();
    let app = webview.app_handle();
    browser.change_marks(app, tab, change).await
}
#[tauri::command]
pub async fn browser_mark_picture(
    webview: tauri::Webview,
    desktop: Desktop<'_>,
    tab: u32,
    last: bool,
) -> Result<Picture, String> {
    main_only(&webview)?;
    let browser = desktop.browser().clone();
    browser.marks_picture(webview.app_handle(), tab, last).await
}
