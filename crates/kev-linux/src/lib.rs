//! Linux (WebKitGTK) code.
#![cfg(target_os = "linux")]

mod adblock;
mod downloads;
mod media;
mod offline;
mod panels;
mod privacy;
mod tabs;
mod theme;
mod wallpaper;
mod widgets;

use gtk::{gdk, gio, glib, prelude::*};
use kev_core::{pages, safety::Verdict, store::Store};
use std::{path::PathBuf, rc::Rc};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    platform::unix::WindowExtUnix,
    window::WindowBuilder,
};
use webkit2gtk::{
    CacheModel, CookieAcceptPolicy, CookieManagerExt, CookiePersistentStorage, URISchemeRequestExt,
    WebContext, WebContextExt, WebViewExt, WebsiteDataManagerExt,
};
use wry::{WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

use tabs::Ui;

const BLOCKER_NOTE: &str = "Blocks ads and trackers with EasyList and EasyPrivacy";

/// Opens the browser window and runs until it is closed.
pub fn run(input: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(
        glib::user_config_dir().join("kev"),
        glib::user_data_dir().join("kev"),
    );
    media::prepare(&store.settings());

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("kev")
        .with_inner_size(tao::dpi::LogicalSize::new(1200.0, 800.0))
        .build(&event_loop)?;
    let vbox = window.default_vbox().ok_or("GTK box not found")?;

    store.stop_downloads();
    theme::apply(store.settings().colors());
    // Native GTK widgets: lighter than an HTML toolbar, and web pages cannot touch them
    let ui = Ui::new(vbox, window.gtk_window().clone().upcast(), store);

    let first_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let downloads = ui.clone();
    let webview = WebViewBuilder::new()
        .with_download_started_handler(move |url, path| {
            // Nothing is saved from a site on the danger lists
            let settings = downloads.store.settings();
            if let Verdict::Block(page) = downloads.guard.check(&url, &settings)
                && (page.contains("why=phishing") || page.contains("why=malware"))
            {
                eprintln!("kev: blocked a download from {url}");
                return false;
            }
            download_target(path);
            true
        })
        .build_gtk(&first_page)?;
    let first = webview.webview();
    if let Some(context) = first.context() {
        setup_context(&context, &ui);
        ui.keep_context(&context);
    }
    ui.add_tab(&first_page, &first, true);
    ui.start_memory_saver();

    panels::connect(&ui);
    shortcuts(&ui);

    // The command line page, else last time's tabs, else the new tab page
    let search = ui.store.settings().search_url();
    let restore = ui.store.settings().restore_tabs;
    let mut start: Vec<String> = match input {
        Some(input) => vec![kev_core::normalize_url(Some(&input), search)],
        None if restore => ui.store.session(),
        None => Vec::new(),
    };
    if start.is_empty() {
        start.push(kev_core::HOME_PAGE.to_string());
    }
    let u = ui.clone();
    ui.blocker.clone().start(move || {
        u.refresh_blocking(&first);
        u.visit(&first, &start[0]);
        for url in &start[1..] {
            u.open(url, false);
        }
    });

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let _ = &webview; // keeps the first webview alive
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            ui.save_session();
            *control_flow = ControlFlow::Exit;
        }
    });
}

/// wry saves downloads to the XDG Downloads folder, for every tab. Without that
/// setting it would use the current folder, so fall back to ~/Downloads.
fn download_target(path: &mut PathBuf) {
    if glib::user_special_dir(glib::UserDirectory::Downloads).is_none() {
        let folder = glib::home_dir().join("Downloads");
        let _ = std::fs::create_dir_all(&folder);
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            let mut target = folder.join(name);
            let mut number = 1;
            while target.exists() {
                target = folder.join(format!("{number}-{name}"));
                number += 1;
            }
            *path = target;
        }
    }
    eprintln!("kev: saving to {}", path.display());
}

/// Serves the kev:// pages.
fn register_pages(context: &WebContext, ui: &Ui) {
    let (store, token): (Store, Rc<str>) = (ui.store.clone(), ui.token.clone());
    context.register_uri_scheme("kev", move |request| {
        let url = request.uri().unwrap_or_default();
        // The wallpaper is only for our own pages, not for websites
        if url.starts_with("kev://wallpaper") {
            let ours = request.web_view().and_then(|view| view.uri());
            let picture = std::fs::read(store.wallpaper())
                .ok()
                .filter(|_| ours.is_some_and(|page| page.starts_with("kev://")));
            let picture = picture.unwrap_or_default();
            let length = picture.len() as i64;
            let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(picture));
            request.finish(&stream, length, Some("image/jpeg"));
            return;
        }
        let (request, store, token) = (request.clone(), store.clone(), token.to_string());
        glib::spawn_future_local(async move {
            // A computer search takes seconds, so pages are built on another thread
            let page =
                gio::spawn_blocking(move || pages::render(&url, &store, &token, BLOCKER_NOTE));
            let html = page.await.unwrap_or_default();
            let length = html.len() as i64;
            let bytes = glib::Bytes::from_owned(html.into_bytes());
            let stream = gio::MemoryInputStream::from_bytes(&bytes);
            request.finish(&stream, length, Some("text/html"));
        });
    });
}

/// A context that writes nothing to disk, for private tabs.
pub(crate) fn private_context(ui: &Ui) -> WebContext {
    let context = WebContext::new_ephemeral();
    register_pages(&context, ui);
    privacy::watch_downloads(&context, ui);
    context.set_cache_model(CacheModel::DocumentBrowser);
    let settings = ui.store.settings();
    apply_privacy(&context, settings.third_party_cookies);
    privacy::apply_proxy(&context, &settings.proxy);
    context
}

/// Settings shared by every tab: built-in pages, saved logins and site icons.
fn setup_context(context: &WebContext, ui: &Ui) {
    register_pages(context, ui);

    downloads::track(context, ui);

    // A smaller in-memory cache than the default for web browsers
    context.set_cache_model(CacheModel::DocumentBrowser);

    let data = ui.store.data_dir();
    let _ = std::fs::create_dir_all(data);
    if let (Some(cookies), Some(path)) = (
        context.cookie_manager(),
        data.join("cookies.sqlite").to_str(),
    ) {
        cookies.set_persistent_storage(path, CookiePersistentStorage::Sqlite);
    }
    apply_privacy(context, ui.store.settings().third_party_cookies);
    privacy::apply_proxy(context, &ui.store.settings().proxy);
    context.set_favicon_database_directory(data.join("favicons").to_str());
}

/// Blocks cookies from other sites and WebKit's cross-site tracking.
fn apply_privacy(context: &WebContext, block: bool) {
    if let Some(cookies) = context.cookie_manager() {
        cookies.set_accept_policy(if block {
            CookieAcceptPolicy::NoThirdParty
        } else {
            CookieAcceptPolicy::Always
        });
    }
    if let Some(manager) = context.website_data_manager() {
        manager.set_itp_enabled(block);
    }
}

fn shortcuts(ui: &Ui) {
    let u = ui.clone();
    ui.window.connect_key_press_event(move |_, key| {
        use gdk::keys::constants as k;
        let ctrl = key.state().contains(gdk::ModifierType::CONTROL_MASK);
        let alt = key.state().contains(gdk::ModifierType::MOD1_MASK);
        match key.keyval() {
            k::t if ctrl => u.new_tab(),
            k::N if ctrl => u.new_private_tab(),
            k::T if ctrl => u.reopen_tab(),
            k::w | k::W if ctrl => u.close_current(),
            k::Tab if ctrl => u.step_tab(true),
            k::ISO_Left_Tab if ctrl => u.step_tab(false),
            k::l | k::L if ctrl => u.address.grab_focus(),
            k::r | k::R if ctrl => u.reload.clicked(),
            k::F5 => u.reload.clicked(),
            k::F11 => u.toggle_fullscreen(),
            k::F12 => u.inspect(),
            k::p | k::P if ctrl => u.print(),
            k::d | k::D if ctrl => u.toggle_bookmark(),
            k::f | k::F if ctrl => u.show_find(),
            k::s | k::S if ctrl => offline::save(&u),
            k::o | k::O if ctrl => u.load("kev://offline"),
            k::k | k::K if ctrl => u.load("kev://search"),
            k::h | k::H if ctrl => u.load("kev://history"),
            k::j | k::J if ctrl => u.load("kev://downloads"),
            k::comma if ctrl => u.load("kev://settings"),
            k::plus | k::equal | k::KP_Add if ctrl => u.zoom(0.1),
            k::minus | k::KP_Subtract if ctrl => u.zoom(-0.1),
            k::_0 if ctrl => u.reset_zoom(),
            k::Left if alt => u.back.clicked(),
            k::Right if alt => u.forward.clicked(),
            k::Home if alt => u.load(kev_core::HOME_PAGE),
            k::Escape if u.find_bar.is_visible() => u.hide_find(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
}
