//! The browser window for Windows and macOS.
//!
//! These engines have no native toolbar widgets we can use, so the toolbar is a small
//! webview of its own, and every tab is another webview below it. What each engine
//! needs on top of that is in windows.rs and mac.rs.

#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod engine;

#[cfg(target_vendor = "apple")]
#[path = "mac.rs"]
mod engine;

#[cfg(not(any(target_os = "windows", target_vendor = "apple")))]
#[path = "other.rs"]
mod engine;

use kev_core::{
    HOME_PAGE, lists, pages,
    safety::{Guard, Verdict, decode},
    store::{Settings, Store, TOR_PROXY, host_of},
};
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
    time::Duration,
};
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Fullscreen, Window, WindowBuilder},
};
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, http};

const TOOLBAR_HTML: &str = include_str!("toolbar.html");
const SHIELDS_SCRIPT: &str = include_str!("shields.js");
const YOUTUBE_SCRIPT: &str = include_str!("../../kev-linux/src/youtube.js");
const FINGERPRINT_SCRIPT: &str = include_str!("../../kev-linux/src/fingerprint.js");
const ICON_SCRIPT: &str = include_str!("icon.js");
const PINGS_SCRIPT: &str = include_str!("../../kev-linux/src/pings.js");
const BLOCKER_NOTE: &str = "Blocks ads and trackers with EasyList and EasyPrivacy";
/// Set by the "Restart" button, to bring the open tabs back.
const RESUME: &str = "KEV_RESUME";

/// Keyboard shortcuts typed inside a page. `TOKEN` stops pages from faking them.
const SHORTCUTS: &str = "(() => {
  const send = window.ipc && window.ipc.postMessage.bind(window.ipc);
  addEventListener('keydown', e => {
    if (!send || !e.isTrusted) return;
    const command = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();
    let name = { f11: 'fullscreen', f12: 'devtools' }[key];
    if (command && e.shiftKey) name = { n: 'private', t: 'reopen' }[key];
    else if (command) name = { t: 'new', w: 'close-current', l: 'focus', d: 'bookmark',
      r: 'reload', h: 'history', j: 'downloads', s: 'save', o: 'offline', k: 'search',
      f: 'find', p: 'print', tab: 'next-tab', ',': 'settings', '=': 'zoom-in', '+': 'zoom-in',
      '-': 'zoom-out', '0': 'zoom-reset' }[key];
    if (name) { e.preventDefault(); send('TOKEN ' + name); }
  }, true);
})();";

/// Copies the page on screen, without its scripts, for offline reading.
const SAVE_SCRIPT: &str = "(() => {
  const copy = document.documentElement.cloneNode(true);
  copy.querySelectorAll('script, noscript, iframe, base').forEach(e => e.remove());
  const base = document.createElement('base');
  base.href = location.href;
  copy.querySelector('head')?.prepend(base);
  return { title: document.title, text: document.body ? document.body.innerText : '',
    html: '<!doctype html><meta charset=utf-8>' + copy.outerHTML };
})()";

pub(crate) enum Message {
    /// A command from the toolbar, or a shortcut from a page.
    Command(String, String),
    Title(u32, String),
    /// The icon of the site in a tab.
    Icon(u32, String),
    /// A page started or finished loading in a tab.
    Loaded(u32, String, bool),
    /// A kev://set link was clicked on one of our pages.
    Setting(u32, String),
    Open(String),
    /// Load another address instead, in the given tab.
    Replace(u32, String),
    /// A new wallpaper from the settings page, as base64.
    Wallpaper(String),
    /// A download started or ended.
    Downloads,
    /// The text of a page that is being saved.
    Saved(String, String),
    /// The block lists are ready to be put to work.
    Rules(Box<Option<engine::Rules>>),
    /// What the ad blocker has to say.
    #[cfg_attr(
        not(any(target_os = "windows", target_vendor = "apple")),
        allow(dead_code)
    )]
    Status(String),
}

/// What the engine code needs to know about a tab.
pub(crate) struct Page {
    url: RefCell<String>,
    blocking: Cell<bool>,
    block_javascript: Cell<bool>,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    deny_location: bool,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    deny_camera: bool,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    deny_notifications: bool,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    remember_logins: bool,
}

struct Tab {
    id: u32,
    view: WebView,
    page: Rc<Page>,
    title: String,
    url: String,
    icon: String,
    zoom: f64,
    private: bool,
}

struct Browser {
    /// Icons of bookmarked sites, by host.
    icons: std::collections::HashMap<String, String>,
    store: Store,
    /// The settings as this run started: some only take effect at a restart.
    started: Settings,
    guard: Guard,
    token: String,
    proxy: EventLoopProxy<Message>,
    context: WebContext,
    toolbar: WebView,
    shield: engine::Shield,
    tabs: Vec<Tab>,
    active: usize,
    next_id: u32,
    closed: Vec<String>,
    /// The optional rules the block lists were last built with.
    rules: u8,
    status: String,
    /// Extra height of the toolbar, while one of its menus is open.
    sheet: f64,
    restart: bool,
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
        // Engines add a slash after the page's name
        url.replacen("/?", "?", 1)
            .replacen("/#", "#", 1)
            .trim_end_matches('/')
            .to_string()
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
        "download",
        "menu",
        "lock",
        "up",
        "down",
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

/// A number that differs on every run, made from the secret without revealing it.
fn derived(secret: &str, what: &str) -> u32 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    (what, secret).hash(&mut hasher);
    hasher.finish() as u32
}

fn is_proxy(address: &str) -> bool {
    ["http://", "socks5://"]
        .iter()
        .any(|start| address.len() > start.len() && address.starts_with(start))
        && !address.contains([' ', '"', '\t', '\n'])
}

/// The scripts a web page gets, from the switches that are on.
fn page_scripts(settings: &Settings, token: &str, blocking: bool) -> Vec<String> {
    let off = json!({
        "webgl": settings.block_webgl,
        "webaudio": settings.block_webaudio,
        "webrtc": !settings.webrtc,
        "storage": settings.block_storage,
        "location": settings.block_location,
        "camera": settings.block_camera,
        "notifications": settings.block_notifications,
        "popups": settings.block_popups,
    });
    let mut scripts = vec![SHIELDS_SCRIPT.replace("__OFF__", &off.to_string())];
    if settings.fingerprint_protection {
        let seed = derived(token, "fingerprint").to_string();
        scripts.push(FINGERPRINT_SCRIPT.replace("__SEED__", &seed));
    }
    if settings.block_pings {
        scripts.push(PINGS_SCRIPT.into());
    }
    if blocking {
        scripts.push(format!(
            "if (location.hostname.endsWith('youtube.com')) {{ {YOUTUBE_SCRIPT} }}"
        ));
    }
    // Our own pages must keep storage and the rest
    scripts
        .into_iter()
        .map(|script| {
            format!("if (!/^kev[.:]/.test(location.host + location.protocol)) {{ {script} }}")
        })
        .collect()
}

impl Browser {
    fn toolbar_height(&self) -> f64 {
        let bar = self.store.settings().bookmarks_bar && !self.store.bookmarks().is_empty();
        self.sheet + if bar { 120.0 } else { 88.0 }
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
        let settings = self.store.settings();
        let tabs: Vec<Value> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| {
                json!({ "id": t.id, "title": t.title, "url": t.url, "private": t.private, "icon": t.icon,
                        "active": i == self.active })
            })
            .collect();
        let bookmarks: Vec<Value> = if settings.bookmarks_bar {
            let saved = self.store.bookmarks();
            saved
                .iter()
                .take(10)
                .map(|p| {
                    json!({ "url": p.url, "title": p.title,
                                "icon": self.icons.get(host_of(&p.url)) })
                })
                .collect()
        } else {
            Vec::new()
        };
        let url = if tab.url == HOME_PAGE { "" } else { &tab.url };
        let badge = if pages::needs_restart(&settings) {
            "Restart"
        } else if self.started.tor {
            "Tor"
        } else {
            ""
        };
        let state = json!({
            "tabs": tabs,
            "url": url,
            "host": host_of(&tab.url),
            "bookmarks": bookmarks,
            "bookmarked": self.store.is_bookmarked(&tab.url),
            "blocking": self.store.blocking(&tab.url),
            "accent": settings.colors().primary,
            // Whether the toolbar may load an icon by itself, which would skip a proxy
            "icons": self.started.network_proxy().is_empty(),
            "downloading": self.store.downloading(),
            "badge": badge,
            "status": self.status,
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
        // Tor mode keeps nothing, and must not wipe the normal session either
        if self.started.tor {
            return;
        }
        let urls: Vec<String> = self
            .tabs
            .iter()
            .filter(|t| !t.private)
            .map(|t| t.url.clone())
            .collect();
        self.store.save_session(&urls);
    }

    /// The address to really load: checked, cleaned, or a warning page.
    fn checked(&self, url: &str) -> String {
        // Never go online directly when a proxy was asked for but cannot be used
        if url.starts_with("http")
            && !self.started.network_proxy().is_empty()
            && !engine::proxy_supported()
        {
            return "kev://privacy?no-proxy".into();
        }
        match self.guard.check(url, &self.store.settings()) {
            Verdict::Allow => url.to_string(),
            Verdict::Redirect(other) | Verdict::Block(other) => other,
        }
    }

    fn make_tab(&mut self, window: &Window, url: &str, private: bool) -> wry::Result<Tab> {
        self.next_id += 1;
        let id = self.next_id;
        let (_, bounds) = areas(window, self.toolbar_height());
        let url = self.checked(url);
        let settings = self.store.settings();
        let page = Rc::new(Page {
            url: RefCell::new(url.clone()),
            blocking: Cell::new(self.store.blocking(&url)),
            block_javascript: Cell::new(settings.block_javascript),
            deny_location: settings.block_location,
            deny_camera: settings.block_camera,
            deny_notifications: settings.block_notifications,
            remember_logins: settings.remember_logins && !private,
        });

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
        let (guard, current, state) = (self.guard.clone(), self.store.clone(), page.clone());
        // Filled in once the view exists
        let javascript: Rc<RefCell<Option<engine::Script>>> = Rc::default();
        let switch = javascript.clone();
        let forget = self.started.forget_on_close || self.started.tor;

        let mut builder = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_bounds(bounds)
            .with_incognito(private || forget)
            .with_custom_protocol("kev".into(), move |_, request| {
                serve(&store, &token, &from_engine(&request.uri().to_string()))
            })
            .with_initialization_script(shortcuts)
            .with_initialization_script_for_main_only(
                ICON_SCRIPT.replace("TOKEN", &self.token),
                true,
            )
            .with_ipc_handler(move |request| {
                if let Some((token, name)) = request.body().split_once(' ')
                    && token == secret
                {
                    let message = match name.split_once(':') {
                        Some(("wallpaper", picture)) => Message::Wallpaper(picture.into()),
                        Some(("icon", picture)) => Message::Icon(id, picture.into()),
                        _ => Message::Command(name.into(), String::new()),
                    };
                    let _ = p1.send_event(message);
                }
            })
            .with_navigation_handler(move |raw| {
                let url = from_engine(&raw);
                if url.starts_with("kev://set?") {
                    let _ = p2.send_event(Message::Setting(id, url));
                    return false;
                }
                // Windows cannot load kev:// itself
                if cfg!(windows) && raw.starts_with("kev:") {
                    let _ = p2.send_event(Message::Replace(id, url));
                    return false;
                }
                match guard.check(&url, &current.settings()) {
                    Verdict::Allow => {
                        // On Windows only the page itself comes through here
                        if cfg!(windows) {
                            state.blocking.set(current.blocking(&url));
                            *state.url.borrow_mut() = url.clone();
                        }
                        if let Some(switch) = switch.borrow().as_ref() {
                            let ours = url.starts_with("kev:");
                            switch(ours || !state.block_javascript.get());
                        }
                        true
                    }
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
                let finished = matches!(event, PageLoadEvent::Finished);
                let _ = p4.send_event(Message::Loaded(id, from_engine(&url), finished));
            })
            .with_download_started_handler(move |url, path| {
                // Nothing is saved from a site on the danger lists
                if let Verdict::Block(page) = danger.check(&url, &started.settings())
                    && (page.contains("why=phishing") || page.contains("why=malware"))
                {
                    eprintln!("kev: blocked a download from {url}");
                    return false;
                }
                // Downloads from private tabs are saved but never listed
                if !private {
                    started.add_download(&url, path);
                    let _ = p6.send_event(Message::Downloads);
                }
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
        for script in page_scripts(&settings, &self.token, page.blocking.get()) {
            builder = builder.with_initialization_script_for_main_only(script, false);
        }
        if settings.block_javascript && url.starts_with("http") {
            builder = builder.with_javascript_disabled();
        }
        let view = engine::configure(builder, &self.started)
            .with_url("about:blank")
            .build_as_child(window)?;
        *javascript.borrow_mut() = engine::javascript_switch(&view);
        // The checks go in before the page is asked for
        self.shield.attach(&view, &page);
        view.load_url(&to_engine(&url))?;
        Ok(Tab {
            id,
            view,
            page,
            title: String::new(),
            url,
            icon: String::new(),
            zoom: 1.0,
            private,
        })
    }

    fn open(&mut self, window: &Window, url: &str, private: bool) {
        match self.make_tab(window, url, private) {
            Ok(tab) => {
                self.tabs.push(tab);
                self.active = self.tabs.len() - 1;
            }
            Err(error) => eprintln!("kev: cannot open a tab: {error}"),
        }
    }

    /// Opens a tab and puts the cursor in the address bar.
    fn new_tab(&mut self, window: &Window, private: bool) {
        self.open(window, HOME_PAGE, private);
        self.focus_address();
    }

    fn focus_address(&self) {
        let _ = self.toolbar.focus();
        let _ = self.toolbar.evaluate_script("focusAddress()");
    }

    /// Makes the tabs again, so that changed settings apply to all of them.
    fn rebuild_tabs(&mut self, window: &Window) {
        for index in 0..self.tabs.len() {
            let (url, private, zoom) = {
                let tab = &self.tabs[index];
                (tab.url.clone(), tab.private, tab.zoom)
            };
            match self.make_tab(window, &url, private) {
                Ok(mut tab) => {
                    tab.zoom = zoom;
                    let _ = tab.view.zoom(zoom);
                    self.tabs[index] = tab;
                }
                Err(error) => eprintln!("kev: cannot reload a tab: {error}"),
            }
        }
    }

    /// Returns false when the last tab was closed.
    fn close(&mut self, index: usize) -> bool {
        if self.tabs.len() == 1 {
            return false;
        }
        let tab = self.tabs.remove(index);
        if !tab.private {
            self.closed.push(tab.url.clone());
        }
        if index < self.active || self.active == self.tabs.len() {
            self.active -= 1;
        }
        self.save_session();
        true
    }

    fn load(&mut self, url: &str) {
        let url = self.checked(url);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            let _ = tab.view.load_url(&to_engine(&url));
            tab.url = url;
            let _ = tab.view.focus();
        }
    }

    /// Downloads and builds the block lists on another thread.
    fn build_rules(&mut self, force: bool) {
        self.rules = lists::options(&self.store.settings());
        self.status = "Updating filter lists...".into();
        let (dir, wanted) = (self.store.data_dir().clone(), self.rules);
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let _ = proxy.send_event(Message::Rules(Box::new(engine::build(&dir, wanted, force))));
        });
    }

    fn set_wallpaper(&mut self, picture: &str) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if !tab.url.starts_with("kev://settings") {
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

    /// Asks the page on screen for a copy of itself.
    fn save_page(&self) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if !tab.url.starts_with("http") {
            return;
        }
        let (url, proxy) = (tab.url.clone(), self.proxy.clone());
        let _ = tab
            .view
            .evaluate_script_with_callback(SAVE_SCRIPT, move |copy| {
                let _ = proxy.send_event(Message::Saved(url.clone(), copy));
            });
    }

    fn keep_page(&mut self, url: &str, copy: &str) {
        let copy: Value = serde_json::from_str(copy).unwrap_or_default();
        let text = |key: &str| copy[key].as_str().unwrap_or_default().to_string();
        let saved = self.store.new_saved_file(url).and_then(|(id, file)| {
            std::fs::write(file, text("html"))?;
            self.store
                .add_saved(&id, url, &text("title"), &text("text"))
        });
        self.status = match saved {
            Ok(()) => "Saved for offline reading".into(),
            Err(error) => format!("Could not save: {error}"),
        };
        let _ = self.toolbar.evaluate_script("showStatus()");
    }

    /// Keeps the icons of bookmarked sites for the bookmarks bar. Nothing else is
    /// written, and private tabs add nothing.
    fn keep_icons(&mut self) {
        let bookmarks = self.store.bookmarks();
        let wanted = |host: &str| bookmarks.iter().any(|p| host_of(&p.url) == host);
        let before = self.icons.clone();
        self.icons.retain(|host, _| wanted(host));
        for tab in self.tabs.iter().filter(|t| !t.private) {
            let host = host_of(&tab.url);
            if tab.icon.starts_with("data:") && wanted(host) {
                self.icons.insert(host.into(), tab.icon.clone());
            }
        }
        if before != self.icons {
            let file = self.store.data_dir().join("icons.json");
            let _ = std::fs::write(file, Value::from_iter(self.icons.clone()).to_string());
        }
    }

    /// Removes one site's cookies, storage and history, and reloads the page.
    fn forget_site(&mut self) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let host = host_of(&tab.url).to_string();
        if host.is_empty() {
            return;
        }
        self.store.forget_history(&host);
        for cookie in tab.view.cookies_for_url(&tab.url).unwrap_or_default() {
            let _ = tab.view.delete_cookie(&cookie);
        }
        let _ = tab.view.evaluate_script(
            "(async () => { localStorage.clear(); sessionStorage.clear(); \
             for (const db of await indexedDB.databases()) indexedDB.deleteDatabase(db.name); \
             for (const key of await caches.keys()) await caches.delete(key); })() \
             .finally(() => location.reload())",
        );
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
            "print" => drop(tab.view.print()),
            "devtools" => tab.view.open_devtools(),
            "find-next" | "find-previous" => {
                let backwards = name == "find-previous";
                let text = Value::String(arg.into());
                let _ = tab
                    .view
                    .evaluate_script(&format!("window.find({text}, false, {backwards}, true)"));
            }
            "bookmark" => {
                let (url, title) = (tab.url.clone(), tab.title.clone());
                self.store.toggle_bookmark(&url, &title);
                self.keep_icons();
            }
            "site" => {
                let host = host_of(&tab.url).to_string();
                if !host.is_empty() {
                    let allowed = self.store.site_allowed(&host);
                    self.store.set_site_allowed(&host, !allowed);
                    // The scripts are added when a tab is made
                    let url = tab.url.clone();
                    if let Ok(new) = self.make_tab(window, &url, self.tabs[self.active].private) {
                        self.tabs[self.active] = new;
                    }
                }
            }
            "fullscreen" => {
                let full = window.fullscreen().is_none();
                window.set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
            }
            "save" => self.save_page(),
            "forget-site" => self.forget_site(),
            "update-lists" => self.build_rules(true),
            "home" => self.load(HOME_PAGE),
            "history" => self.load("kev://history"),
            "downloads" => self.load("kev://downloads"),
            "settings" => self.load("kev://settings"),
            "privacy" => self.load("kev://privacy"),
            "offline" => self.load("kev://offline"),
            "search" => self.load("kev://search"),
            "find" => drop(
                self.toolbar
                    .focus()
                    .and_then(|()| self.toolbar.evaluate_script("findSheet()")),
            ),
            "go" => {
                let search = self.store.settings().search_url();
                self.load(&kev_core::normalize_url(Some(arg), search));
            }
            "new" => self.new_tab(window, false),
            "private" => self.new_tab(window, true),
            "reopen" => {
                if let Some(url) = self.closed.pop() {
                    self.open(window, &url, false);
                }
            }
            "focus" => self.focus_address(),
            "suggest" => {
                let mut seen = std::collections::HashSet::new();
                let pages: Vec<Value> = self
                    .store
                    .bookmarks()
                    .into_iter()
                    .chain(self.store.history())
                    .filter(|p| seen.insert(p.url.clone()))
                    .take(200)
                    .map(|p| json!({ "url": p.url, "title": p.title }))
                    .collect();
                let list = Value::Array(pages);
                let _ = self.toolbar.evaluate_script(&format!("suggest({list})"));
            }
            "height" => self.sheet = arg.parse().unwrap_or(0.0_f64).clamp(0.0, 200.0),
            "select" => {
                if let Some(index) = index {
                    self.active = index;
                }
            }
            "next-tab" => self.active = (self.active + 1) % self.tabs.len(),
            "close" => {
                if let Some(index) = index {
                    return self.close(index);
                }
            }
            "close-current" => return self.close(self.active),
            "bm-open-new" => self.open(window, arg, false),
            "bm-private" => self.open(window, arg, true),
            "bm-remove" => {
                self.store.remove_bookmark(arg);
                self.keep_icons();
            }
            "bm-left" => self.store.move_bookmark(arg, -1),
            "bm-right" => self.store.move_bookmark(arg, 1),
            "bm-hide" => self.store.set("bookmarks_bar", "off"),
            "bm-rename" => {
                if let Some((url, title)) = arg.split_once('\t') {
                    self.store.rename_bookmark(url, title.trim());
                }
            }
            _ => {}
        }
        true
    }

    /// A change asked for by one of our pages. Returns false to close the window.
    fn setting(&mut self, window: &Window, id: u32, url: &str) -> bool {
        let Some(index) = self.tabs.iter().position(|t| t.id == id) else {
            return true;
        };
        let page = self.tabs[index].url.clone();
        // Each page may only ask for its own kind of change, with the secret token
        let Some((key, value)) = pages::parse_action(url, &self.token) else {
            return true;
        };
        if !pages::allowed_action(&page, &key, &value) {
            return true;
        }
        self.active = index;
        match (key.as_str(), value.as_str()) {
            ("allow", target) => {
                let target = decode(target);
                self.guard.allow(host_of(&target));
                self.load(&target);
            }
            ("search_open", target) => self.open_result(&decode(target)),
            ("offline_open", saved) => self.load(&format!("kev://saved/{saved}")),
            ("offline_delete", saved) => {
                self.store.remove_saved(saved);
                self.reload();
            }
            ("open" | "folder", number) => {
                let list = self.store.downloads();
                if let Some(download) = list.iter().find(|d| d.id.to_string() == number) {
                    if key == "open" {
                        launch(&download.path);
                    } else {
                        reveal(&download.path);
                    }
                }
            }
            ("restart", "now") => {
                self.restart = true;
                return false;
            }
            ("identity", "new") => self.load("kev://privacy?confirm-identity"),
            ("identity", "sure") => {
                for tab in &self.tabs {
                    let _ = tab.view.clear_all_browsing_data();
                }
                // Cleared once more at the start, in case this run ends first
                let _ = std::fs::write(self.store.data_dir().join("wipe"), "");
                if !self.started.tor {
                    self.store.save_session(&[]);
                }
                self.tabs.clear();
                self.restart = true;
                return false;
            }
            ("proxy", "choose") => self.load("kev://privacy?ask-proxy"),
            ("onboard", choice) => {
                self.store.set("onboarded", "on");
                if choice == "default" {
                    for switch in kev_core::privacy::switches() {
                        let value = if switch.default { "on" } else { "off" };
                        self.store.set(switch.key, value);
                    }
                    self.apply(window);
                    self.load(HOME_PAGE);
                } else {
                    self.load("kev://privacy?setup");
                }
            }
            ("clear", "downloads") => {
                self.store.clear_downloads();
                self.reload();
            }
            ("clear", "history") => {
                self.store.clear_history();
                self.reload();
            }
            ("clear", "data") => {
                let _ = self.tabs[index].view.clear_all_browsing_data();
                self.reload();
            }
            (key, value) => {
                match (key, value) {
                    ("privacy_save", changes) => {
                        for (key, value) in changes.split(',').filter_map(|c| c.split_once(':')) {
                            // Only the switches that the page offers
                            if kev_core::privacy::switches().any(|s| s.key == key) {
                                self.store.set(key, value);
                            }
                        }
                    }
                    ("proxy", "off") => self.store.set("proxy", ""),
                    ("proxy_set", address) => {
                        let address = decode(address);
                        if !is_proxy(&address) {
                            self.load("kev://privacy?ask-proxy");
                            return true;
                        }
                        self.store.set("proxy", &address);
                    }
                    _ => self.store.set(key, value),
                }
                // The Privacy Centre then shows that it saved, and asks for a restart
                let centre = page.starts_with("kev://privacy");
                if centre {
                    kev_core::privacy::saved();
                    self.tabs[index].url = "kev://privacy?saved".into();
                }
                if centre || kev_core::privacy::switches().any(|s| s.key == key) {
                    self.apply(window);
                } else {
                    self.reload();
                }
            }
        }
        true
    }

    fn reload(&self) {
        if let Some(tab) = self.tabs.get(self.active) {
            let _ = tab.view.evaluate_script("location.reload()");
        }
    }

    /// Puts changed settings to work.
    fn apply(&mut self, window: &Window) {
        if lists::options(&self.store.settings()) != self.rules {
            self.build_rules(false);
        }
        self.rebuild_tabs(window);
    }

    /// Opens a search result. Anything that could run as a program only has its
    /// folder opened.
    fn open_result(&mut self, target: &str) {
        if target.starts_with("http") {
            self.load(target);
            return;
        }
        let path = Path::new(target);
        let safe = [
            "txt", "md", "pdf", "png", "jpg", "jpeg", "mp3", "mp4", "mkv", "docx", "odt", "xlsx",
            "pptx", "rs", "c", "cpp", "h", "toml", "json",
        ];
        let kind = path.extension().unwrap_or_default().to_string_lossy();
        if safe.contains(&kind.to_lowercase().as_str()) {
            launch(path);
        } else {
            reveal(path);
        }
    }
}

/// Builds the answer to a kev:// request.
fn serve(store: &Store, token: &str, address: &str) -> http::Response<Cow<'static, [u8]>> {
    let mut response = http::Response::builder();
    let body = if address.starts_with("kev://wallpaper") {
        response = response.header("Content-Type", "image/jpeg");
        std::fs::read(store.wallpaper()).unwrap_or_default()
    } else if let Some(id) = address.strip_prefix("kev://saved/") {
        // A copy of someone else's page: none of its scripts may run here
        response = response
            .header("Content-Type", "text/html; charset=utf-8")
            .header(
                "Content-Security-Policy",
                "script-src 'none'; object-src 'none'",
            );
        let file = store.saved_file(id);
        file.and_then(|file| std::fs::read(file).ok())
            .unwrap_or_default()
    } else {
        response = response.header("Content-Type", "text/html; charset=utf-8");
        pages::render(address, store, token, BLOCKER_NOTE).into_bytes()
    };
    response.body(Cow::Owned(body)).unwrap_or_default()
}

/// Opens a file with its usual app.
fn launch(path: &Path) {
    let mut command = if cfg!(windows) {
        Command::new("explorer")
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    if let Err(error) = command.arg(path).spawn() {
        eprintln!("kev: cannot open {}: {error}", path.display());
    }
}

/// Shows a file in the system's file manager.
fn reveal(path: &Path) {
    let mut command;
    if cfg!(windows) {
        command = Command::new("explorer");
        command.arg("/select,").arg(path);
    } else if cfg!(target_os = "macos") {
        command = Command::new("open");
        command.arg("-R").arg(path);
    } else {
        command = Command::new("xdg-open");
        command.arg(path.parent().unwrap_or(path));
    }
    if let Err(error) = command.spawn() {
        eprintln!("kev: cannot open the folder: {error}");
    }
}

/// Opens the browser window. All data is kept inside `folder`.
pub fn run(input: Option<String>, folder: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let resume = std::env::var_os(RESUME).is_some();
    if resume {
        // SAFETY: there is only one thread this early.
        unsafe { std::env::remove_var(RESUME) };
        // The engine of the Kev that is closing has to be gone first
        std::thread::sleep(Duration::from_secs(2));
    }
    let store = Store::new(folder.clone(), folder.join("data"));
    let mut started = store.settings();
    pages::remember_start(&started);
    // Each Tor run gets its own name, which makes Tor use a new route
    let token = pages::token();
    if started.tor {
        let name = format!("://kev{:x}:x@", derived(&token, "circuit"));
        // Windows cannot send a name to a SOCKS proxy
        started.proxy = if cfg!(target_os = "macos") {
            TOR_PROXY.replace("://", &name)
        } else {
            TOR_PROXY.into()
        };
    }
    // Before the block lists are fetched
    kev_core::net::set_proxy(started.network_proxy());
    // Dates in the greeting follow the computer
    pages::set_utc_offset(utc_offset());

    let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("kev")
        .with_theme(Some(tao::window::Theme::Dark))
        .with_inner_size(LogicalSize::new(1200.0, 800.0))
        .build(&event_loop)?;

    store.stop_downloads();
    if started.forget_on_close {
        store.clear_history();
        store.save_session(&[]);
    }
    if started.clear_downloads_on_close {
        store.clear_downloads();
    }
    let proxy = event_loop.create_proxy();
    let toolbar_proxy = proxy.clone();
    let mut context = WebContext::new(Some(folder.join("webview")));
    // The toolbar shares the engine's settings, so that its icons take the same route
    let toolbar = WebViewBuilder::new_with_web_context(&mut context)
        .with_bounds(areas(&window, 88.0).0)
        .with_incognito(true)
        .with_html(toolbar_html())
        .with_ipc_handler(move |request| {
            let message: Value = serde_json::from_str(request.body()).unwrap_or_default();
            let text = |key: &str| message[key].as_str().unwrap_or_default().to_string();
            let _ = toolbar_proxy.send_event(Message::Command(text("cmd"), text("arg")));
        });
    let toolbar = engine::configure(toolbar, &started).build_as_child(&window)?;

    let icons = std::fs::read_to_string(store.data_dir().join("icons.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let mut browser = Browser {
        icons,
        context,
        token,
        guard: Guard::start(&store),
        started,
        store,
        proxy,
        toolbar,
        shield: Default::default(),
        tabs: Vec::new(),
        active: 0,
        next_id: 0,
        closed: Vec::new(),
        rules: 0,
        status: String::new(),
        sheet: 0.0,
        restart: false,
    };
    browser.build_rules(false);

    let settings = browser.store.settings();
    let restore = settings.restore_tabs || (resume && !settings.tor);
    let mut start = match input {
        Some(input) => vec![kev_core::normalize_url(Some(&input), settings.search_url())],
        None if restore => browser.store.session(),
        None => Vec::new(),
    };
    if start.is_empty() {
        start.push(HOME_PAGE.to_string());
    }
    // The very first run asks how private to be
    if !settings.onboarded {
        start.insert(0, "kev://privacy".to_string());
    }
    // Cookies and site data left over from before, which have to go
    let wipe = browser.store.data_dir().join("wipe");
    if wipe.exists() || browser.started.forget_on_close {
        if let Ok(tab) = browser.make_tab(&window, HOME_PAGE, false) {
            let _ = tab.view.clear_all_browsing_data();
        }
        let _ = std::fs::remove_file(wipe);
    }
    for url in &start {
        browser.open(&window, url, false);
    }
    browser.active = 0;
    browser.layout(&window);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let mut open = true;
        match event {
            Event::LoopDestroyed => {
                if browser.restart {
                    restart();
                }
            }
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
                    Message::Setting(id, url) => open = browser.setting(&window, id, &url),
                    Message::Replace(id, url) => {
                        if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) {
                            let _ = tab.view.load_url(&to_engine(&url));
                            tab.url = url;
                        }
                    }
                    Message::Wallpaper(picture) => browser.set_wallpaper(&picture),
                    // The refresh below updates the toolbar
                    Message::Downloads => {}
                    Message::Saved(url, copy) => browser.keep_page(&url, &copy),
                    Message::Rules(rules) => match *rules {
                        Some(rules) => browser.shield.install(rules, &browser.proxy),
                        None => browser.status = "Could not build the rules".into(),
                    },
                    Message::Status(status) => {
                        browser.status = status;
                        for tab in &browser.tabs {
                            browser.shield.apply(&tab.view, &tab.page);
                        }
                    }
                    Message::Open(url) => {
                        let private = browser.tabs.get(browser.active).is_some_and(|t| t.private);
                        browser.open(&window, &url, private);
                    }
                    Message::Title(id, title) => {
                        if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id) {
                            tab.title = title;
                        }
                    }
                    Message::Icon(id, icon) => {
                        // It comes from a page: accept only something an <img> can show
                        let picture = ["data:image/", "https://", "http://"]
                            .iter()
                            .any(|start| icon.starts_with(start));
                        if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id)
                            && picture
                            && icon.len() < 150_000
                        {
                            tab.icon = icon;
                            browser.keep_icons();
                        }
                    }
                    Message::Loaded(id, url, finished) => {
                        if let Some(tab) = browser.tabs.iter_mut().find(|t| t.id == id)
                            && url != "about:blank"
                        {
                            if host_of(&tab.url) != host_of(&url) {
                                tab.icon.clear();
                            }
                            tab.url = url.clone();
                            *tab.page.url.borrow_mut() = url.clone();
                            tab.page.blocking.set(browser.store.blocking(&url));
                            browser.shield.apply(&tab.view, &tab.page);
                            if finished {
                                browser.shield.loaded(&tab.view, &tab.page);
                                if !tab.private && !browser.started.tor {
                                    browser.store.add_history(&url, &tab.title);
                                }
                            }
                        }
                        browser.save_session();
                    }
                }
                browser.refresh(&window);
            }
            _ => {}
        }
        if !open {
            if !browser.tabs.is_empty() {
                browser.save_session();
            }
            *control_flow = ControlFlow::Exit;
        }
    });
}

/// Starts a fresh Kev with the same tabs.
fn restart() {
    let started =
        std::env::current_exe().and_then(|program| Command::new(program).env(RESUME, "1").spawn());
    if let Err(error) = started {
        eprintln!("kev: could not restart: {error}");
    }
}

/// The computer's time zone, in minutes from UTC. Windows is left at UTC.
fn utc_offset() -> i32 {
    if cfg!(windows) {
        return 0;
    }
    let Ok(output) = Command::new("date").arg("+%z").output() else {
        return 0;
    };
    // Hours and minutes: +0530
    let text = String::from_utf8_lossy(&output.stdout);
    let number: i32 = text.trim().parse().unwrap_or(0);
    number / 100 * 60 + number % 100
}
