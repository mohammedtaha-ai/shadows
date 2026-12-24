//! One job: letting the agent use the browser the person sees.
//!
//! WebView2 can be driven over the Chrome DevTools Protocol. The pane's web views run in a
//! browser process of their own, so the port reaches these pages and never the main window's.
//! Core is told the address only while a page is open and the port answers. WebKit, on macOS
//! and Linux, has no such port: there the agent keeps the browser it starts itself.
use crate::core_connection::Connection;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

pub struct Agent {
    connection: Arc<Connection>,
    /// Chosen once: the web views of one profile must all start with the same arguments.
    port: Option<u16>,
    shared: Mutex<bool>,
}

impl Agent {
    pub fn new(connection: Arc<Connection>) -> Self {
        Self {
            connection,
            port: cfg!(windows).then(free_port).flatten(),
            shared: Mutex::new(false),
        }
    }

    /// What this pane can give the agent, for the person to read.
    pub fn access(&self) -> &'static str {
        match self.port {
            None => "own",
            Some(_) if *self.shared.lock().unwrap() => "shared",
            Some(_) => "off",
        }
    }

    pub fn arguments(&self) -> Option<String> {
        // Tauri's own defaults are replaced by any argument, so the first line repeats them,
        // but keeps SmartScreen: these are pages from the open web.
        self.port.map(|port| {
            format!("--disable-features=msWebOOUI,msPdfOOUI --remote-debugging-port={port}")
        })
    }

    /// Tells Core whether a page is open. Blocking; answers whether anything changed.
    pub fn share(&self, open: bool) -> bool {
        let Some(port) = self.port else { return false };
        let Some(ready) = self.connection.ready() else {
            return false;
        };
        let Some(token) = ready.desktop_token else {
            return false;
        };
        let endpoint = format!("http://127.0.0.1:{port}");
        let client = match reqwest::blocking::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(1))
            .build()
        {
            Ok(client) => client,
            Err(_) => return false,
        };
        let open = open && answers(&client, &endpoint);
        let told = client
            .put(format!("{}/api/desktop/browser", ready.origin))
            .bearer_auth(token)
            .json(&serde_json::json!({ "endpoint": open.then_some(endpoint) }))
            .send()
            .is_ok_and(|answer| answer.status().is_success());
        let mut shared = self.shared.lock().unwrap();
        let before = *shared;
        *shared = open && told;
        before != *shared
    }
}

fn free_port() -> Option<u16> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).ok()?;
    Some(listener.local_addr().ok()?.port())
}

/// The first page starts the browser process, which opens its port a moment later.
fn answers(client: &reqwest::blocking::Client, endpoint: &str) -> bool {
    for _ in 0..40 {
        let answered = client
            .get(format!("{endpoint}/json/version"))
            .send()
            .and_then(|answer| answer.json::<serde_json::Value>())
            .is_ok_and(|about| about["webSocketDebuggerUrl"].is_string());
        if answered {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}
