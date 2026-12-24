//! One job: what each system's web view answers and Tauri does not: its history, its picture, and a
//! script in a world the page cannot see.
use tauri::Webview;

/// Whether the page can go back and forward.
pub type History = (bool, bool);

/// Asks on the main thread, where every web view lives, and waits here.
async fn ask<T: Send + 'static>(
    webview: &Webview,
    read: impl FnOnce(tauri::webview::PlatformWebview, tokio::sync::oneshot::Sender<T>) + Send + 'static,
) -> Option<T> {
    let (answer, answered) = tokio::sync::oneshot::channel();
    webview.with_webview(move |view| read(view, answer)).ok()?;
    tokio::time::timeout(std::time::Duration::from_secs(5), answered)
        .await
        .ok()?
        .ok()
}

pub async fn history(webview: &Webview) -> History {
    ask(webview, |view, answer| {
        let _ = answer.send(platform::history(&view));
    })
    .await
    .unwrap_or_default()
}

pub async fn go(webview: &Webview, back: bool) {
    ask(webview, move |view, answer| {
        platform::go(&view, back);
        let _ = answer.send(());
    })
    .await;
}

/// The part of the page that is on screen, as PNG.
pub async fn picture(webview: &Webview) -> Option<Vec<u8>> {
    ask(webview, platform::picture).await.flatten()
}

/// Runs `script`, whose answer is a string, beside the page and not in it: it sees the page's
/// elements, and the page sees neither its variables nor its listeners.
pub async fn beside(webview: &Webview, script: String) -> Option<String> {
    ask(webview, move |view, answer| {
        platform::beside(view, &script, answer)
    })
    .await
    .flatten()
}

/// Keeps that world for as long as the web view lives: WebKit forgets one that nothing holds.
pub async fn hold(webview: &Webview) {
    ask(webview, |view, answer| {
        platform::hold(&view);
        let _ = answer.send(());
    })
    .await;
}

/// The name of that world.
const WORLD: &str = "Shadows";

type Words = tokio::sync::oneshot::Sender<Option<String>>;
type Picture = tokio::sync::oneshot::Sender<Option<Vec<u8>>>;

#[cfg(target_os = "linux")]
mod platform {
    use super::{History, Picture, Words, WORLD};
    use javascriptcore::ValueExt;
    use tauri::webview::PlatformWebview;
    use webkit2gtk::{
        gio::Cancellable, SnapshotOptions, SnapshotRegion, UserContentInjectedFrames,
        UserContentManagerExt, UserScript, UserScriptInjectionTime, WebViewExt,
    };

    pub fn history(view: &PlatformWebview) -> History {
        let view = view.inner();
        (view.can_go_back(), view.can_go_forward())
    }
    pub fn go(view: &PlatformWebview, back: bool) {
        let view = view.inner();
        if back {
            view.go_back();
        } else {
            view.go_forward();
        }
    }
    pub fn hold(view: &PlatformWebview) {
        if let Some(scripts) = view.inner().user_content_manager() {
            // A script that says nothing would be left out, and the world with it.
            scripts.add_script(&UserScript::for_world(
                "window.__shadows = true",
                UserContentInjectedFrames::TopFrame,
                UserScriptInjectionTime::Start,
                WORLD,
                &[],
                &[],
            ));
        }
    }
    pub fn beside(view: PlatformWebview, script: &str, answer: Words) {
        view.inner().evaluate_javascript(
            script,
            Some(WORLD),
            None,
            Cancellable::NONE,
            move |said| {
                let said = said.ok().filter(|said| said.is_string());
                let _ = answer.send(said.map(|said| said.to_str().into()));
            },
        );
    }
    pub fn picture(view: PlatformWebview, answer: Picture) {
        view.inner().snapshot(
            SnapshotRegion::Visible,
            SnapshotOptions::empty(),
            Cancellable::NONE,
            move |taken| {
                let png = taken.ok().and_then(|surface| {
                    let surface = cairo::ImageSurface::try_from(surface).ok()?;
                    let mut png = Vec::new();
                    surface.write_to_png(&mut png).ok()?;
                    Some(png)
                });
                let _ = answer.send(png);
            },
        );
    }
}

#[cfg(windows)]
mod platform {
    use super::{History, Picture, Words, WORLD};
    use tauri::webview::PlatformWebview;
    use webview2_com::{
        CallDevToolsProtocolMethodCompletedHandler, CapturePreviewCompletedHandler, CoTaskMemPWSTR,
        Microsoft::Web::WebView2::Win32::{
            ICoreWebView2, COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
        },
    };
    use windows::{
        core::{Result, BOOL},
        Win32::{
            System::Com::{IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET},
            UI::Shell::SHCreateMemStream,
        },
    };

    fn core(view: &PlatformWebview) -> Result<ICoreWebView2> {
        // SAFETY: called on the thread that owns the controller, by `with_webview`.
        unsafe { view.controller().CoreWebView2() }
    }
    pub fn history(view: &PlatformWebview) -> History {
        let read = || -> Result<History> {
            let core = core(view)?;
            let (mut back, mut forward) = (BOOL::default(), BOOL::default());
            // SAFETY: both out pointers are live for the calls.
            unsafe {
                core.CanGoBack(&mut back)?;
                core.CanGoForward(&mut forward)?;
            }
            Ok((back.as_bool(), forward.as_bool()))
        };
        read().unwrap_or_default()
    }
    pub fn go(view: &PlatformWebview, back: bool) {
        let _ = core(view).and_then(|core| {
            // SAFETY: on the owning thread, as above.
            unsafe {
                if back {
                    core.GoBack()
                } else {
                    core.GoForward()
                }
            }
        });
    }
    pub fn hold(_: &PlatformWebview) {}

    /// One DevTools call; `then` gets its answer, or `None` when it was refused.
    fn call(
        core: &ICoreWebView2,
        method: &str,
        parameters: serde_json::Value,
        then: impl FnOnce(Option<serde_json::Value>) + 'static,
    ) {
        let method = CoTaskMemPWSTR::from(method);
        let parameters = CoTaskMemPWSTR::from(parameters.to_string().as_str());
        let done =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, json| {
                then(result.ok().and_then(|()| serde_json::from_str(&json).ok()));
                Ok(())
            }));
        // SAFETY: on the owning thread; both strings outlive the call, which copies them.
        let _ = unsafe {
            core.CallDevToolsProtocolMethod(
                *method.as_ref().as_pcwstr(),
                *parameters.as_ref().as_pcwstr(),
                &done,
            )
        };
    }
    /// WebView2 has worlds only through DevTools. Asking for one by the name it has already
    /// answers the same world, so nothing is kept between calls.
    pub fn beside(view: PlatformWebview, script: &str, answer: Words) {
        let Ok(core) = core(&view) else { return };
        let script = script.to_owned();
        let (making, running) = (core.clone(), core.clone());
        call(
            &core,
            "Page.getFrameTree",
            serde_json::json!({}),
            move |tree| {
                let frame = tree.map(|tree| tree["frameTree"]["frame"]["id"].clone());
                let world = serde_json::json!({ "frameId": frame, "worldName": WORLD });
                call(&making, "Page.createIsolatedWorld", world, move |made| {
                    let Some(context) = made.map(|made| made["executionContextId"].clone()) else {
                        let _ = answer.send(None);
                        return;
                    };
                    let run = serde_json::json!({
                        "expression": script, "contextId": context, "returnByValue": true,
                    });
                    call(&running, "Runtime.evaluate", run, move |said| {
                        let said = said
                            .and_then(|said| said["result"]["value"].as_str().map(str::to_owned));
                        let _ = answer.send(said);
                    });
                });
            },
        );
    }
    pub fn picture(view: PlatformWebview, answer: Picture) {
        // SAFETY: the stream is owned here and by the completion handler, which runs once on
        // this thread after the picture is written.
        let started = unsafe {
            SHCreateMemStream(None).map(|stream| {
                let written = stream.clone();
                let done = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                    let png = result.and_then(|()| read(&written)).ok();
                    let _ = answer.send(png);
                    Ok(())
                }));
                core(&view).and_then(|core| {
                    core.CapturePreview(
                        COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                        &stream,
                        &done,
                    )
                })
            })
        };
        let _ = started;
    }
    fn read(stream: &IStream) -> Result<Vec<u8>> {
        let mut about = STATSTG::default();
        // SAFETY: the buffer is as long as the count passed with it.
        unsafe {
            stream.Stat(&mut about, STATFLAG_NONAME)?;
            stream.Seek(0, STREAM_SEEK_SET, None)?;
            let mut bytes = vec![0u8; about.cbSize as usize];
            let mut held = 0u32;
            stream
                .Read(
                    bytes.as_mut_ptr().cast(),
                    bytes.len() as u32,
                    Some(&mut held),
                )
                .ok()?;
            bytes.truncate(held as usize);
            Ok(bytes)
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{History, Picture, Words, WORLD};
    use block2::RcBlock;
    use objc2::{rc::Retained, runtime::AnyObject, MainThreadMarker};
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
    use objc2_foundation::{NSDictionary, NSError, NSString};
    use objc2_web_kit::{WKContentWorld, WKWebView};
    use std::cell::{Cell, OnceCell};
    use tauri::webview::PlatformWebview;

    fn view(view: &PlatformWebview) -> &WKWebView {
        // SAFETY: Tauri hands out its live WKWebView, on the main thread.
        unsafe { &*view.inner().cast::<WKWebView>() }
    }
    pub fn history(platform: &PlatformWebview) -> History {
        // SAFETY: on the main thread, as `with_webview` promises.
        unsafe { (view(platform).canGoBack(), view(platform).canGoForward()) }
    }
    pub fn go(platform: &PlatformWebview, back: bool) {
        // SAFETY: as above.
        unsafe {
            if back {
                view(platform).goBack();
            } else {
                view(platform).goForward();
            }
        }
    }
    thread_local! {
        static HELD: OnceCell<Retained<WKContentWorld>> = const { OnceCell::new() };
    }
    /// The one world of this name, held for the program's life.
    fn world(main: MainThreadMarker) -> Retained<WKContentWorld> {
        HELD.with(|held| {
            held.get_or_init(|| {
                // SAFETY: on the main thread, as the marker says.
                unsafe { WKContentWorld::worldWithName(&NSString::from_str(WORLD), main) }
            })
            .clone()
        })
    }
    pub fn hold(_: &PlatformWebview) {}
    pub fn beside(platform: PlatformWebview, script: &str, answer: Words) {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let answer = Cell::new(Some(answer));
        let done = RcBlock::new(move |said: *mut AnyObject, _: *mut NSError| {
            // SAFETY: WebKit passes the script's value or null, alive for this call.
            let said = unsafe { said.as_ref() }.and_then(|said| said.downcast_ref::<NSString>());
            if let Some(answer) = answer.take() {
                let _ = answer.send(said.map(ToString::to_string));
            }
        });
        // SAFETY: on the main thread; the block is retained by WebKit until it runs.
        unsafe {
            let world = world(main);
            view(&platform).evaluateJavaScript_inFrame_inContentWorld_completionHandler(
                &NSString::from_str(script),
                None,
                &world,
                Some(&done),
            );
        }
    }
    pub fn picture(platform: PlatformWebview, answer: Picture) {
        let answer = Cell::new(Some(answer));
        let done = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
            // SAFETY: WebKit passes the image or null, alive for this call.
            let png = unsafe { image.as_ref() }.and_then(|image| {
                let bitmap = NSBitmapImageRep::imageRepWithData(&*image.TIFFRepresentation()?)?;
                // SAFETY: no properties are passed, so none has a wrong type.
                let data = unsafe {
                    bitmap.representationUsingType_properties(
                        NSBitmapImageFileType::PNG,
                        &NSDictionary::new(),
                    )
                }?;
                Some(data.to_vec())
            });
            if let Some(answer) = answer.take() {
                let _ = answer.send(png);
            }
        });
        // SAFETY: on the main thread; the block is retained by WebKit until it runs.
        unsafe {
            view(&platform).takeSnapshotWithConfiguration_completionHandler(None, &done);
        }
    }
}
