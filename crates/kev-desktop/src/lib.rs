//! The browser window for Windows and macOS.
//!
//! These engines have no native toolbar widgets we can use, so the toolbar is a small
//! webview of its own, and every tab is another webview below it.

use kev_core::{
    HOME_PAGE, pages,
    safety::{Guard, Verdict, decode},
    store::{Store, host_of},
};
use serde_json::{Value, json};
use std::{borrow::Cow, path::PathBuf};
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Window, WindowBuilder},
};
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, http};

const TOOLBAR_HTML: &str = include_str!("toolbar.html");
const YOUTUBE_SCRIPT: &str = include_str!("../../kev-linux/src/youtube.js");
const BLOCKER_NOTE: &str =
    "On this system it covers YouTube ads only. Full filter lists work on Linux.";

/// Keyboard shortcuts typed inside a page. `TOKEN` stops pages from faking them.
const SHORTCUTS: &str = "(() => {
  const send = window.ipc && window.ipc.postMessage.bind(window.ipc);
  addEventListener('keydown', e => {
    if (!send || !e.isTrusted || !(e.ctrlKey || e.metaKey)) return;
    const name = { t: 'new', w: 'close-current', l: 'focus', d: 'bookmark', r: 'reload',
      h: 'history', j: 'downloads', ',': 'settings', '=': 'zoom-in', '+': 'zoom-in', '-': 'zoom-out',
      '0': 'zoom-reset' }[e.key.toLowerCase()];
    if (name) { e.preventDefault(); send('TOKEN ' + name); }
  }, true);
})();";

enum Message {
    /// A command from the toolbar, or a shortcut from a page.
    Command(String, String),
    Title(u32, String),
    Loaded(u32, String),
    /// A kev://set link was clicked on the settings page.
    Setting(u32, String),
    Open(String),
    /// Load another address instead, in the given tab.
    Replace(u32, String),
    /// A new wallpaper from the settings page, as base64.
    Wallpaper(String),
    /// A download started or ended.
    Downloads,
}

struct Tab {
    id: u32,
    view: WebView,
    title: String,
    url: String,
    zoom: f64,
}

struct Browser {
    store: Store,
    guard: Guard,
    token: String,
    proxy: EventLoopProxy<Message>,
    context: WebContext,
    toolbar: WebView,
    tabs: Vec<Tab>,
    active: usize,
    next_id: u32,
}

/// Windows serves our kev:// pages as http://kev.<page>.
fn to_engine(url: &str) -> String {
    match url.strip_prefix("kev://") {
        Some(rest) if cfg!(windows) => format!("http://kev.{rest}"),
        _ => url.to_string(),
    }
}

fn from_engine(url: &str) -> String {
    let url = match url.strip_prefix("http://kev.") {
        Some(rest) => format!("kev://{rest}"),
        None => url.to_string(),
    };
    if url.starts_with("kev://") {
        url.trim_end_matches('/').to_string()
    } else {
        url
    }
}

fn toolbar_html() -> String {
    let names = [
        "back",
        "forward",
        "reload",
        "home",
        "add",
        "close",
        "star",
        "star-filled",
        "shield",
        "shield-off",
        "history",
        "settings",
        "download",
    ];
    let icons: serde_json::Map<String, Value> = names
        .iter()
        .map(|name| (name.to_string(), pages::icon(name, "currentColor").into()))
        .collect();
    TOOLBAR_HTML.replace("__ICONS__", &Value::Object(icons).to_string())
}

/// The toolbar's area and the page area below it.
fn areas(window: &Window, toolbar_height: f64) -> (Rect, Rect) {
    let size: LogicalSize<f64> = window.inner_size().to_logical(window.scale_factor());
    let top = Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: LogicalSize::new(size.width, toolbar_height).into(),
    };
    let page = Rect {
        position: LogicalPosition::new(0.0, toolbar_height).into(),
        size: LogicalSize::new(size.width, (size.height - toolbar_height).max(0.0)).into(),
    };
    (top, page)
}

impl Browser {
    fn toolbar_height(&self) -> f64 {
        let bar = self.store.settings().bookmarks_bar && !self.store.bookmarks().is_empty();
        if bar { 120.0 } else { 88.0 }
    }

    fn layout(&self, window: &Window) {
        let (top, page) = areas(window, self.toolbar_height());
        let _ = self.toolbar.set_bounds(top);
        for (index, tab) in self.tabs.iter().enumerate() {
            let _ = tab.view.set_bounds(page);
            let _ = tab.view.set_visible(index == self.active);
        }
    }

    /// Sends the current state to the toolbar.
    fn refresh(&self, window: &Window) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let tabs: Vec<Value> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| json!({ "id": t.id, "title": t.title, "url": t.url, "active": i == self.active }))
            .collect();
        let bookmarks: Vec<Value> = if self.store.settings().bookmarks_bar {
            let saved = self.store.bookmarks();
            saved
                .iter()
                .take(10)
                .map(|p| json!({ "url": p.url, "title": p.title }))
                .collect()
        } else {
            Vec::new()
        };
        let url = if tab.url == HOME_PAGE { "" } else { &tab.url };
        let state = json!({
            "tabs": tabs,
            "url": url,
            "bookmarks": bookmarks,
            "bookmarked": self.store.is_bookmarked(&tab.url),
            "blocking": self.store.blocking(&tab.url),
            "accent": self.store.settings().colors().primary,
            "downloading": self.store.downloading(),
        });
        let _ = self.toolbar.evaluate_script(&format!("render({state})"));
        window.set_title(if tab.title.is_empty() {
            "kev"
        } else {
            &tab.title
        });
        self.layout(window);
    }

    fn save_session(&self) {
        let urls: Vec<String> = self.tabs.iter().map(|t| t.url.clone()).collect();
        self.store.save_session(&urls);
    }

    fn open(&mut self, window: &Window, url: &str) -> wry::Result<()> {
        self.next_id += 1;
        let id = self.next_id;
        let (_, bounds) = areas(window, self.toolbar_height());

        let (store, token) = (self.store.clone(), self.token.clone());
        let shortcuts = SHORTCUTS.replace("TOKEN", &self.token);
        let (p1, p2, p3, p4, p5) = (
            self.proxy.clone(),
            self.proxy.clone(),
            self.proxy.clone(),
            self.proxy.clone(),
            self.proxy.clone(),
        );
        let secret = self.token.clone();
        let (started, completed) = (self.store.clone(), self.store.clone());
        let (p6, p7) = (self.proxy.clone(), self.proxy.clone());
        let danger = self.guard.clone();
        let (guard, settings) = (self.guard.clone(), self.store.clone());
        let url = &match self.guard.check(url, &self.store.settings()) {
            Verdict::Allow => url.to_string(),
            Verdict::Redirect(other) | Verdict::Block(other) => other,
        };
        let mut builder = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_bounds(bounds)
            .with_custom_protocol("kev".into(), move |_, request| {
                let address = from_engine(&request.uri().to_string());
                if address.starts_with("kev://wallpaper") {
                    let picture = std::fs::read(store.wallpaper()).unwrap_or_default();
                    return http::Response::builder()
                        .header("Content-Type", "image/jpeg")
                        .body(Cow::Owned(picture))
                        .unwrap_or_default();
                }
                let html = pages::render(&address, &store, &token, BLOCKER_NOTE);
                http::Response::builder()
                    .header("Content-Type", "text/html; charset=utf-8")
                    .body(Cow::Owned(html.into_bytes()))
                    .unwrap_or_default()
            })
            .with_initialization_script(shortcuts)
            .with_ipc_handler(move |request| {
                if let Some((token, name)) = request.body().split_once(' ')
                    && token == secret
                {
                    let _ = p1.send_event(match name.strip_prefix("wallpaper:") {
                        Some(picture) => Message::Wallpaper(picture.into()),
                        None => Message::Command(name.into(), String::new()),
                    });
                }
            })
            .with_navigation_handler(move |url| {
                let url = from_engine(&url);
                if url.starts_with("kev://set?") || url.starts_with("kev://set/?") {
                    let _ = p2.send_event(Message::Setting(id, url));
                    return false;
                }
                match guard.check(&url, &settings.settings()) {
                    Verdict::Allow => true,
                    Verdict::Redirect(other) | Verdict::Block(other) => {
                        let _ = p2.send_event(Message::Replace(id, other));
                        false
                    }
                }
            })
            .with_document_title_changed_handler(move |title| {
                let _ = p3.send_event(Message::Title(id, title));
            })
            .with_on_page_load_handler(move |event, url| {
                if matches!(event, PageLoadEvent::Finished | PageLoadEvent::Started) {
                    let _ = p4.send_event(Message::Loaded(id, from_engine(&url)));
                }
            })
            .with_download_started_handler(move |url, path| {
                // Nothing is saved from a site on the danger lists
                if let Verdict::Block(page) = danger.check(&url, &started.settings())
                    && (page.contains("why=phishing") || page.contains("why=malware"))
                {
                    eprintln!("kev: blocked a download from {url}");
                    return false;
                }
                started.add_download(&url, path);
                let _ = p6.send_event(Message::Downloads);
                true
            })
            .with_download_completed_handler(move |url, _, ok| {
                completed.finish_download_url(&url, ok);
                let _ = p7.send_event(Message::Downloads);
            })
            .with_new_window_req_handler(move |url, _| {
                let _ = p5.send_event(Message::Open(url));
                NewWindowResponse::Deny
            });
        if self.store.blocking(url) {
            // Runs on YouTube only
            let script =
                format!("if (location.hostname.endsWith('youtube.com')) {{ {YOUTUBE_SCRIPT} }}");
            builder = builder.with_initialization_script(script);
        }
        let view = builder.with_url(to_engine(url)).build_as_child(window)?;
        self.tabs.push(Tab {
            id,
            view,
            title: String::new(),
            url: url.to_string(),
            zoom: 1.0,
        });
        self.active = self.tabs.len() - 1;
        Ok(())
    }

    /// Returns false when the last tab was closed.
    fn close(&mut self, index: usize) -> bool {
        if self.tabs.len() == 1 {
            return false;
        }
        self.tabs.remove(index);
        if index < self.active || self.active == self.tabs.len() {
            self.active -= 1;
        }
        self.save_session();
        true
    }

    fn load(&mut self, url: &str) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            let url = match self.guard.check(url, &self.store.settings()) {
                Verdict::Allow => url.to_string(),
                Verdict::Redirect(other) | Verdict::Block(other) => other,
            };
            let _ = tab.view.load_url(&to_engine(&url));
            tab.url = url;
            let _ = tab.view.focus();
        }
    }

    fn set_wallpaper(&mut self, picture: &str) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if tab.url != "kev://settings" {
            return;
        }
        let Some(bytes) = pages::from_base64(picture) else {
            return;
        };
        let _ = std::fs::create_dir_all(self.store.data_dir());
        if std::fs::write(self.store.wallpaper(), bytes).is_ok() {
            self.store.set("background", "picture");
            let _ = tab.view.evaluate_script("location.reload()");
        }
    }

    /// Returns false when the window should close.
    fn command(&mut self, window: &Window, name: &str, arg: &str) -> bool {
        let id: Option<u32> = arg.parse().ok();
        let index = id.and_then(|id| self.tabs.iter().position(|t| t.id == id));
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return true;
        };
        match name {
            "back" => drop(tab.view.evaluate_script("history.back()")),
            "forward" => drop(tab.view.evaluate_script("history.forward()")),
            "reload" => drop(tab.view.evaluate_script("location.reload()")),
            "zoom-in" | "zoom-out" | "zoom-reset" => {
                tab.zoom = match name {
                    "zoom-in" => (tab.zoom + 0.1).min(3.0),
                    "zoom-out" => (tab.zoom - 0.1).max(0.3),
                    _ => 1.0,
                };
                let _ = tab.view.zoom(tab.zoom);
            }
            "bookmark" => {
                let (url, title) = (tab.url.clone(), tab.title.clone());
                self.store.toggle_bookmark(&url, &title);
            }
            "shield" => {
                let host = host_of(&tab.url).to_string();
                if !host.is_empty() {
                    let allowed = self.store.site_allowed(&host);
                    self.store.set_site_allowed(&host, !allowed);
                    // The script is added when a tab is made, so reopen the page
                    let url = tab.url.clone();
                    let old = self.active;
                    if self.open(window, &url).is_ok() {
                        self.tabs.swap_remove(old);
                        self.active = old;
                    }
                }
            }
            "home" => self.load(HOME_PAGE),
            "history" => self.load("kev://history"),
            "downloads" => self.load("kev://downloads"),
            "settings" => self.load("kev://settings"),
            "go" => {
                let search = self.store.settings().search_url();
                self.load(&kev_core::normalize_url(Some(arg), search));
            }
            "new" => match self.open(window, HOME_PAGE) {
                Ok(()) => {
                    let _ = self.toolbar.focus();
                    let _ = self.toolbar.evaluate_script("focusAddress()");
                }
                Err(error) => eprintln!("kev: cannot open a tab: {error}"),
            },
            "focus" => {
                let _ = self.toolbar.focus();
                let _ = self.toolbar.evaluate_script("focusAddress()");
            }
            "select" => {
                if let Some(index) = index {
                    self.active = index;
                }
            }
            "close" => {
                if let Some(index) = index {
                    return self.close(index);
                }
            }
            "close-current" => return self.close(self.active),
            _ => {}
        }
        true
    }

    fn setting(&mut self, id: u32, url: &str) {
        let Some(tab) = self.tabs.iter().find(|t| t.id == id) else {
            return;
        };
        // Only our own settings page may change settings
        let Some((key, value)) = pages::parse_action(url, &self.token) else {
            return;
        };
        let warning = tab.url.starts_with("kev://blocked") && key == "allow";
        let list = tab.url == "kev://downloads"
            && (key == "folder" || (key == "clear" && value == "downloads"));
        let settings = tab.url == "kev://settings" && key != "folder" && key != "allow";
        if !settings && !list && !warning {
            return;
        }
        if warning {
            let target = decode(&value);
            self.guard.allow(host_of(&target));
            let _ = tab.view.load_url(&target);
            return;
        }
        match (key.as_str(), value.as_str()) {
            ("clear", "history") => self.store.clear_history(),
            ("clear", "data") => drop(tab.view.clear_all_browsing_data()),
            ("clear", "downloads") => self.store.clear_downloads(),
            ("folder", id) => {
                let list = self.store.downloads();
                if let Some(download) = list.iter().find(|d| d.id.to_string() == id) {
                    reveal(&download.path);
                }
            }
            _ => self.store.set(&key, &value),
        }
        let _ = tab.view.evaluate_script("location.reload()");
    }
}

/// Shows a downloaded file in the system's file manager.
fn reveal(path: &std::path::Path) {
    let mut command;
    if cfg!(windows) {
        command = std::process::Command::new("explorer");
        command.arg("/select,").arg(path);
    } else if cfg!(target_os = "macos") {
        command = std::process::Command::new("open");
        command.arg("-R").arg(path);
    } else {
        command = std::process::Command::new("xdg-open");
        command.arg(path.parent().unwrap_or(path));
    }
    if let Err(error) = command.spawn() {
        eprintln!("kev: cannot open the folder: {error}");
    }
}

/// Opens the browser window. All data is kept inside `folder`.
pub fn run(input: Option<String>, folder: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("kev")
        .with_inner_size(LogicalSize::new(1200.0, 800.0))
        .build(&event_loop)?;

    let store = Store::new(folder.clone(), folder.join("data"));
    store.stop_downloads();
    let proxy = event_loop.create_proxy();
    let toolbar_proxy = proxy.clone();
    let toolbar = WebViewBuilder::new()
        .with_bounds(areas(&window, 88.0).0)
        .with_html(toolbar_html())
        .with_ipc_handler(move |request| {
            let message: Value = serde_json::from_str(request.body()).unwrap_or_default();
            let text = |key: &str| message[key].as_str().unwrap_or_default().to_string();
            let _ = toolbar_proxy.send_event(Message::Command(text("cmd"), text("arg")));
        })
        .build_as_child(&window)?;

    let mut browser = Browser {
        context: WebContext::new(Some(folder.join("webview"))),
        token: pages::token(),
        guard: Guard::start(&store),
        store,
        proxy,
        toolbar,
        tabs: Vec::new(),
        active: 0,
        next_id: 0,
    };

    let settings = browser.store.settings();
    let mut start = match input {
        Some(input) => vec![kev_core::normalize_url(Some(&input), settings.search_url())],
        None if settings.restore_tabs => browser.store.session(),
        None => Vec::new(),
    };
    if start.is_empty() {
        start.push(HOME_PAGE.to_string());
    }
    for url in &start {
        browser.open(&window, url)?;
    }
    browser.active = 0;
    browser.layout(&window);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let mut open = true;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => open = false,
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => browser.layout(&window),
            Event::UserEvent(message) => {
                match message {
                    Message::Command(name, arg) => open = browser.command(&window, &name, &arg),
                    Message::Setting(id, url) => browser.setting(id, &url),
                    Message::Replace(id, url) => {
                        if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) {
                            let _ = tab.view.load_url(&to_engine(&url));
                            tab.url = url;
                        }
                    }
                    Message::Wallpaper(picture) => browser.set_wallpaper(&picture),
                    // The refresh below updates the toolbar
                    Message::Downloads => {}
                    Message::Open(url) => {
                        if let Err(error) = browser.open(&window, &url) {
                            eprintln!("kev: cannot open a tab: {error}");
                        }
                    }
                    Message::Title(id, title) => {
                        if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) {
                            tab.title = title;
                        }
                    }
                    Message::Loaded(id, url) => {
                        if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) {
                            tab.url = url.clone();
                            browser.store.add_history(&url, &tab.title);
                        }
                        browser.save_session();
                    }
                }
                browser.refresh(&window);
            }
            _ => {}
        }
        if !open {
            browser.save_session();
            *control_flow = ControlFlow::Exit;
        }
    });
}
