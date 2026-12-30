//! One job: the marks a person draws on a page. `marks.js` draws them beside the page; this
//! reads them, keeps them over a reload, and tells the main page.
use super::{source, view, Browser, Picture};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc, time::Duration};
use tauri::{AppHandle, Emitter, Webview};
use url::Url;

const LAYER: &str = include_str!("marks.js");
const MOST: usize = 40;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Element,
    Pencil,
    Rectangle,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// `comment` is the person's. The rest is what the page says of itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    id: u32,
    kind: Kind,
    comment: String,
    selector: String,
    tag: String,
    role: String,
    name: String,
    words: String,
    dx: f64,
    dy: f64,
    width: f64,
    height: f64,
    points: Option<Vec<[f64; 2]>>,
    /// Whether its element is in the page, where, and whether that is on screen.
    found: bool,
    area: Option<Area>,
    seen: bool,
    #[serde(default)]
    component: Option<Component>,
}

/// Which component drew the element, when a page in development tells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    names: Vec<String>,
    /// Where the element is written, and where the component that wrote it is used.
    source: String,
    #[serde(default)]
    used: String,
}

/// What `component.js` answers.
#[derive(Debug, Deserialize)]
struct Said {
    names: Vec<String>,
    places: Vec<source::Place>,
}

fn cut(text: &mut String, most: usize) {
    if let Some((at, _)) = text.char_indices().nth(most) {
        text.truncate(at);
    }
}

#[derive(Debug, Deserialize)]
struct Layer {
    doc: String,
    place: String,
    title: String,
    on: bool,
    version: u64,
    sends: u64,
    toggles: u64,
    marks: Vec<Mark>,
}

impl Layer {
    /// The sizes `marks.js` keeps, held here again: a page decides what its elements are called.
    fn bounded(mut self) -> Self {
        self.marks.truncate(MOST);
        cut(&mut self.title, 300);
        cut(&mut self.place, 8192);
        for mark in &mut self.marks {
            cut(&mut mark.comment, 1000);
            cut(&mut mark.selector, 600);
            cut(&mut mark.words, 400);
            cut(&mut mark.name, 120);
            for short in [&mut mark.tag, &mut mark.role] {
                cut(short, 60);
            }
            if let Some(points) = &mut mark.points {
                points.truncate(600);
            }
        }
        self
    }
}

/// What the main page hears of one page's marks.
#[derive(Clone, Debug, Serialize)]
pub struct Marked {
    tab: u32,
    url: String,
    title: String,
    on: bool,
    marks: Vec<Mark>,
    /// The person pressed Send in the page.
    send: bool,
    /// The person pressed the shortcut in the page.
    toggle: bool,
}

/// The last that was read of a tab.
#[derive(Default)]
pub(super) struct Drawn {
    doc: String,
    place: String,
    version: u64,
    sends: u64,
    toggles: u64,
    on: bool,
    marks: Vec<Mark>,
    components: HashMap<u32, Option<Component>>,
    theme: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Change {
    Leave,
    Clear,
    Remove { id: u32 },
    Edit { id: u32 },
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".into())
}

impl Browser {
    /// Tells the layer something. It has nothing to answer, and may not be there.
    async fn tell(webview: &Webview, words: String) {
        let script = format!(
            "try {{ window.__shadowsMarks && window.__shadowsMarks.{words}; '' }} catch (error) {{ String(error) }}"
        );
        if let Some(problem) = view::beside(webview, script)
            .await
            .filter(|said| !said.is_empty())
        {
            eprintln!("browser.marks_failed: {problem}");
        }
    }

    pub async fn mark(
        &self,
        app: &AppHandle,
        tab: u32,
        theme: HashMap<String, String>,
        next: u32,
    ) -> Result<(), String> {
        let webview = Self::webview(app, tab).ok_or("browser_tab_gone")?;
        // A page that just opened may not have its layer yet.
        let install = format!("window.__shadowsMarks || ({LAYER});''");
        view::beside(&webview, install)
            .await
            .ok_or("browser_unavailable")?;
        Self::tell(&webview, format!("start({},{next})", json(&theme))).await;
        let _ = webview.set_focus();
        let mut drawn = self.drawn.lock().unwrap();
        drawn.entry(tab).or_default().theme = theme;
        Ok(())
    }

    pub async fn change_marks(
        &self,
        app: &AppHandle,
        tab: u32,
        change: Change,
    ) -> Result<(), String> {
        let webview = Self::webview(app, tab).ok_or("browser_tab_gone")?;
        let words = match change {
            Change::Leave => "leave()".into(),
            Change::Clear => "clear()".into(),
            Change::Remove { id } => format!("remove({id})"),
            Change::Edit { id } => format!("edit({id})"),
        };
        if matches!(change, Change::Edit { .. }) {
            let _ = webview.set_focus();
        }
        Self::tell(&webview, words).await;
        Ok(())
    }

    /// The page with its marks, and with what was typed in its fields covered. `last` takes the
    /// toolbar out of the way: it is the picture that is sent.
    pub async fn marks_picture(
        &self,
        app: &AppHandle,
        tab: u32,
        last: bool,
    ) -> Result<Picture, String> {
        let webview = Self::webview(app, tab).ok_or("browser_tab_gone")?;
        Self::tell(&webview, format!("pose(true,{last})")).await;
        // Two frames, for the page to draw it so.
        tokio::time::sleep(Duration::from_millis(60)).await;
        let png = view::picture(&webview).await;
        Self::tell(&webview, "pose(false)".into()).await;
        let png = png.ok_or("browser_picture_failed")?;
        let (url, title) = self.named(tab);
        Ok(Picture {
            url,
            title,
            png: base64::engine::general_purpose::STANDARD.encode(png),
        })
    }

    /// Reads the shown page's marks for as long as a page is open.
    pub(super) fn attend(self: &Arc<Self>, app: &AppHandle) {
        let (browser, app) = (Arc::downgrade(self), app.clone());
        tauri::async_runtime::spawn(async move {
            while let Some(browser) = browser.upgrade() {
                let (open, shown) = {
                    let inner = browser.inner.lock().unwrap();
                    let visible = inner.place.is_some_and(|place| place.visible);
                    (
                        !inner.tabs.is_empty(),
                        inner.active.filter(|_| visible).and_then(|id| {
                            let tab = inner.tabs.iter().find(|tab| tab.id == id)?;
                            Some((id, tab.loading))
                        }),
                    )
                };
                if !open {
                    let mut inner = browser.inner.lock().unwrap();
                    if inner.tabs.is_empty() {
                        inner.attending = false;
                        browser.drawn.lock().unwrap().clear();
                        return;
                    }
                }
                let mut pause = 400;
                if let Some((tab, loading)) = shown {
                    if let Some(webview) = Browser::webview(&app, tab) {
                        if browser.look(&app, tab, &webview, loading).await {
                            pause = 120;
                        }
                    }
                }
                drop(browser);
                tokio::time::sleep(Duration::from_millis(pause)).await;
            }
        });
    }

    /// Answers whether the person is marking now.
    async fn look(&self, app: &AppHandle, tab: u32, webview: &Webview, loading: bool) -> bool {
        let read = "window.__shadowsMarks ? window.__shadowsMarks.read() : ''";
        let Some(said) = view::beside(webview, read.into()).await else {
            return false;
        };
        if said.is_empty() {
            view::beside(webview, format!("window.__shadowsMarks || ({LAYER});''")).await;
            return false;
        }
        let Ok(layer) = serde_json::from_str::<Layer>(&said).map(Layer::bounded) else {
            return false;
        };
        let restore = {
            let mut all = self.drawn.lock().unwrap();
            let drawn = all.entry(tab).or_default();
            if drawn.doc == layer.doc && drawn.version == layer.version {
                return layer.on;
            }
            let again = drawn.doc != layer.doc;
            let had = drawn.on || !drawn.marks.is_empty();
            if again && had && drawn.place == layer.place && layer.version == 0 {
                if loading {
                    return true;
                }
                // The same page loaded again: its marks go back on it.
                let next = drawn.marks.iter().map(|mark| mark.id).max().unwrap_or(0) + 1;
                drawn.doc.clone_from(&layer.doc);
                (drawn.sends, drawn.toggles) = (0, 0);
                Some(format!(
                    "restore({},{next},{},{})",
                    json(&drawn.theme),
                    drawn.on,
                    json(&drawn.marks)
                ))
            } else {
                if again {
                    (drawn.sends, drawn.toggles) = (0, 0);
                    drawn.components.clear();
                    if !had && layer.version == 0 {
                        drawn.doc = layer.doc;
                        drawn.version = 0;
                        drawn.place = layer.place;
                        return false;
                    }
                }
                None
            }
        };
        if let Some(restore) = restore {
            Self::tell(webview, restore).await;
            return true;
        }
        let mut layer = layer;
        self.name_components(tab, webview, &mut layer.marks).await;
        let on = layer.on;
        let marked = {
            let mut all = self.drawn.lock().unwrap();
            let drawn = all.entry(tab).or_default();
            let marked = Marked {
                tab,
                url: layer.place.clone(),
                title: layer.title,
                on,
                marks: layer.marks.clone(),
                send: layer.sends > drawn.sends,
                toggle: layer.toggles > drawn.toggles,
            };
            drawn.doc = layer.doc;
            drawn.place = layer.place;
            drawn.version = layer.version;
            drawn.sends = layer.sends;
            drawn.toggles = layer.toggles;
            drawn.on = on;
            drawn.marks = layer.marks;
            marked
        };
        let _ = app.emit_to("main", "browser-marks", marked);
        on
    }

    async fn component(&self, tab: u32, said: Said) -> Component {
        let mut names = said.names;
        names.truncate(4);
        names.iter_mut().for_each(|name| cut(name, 80));
        let (mut source, mut used) = match Url::parse(&self.named(tab).0) {
            Ok(page) => source::places(said.places, &page, self.core().as_deref()).await,
            Err(_) => Default::default(),
        };
        cut(&mut source, 200);
        cut(&mut used, 200);
        Component {
            names,
            source,
            used,
        }
    }

    async fn name_components(&self, tab: u32, webview: &Webview, marks: &mut [Mark]) {
        for mark in marks {
            let known = {
                let mut all = self.drawn.lock().unwrap();
                let drawn = all.entry(tab).or_default();
                drawn.components.get(&mark.id).cloned()
            };
            mark.component = match known {
                Some(known) => known,
                None => {
                    let script = format!(
                        "({})({})",
                        include_str!("component.js").trim(),
                        json(&mark.selector)
                    );
                    let said = Self::ask(webview, &script).await;
                    let said = said.and_then(|said| serde_json::from_value::<Said>(said).ok());
                    let found = match said {
                        Some(said) => Some(self.component(tab, said).await),
                        None => None,
                    };
                    let mut all = self.drawn.lock().unwrap();
                    let drawn = all.entry(tab).or_default();
                    drawn.components.insert(mark.id, found.clone());
                    found
                }
            };
        }
    }
}
