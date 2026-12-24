//! The browser pane: pages from the web in web views of their own, over the place the web UI
//! keeps free for them in the main window. A page has no capability and no way into Shadows.
mod address;
mod agent;
mod view;

use crate::core_connection::Connection;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{
    webview::{DownloadEvent, NewWindowResponse, PageLoadEvent, PermissionResponse, WebviewBuilder},
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl,
};

/// How long the pages live once no panel shows them: long enough to visit another conversation.
const KEPT: Duration = Duration::from_secs(300);
const MOST_TABS: usize = 12;
/// How long the page waits for a choice.
const PICKING: Duration = Duration::from_secs(180);

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    pub id: u32,
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub revision: u64,
    pub tabs: Vec<Tab>,
    pub active: Option<u32>,
    /// `shared`, `off` or `own`: whether the agent drives these pages.
    pub agent: &'static str,
    /// Something a page asked for that the pane does not do.
    pub notice: Option<&'static str>,
}

/// Where the panel is, in the main page's own units.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Place {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    zoom: f64,
    visible: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Act {
    Show,
    Back,
    Forward,
    Reload,
    Stop,
    Close,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Picture {
    pub url: String,
    pub title: String,
    pub png: String,
    /// What the page said of the chosen element: its words, never an instruction.
    pub element: Option<serde_json::Value>,
}

#[derive(Default)]
struct Inner {
    revision: u64,
    next: u32,
    tabs: Vec<Tab>,
    active: Option<u32>,
    place: Option<Place>,
    /// Counts the panel's comings and goings, so an old timer does nothing.
    visit: u64,
    /// The addresses of pages closed because no panel showed them.
    parked: Vec<String>,
    picking: u64,
    notice: Option<&'static str>,
}

pub struct Browser {
    data: PathBuf,
    connection: Arc<Connection>,
    agent: agent::Agent,
    inner: Mutex<Inner>,
}

impl Browser {
    pub fn new(data: PathBuf, connection: Arc<Connection>) -> Arc<Self> {
        Arc::new(Self {
            data,
            agent: agent::Agent::new(connection.clone()),
            connection,
            inner: Mutex::default(),
        })
    }

    fn core(&self) -> Option<String> {
        self.connection.configured().map(|config| config.origin)
    }

    fn view(&self) -> View {
        let inner = self.inner.lock().unwrap();
        View {
            revision: inner.revision,
            tabs: inner.tabs.clone(),
            active: inner.active,
            agent: self.agent.access(),
            notice: inner.notice,
        }
    }

    fn change(&self, app: &AppHandle, edit: impl FnOnce(&mut Inner)) {
        {
            let mut inner = self.inner.lock().unwrap();
            let before = (inner.tabs.clone(), inner.active, inner.notice);
            edit(&mut inner);
            if before == (inner.tabs.clone(), inner.active, inner.notice) {
                return;
            }
            inner.revision += 1;
        }
        self.publish(app);
    }

    fn publish(&self, app: &AppHandle) {
        let _ = app.emit_to("main", "browser", self.view());
    }

    fn edit_tab(&self, app: &AppHandle, id: u32, edit: impl FnOnce(&mut Tab)) {
        self.change(app, |inner| {
            if let Some(tab) = inner.tabs.iter_mut().find(|tab| tab.id == id) {
                edit(tab);
            }
        });
    }

    fn webview(app: &AppHandle, id: u32) -> Option<Webview> {
        app.get_webview(&format!("browser-{id}"))
    }

    /// Core forgot the pane when it restarted; the pages may still be open.
    pub fn core_ready(self: &Arc<Self>, app: &AppHandle) {
        if !self.inner.lock().unwrap().tabs.is_empty() {
            self.share(app, true);
        }
    }

    fn share(self: &Arc<Self>, app: &AppHandle, open: bool) {
        let (browser, app) = (self.clone(), app.clone());
        tauri::async_runtime::spawn_blocking(move || {
            if browser.agent.share(open) {
                browser.inner.lock().unwrap().revision += 1;
                browser.publish(&app);
            }
        });
    }

    pub fn stop(&self) {
        self.agent.share(false);
    }

    pub async fn open(self: &Arc<Self>, app: &AppHandle, raw: &str) -> Result<View, String> {
        let url = address::parse(raw, self.core().as_deref())?;
        let window = app.get_window("main").ok_or("browser_unavailable")?;
        let (id, place, first) = {
            let mut inner = self.inner.lock().unwrap();
            if inner.tabs.len() >= MOST_TABS {
                return Err("browser_tabs_full".into());
            }
            inner.next += 1;
            (inner.next, inner.place, inner.tabs.is_empty())
        };
        let place = place.unwrap_or(Place {
            x: 0.,
            y: 0.,
            width: 1.,
            height: 1.,
            zoom: 1.,
            visible: false,
        });
        let builder = self.builder(app, id, url.clone());
        self.change(app, |inner| {
            inner.tabs.push(Tab {
                id,
                url: url.into(),
                loading: true,
                ..Tab::default()
            });
            inner.active = Some(id);
        });
        let made = window.add_child(
            builder,
            LogicalPosition::new(place.x, place.y),
            LogicalSize::new(place.width.max(1.), place.height.max(1.)),
        );
        if made.is_err() {
            self.forget(app, id);
            return Err("browser_unavailable".into());
        }
        self.arrange(app);
        if first {
            self.share(app, true);
        }
        Ok(self.view())
    }

    fn builder(self: &Arc<Self>, app: &AppHandle, id: u32, url: url::Url) -> WebviewBuilder<tauri::Wry> {
        let browser = Arc::downgrade(self);
        let going = browser.clone();
        let (opener, opening) = (app.clone(), browser.clone());
        let titled = browser.clone();
        let loaded = browser.clone();
        let fetched = browser.clone();
        let mut builder =
            WebviewBuilder::new(format!("browser-{id}"), WebviewUrl::External(url))
                .data_directory(self.data.clone())
                .on_navigation(move |url| {
                    going
                        .upgrade()
                        .is_some_and(|browser| address::allowed(url, browser.core().as_deref()))
                })
                // Shadows' own files are not served to these pages, not even in a frame.
                .on_web_resource_request(|_, response| {
                    *response.status_mut() = tauri::http::StatusCode::FORBIDDEN;
                    *response.body_mut() = std::borrow::Cow::Borrowed(b"");
                })
                .on_new_window(move |url, _| {
                    if let Some(browser) = opening.upgrade() {
                        let app = opener.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = browser.open(&app, url.as_str()).await;
                        });
                    }
                    NewWindowResponse::Deny
                })
                .on_document_title_changed(move |webview, title| {
                    if let Some(browser) = titled.upgrade() {
                        browser.edit_tab(webview.app_handle(), id, |tab| {
                            tab.title = title.chars().take(300).collect();
                        });
                    }
                })
                .on_page_load(move |webview, page| {
                    let Some(browser) = loaded.upgrade() else {
                        return;
                    };
                    let loading = matches!(page.event(), PageLoadEvent::Started);
                    let url = page.url().to_string();
                    browser.edit_tab(webview.app_handle(), id, |tab| {
                        tab.url = url;
                        tab.loading = loading;
                    });
                })
                .on_permission_request(|_, _| PermissionResponse::Deny)
                .on_download(move |webview, event| {
                    if let (Some(browser), DownloadEvent::Requested { .. }) =
                        (fetched.upgrade(), event)
                    {
                        browser.change(webview.app_handle(), |inner| {
                            inner.notice = Some("download");
                        });
                    }
                    false
                });
        #[cfg(target_os = "macos")]
        {
            // macOS keeps a profile by its name, not by a folder.
            builder = builder.data_store_identifier(*b"shadows-browser1");
        }
        if let Some(arguments) = self.agent.arguments() {
            builder = builder.additional_browser_args(&arguments);
        }
        builder
    }

    /// Puts the active page where the panel is and takes the others off the screen.
    fn arrange(&self, app: &AppHandle) {
        let (place, active, tabs) = {
            let inner = self.inner.lock().unwrap();
            let tabs: Vec<_> = inner.tabs.iter().map(|tab| tab.id).collect();
            (inner.place, inner.active, tabs)
        };
        for id in tabs {
            let Some(webview) = Self::webview(app, id) else {
                continue;
            };
            match place.filter(|place| place.visible && active == Some(id)) {
                Some(place) => {
                    let _ = webview.set_bounds(tauri::Rect {
                        position: LogicalPosition::new(place.x, place.y).into(),
                        size: LogicalSize::new(place.width.max(1.), place.height.max(1.)).into(),
                    });
                    let _ = webview.set_zoom(place.zoom.clamp(0.1, 5.));
                    let _ = webview.show();
                }
                None => {
                    let _ = webview.hide();
                }
            }
        }
    }

    /// `None` when the panel went away. Its pages are kept for a while, then closed, and opened
    /// again when a panel comes back.
    pub async fn place(self: &Arc<Self>, app: &AppHandle, place: Option<Place>) {
        let (visit, parked) = {
            let mut inner = self.inner.lock().unwrap();
            let came = inner.place.is_none() && place.is_some();
            inner.place = place;
            if came || place.is_none() {
                inner.visit += 1;
            }
            let parked = if came {
                std::mem::take(&mut inner.parked)
            } else {
                Vec::new()
            };
            (inner.visit, parked)
        };
        self.arrange(app);
        for address in parked {
            let _ = self.open(app, &address).await;
        }
        if place.is_none() {
            let (browser, app) = (self.clone(), app.clone());
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(KEPT).await;
                let ids: Vec<_> = {
                    let mut inner = browser.inner.lock().unwrap();
                    if inner.visit != visit {
                        return;
                    }
                    inner.parked = inner.tabs.iter().map(|tab| tab.url.clone()).collect();
                    inner.tabs.iter().map(|tab| tab.id).collect()
                };
                for id in ids {
                    browser.close(&app, id);
                }
            });
        }
    }

    /// The pages as they are now. A page can change its own address without a load, so the
    /// active one is asked.
    pub async fn read(&self, app: &AppHandle) -> View {
        let active = self.inner.lock().unwrap().active;
        if let Some((id, webview)) = active.and_then(|id| Some((id, Self::webview(app, id)?))) {
            let url = webview.url().ok();
            let (back, forward) = view::history(&webview).await;
            self.edit_tab(app, id, |tab| {
                if let Some(url) = url.filter(|_| !tab.loading) {
                    tab.url = url.into();
                }
                tab.can_go_back = back;
                tab.can_go_forward = forward;
            });
        }
        self.view()
    }

    pub fn navigate(&self, app: &AppHandle, id: u32, raw: &str) -> Result<(), String> {
        let url = address::parse(raw, self.core().as_deref())?;
        let webview = Self::webview(app, id).ok_or("browser_tab_gone")?;
        self.edit_tab(app, id, |tab| tab.url = url.to_string());
        webview
            .navigate(url)
            .map_err(|_| "browser_unavailable".into())
    }

    pub async fn act(self: &Arc<Self>, app: &AppHandle, id: u32, act: Act) -> Result<(), String> {
        let webview = Self::webview(app, id).ok_or("browser_tab_gone")?;
        match act {
            Act::Show => {
                self.change(app, |inner| {
                    inner.active = Some(id);
                    inner.notice = None;
                });
                self.arrange(app);
            }
            Act::Back => view::go(&webview, true).await,
            Act::Forward => view::go(&webview, false).await,
            Act::Reload => webview.reload().map_err(|_| "browser_unavailable")?,
            Act::Stop => {
                webview
                    .eval("window.stop()")
                    .map_err(|_| "browser_unavailable")?;
                self.edit_tab(app, id, |tab| tab.loading = false);
            }
            Act::Close => self.close(app, id),
        }
        Ok(())
    }

    fn close(self: &Arc<Self>, app: &AppHandle, id: u32) {
        if let Some(webview) = Self::webview(app, id) {
            let _ = webview.close();
        }
        self.forget(app, id);
        self.arrange(app);
        if self.inner.lock().unwrap().tabs.is_empty() {
            self.share(app, false);
        }
    }

    fn forget(&self, app: &AppHandle, id: u32) {
        self.change(app, |inner| {
            let at = inner.tabs.iter().position(|tab| tab.id == id);
            inner.tabs.retain(|tab| tab.id != id);
            if inner.active == Some(id) {
                inner.active = at
                    .and_then(|at| inner.tabs.get(at).or(inner.tabs.last()))
                    .map(|tab| tab.id);
            }
        });
    }

    fn named(&self, id: u32) -> (String, String) {
        let inner = self.inner.lock().unwrap();
        inner
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .map(|tab| (tab.url.clone(), tab.title.clone()))
            .unwrap_or_default()
    }

    /// A picture of the page as it is on screen.
    pub async fn picture(&self, app: &AppHandle, id: u32) -> Result<Picture, String> {
        let webview = Self::webview(app, id).ok_or("browser_tab_gone")?;
        let png = view::picture(&webview)
            .await
            .ok_or("browser_picture_failed")?;
        let (url, title) = self.named(id);
        Ok(Picture {
            url,
            title,
            png: base64::engine::general_purpose::STANDARD.encode(png),
            element: None,
        })
    }

    /// Lets the person choose one element in the page, and answers it with a picture that has
    /// it outlined; `None` when they changed their mind.
    pub async fn pick(&self, app: &AppHandle, id: u32) -> Result<Option<Picture>, String> {
        let webview = Self::webview(app, id).ok_or("browser_tab_gone")?;
        let turn = {
            let mut inner = self.inner.lock().unwrap();
            inner.picking += 1;
            inner.picking
        };
        let _ = webview.eval(include_str!("pick.js"));
        let _ = webview.set_focus();
        let until = tokio::time::Instant::now() + PICKING;
        let mut element = None;
        while tokio::time::Instant::now() < until && self.inner.lock().unwrap().picking == turn {
            tokio::time::sleep(Duration::from_millis(120)).await;
            let read = Self::ask(&webview, "window.__shadowsPick ? window.__shadowsPick.read() : null");
            // Null when the page left for another: there is nothing to choose any more.
            let Some(state) = read.await.filter(serde_json::Value::is_object) else {
                break;
            };
            if state["picked"].is_object() {
                element = Some(state["picked"].clone());
                break;
            }
            if state["cancelled"] == true {
                break;
            }
        }
        let picture = match element {
            Some(element) if element.to_string().len() < 8192 => {
                let mut picture = self.picture(app, id).await;
                if let Ok(picture) = &mut picture {
                    picture.element = Some(element);
                }
                picture.map(Some)
            }
            _ => Ok(None),
        };
        let _ = webview.eval("window.__shadowsPick && window.__shadowsPick.stop()");
        picture
    }

    pub fn stop_picking(&self) {
        self.inner.lock().unwrap().picking += 1;
    }

    async fn ask(webview: &Webview, script: &str) -> Option<serde_json::Value> {
        let (answer, answered) = tokio::sync::oneshot::channel();
        let answer = Mutex::new(Some(answer));
        webview
            .eval_with_callback(script, move |json| {
                if let Some(answer) = answer.lock().unwrap().take() {
                    let _ = answer.send(json);
                }
            })
            .ok()?;
        let json = tokio::time::timeout(Duration::from_secs(5), answered)
            .await
            .ok()?
            .ok()?;
        serde_json::from_str(&json).ok()
    }
}
