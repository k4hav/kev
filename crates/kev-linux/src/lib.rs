//! Linux (WebKitGTK) code.
#![cfg(target_os = "linux")]

mod adblock;
mod bookmarks;
mod centre;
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
use kev_core::{
    pages,
    store::{Settings, Store},
};
use std::rc::Rc;
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    platform::unix::WindowExtUnix,
    window::WindowBuilder,
};
use webkit2gtk::{
    CacheModel, CookieAcceptPolicy, CookieManagerExt, CookiePersistentStorage, URISchemeRequestExt,
    UserContentManager, WebContext, WebContextExt, WebViewExt, WebsiteDataManagerExt,
};

use tabs::Ui;

const BLOCKER_NOTE: &str = "Blocks ads and trackers with EasyList and EasyPrivacy";

/// Opens the browser window and runs until it is closed.
pub fn run(input: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    // Set by the "Restart" button, to bring the open tabs back
    let resume = std::env::var_os(privacy::RESUME).is_some();
    // SAFETY: there is only one thread this early.
    unsafe { std::env::remove_var(privacy::RESUME) };
    let store = Store::new(
        glib::user_config_dir().join("kev"),
        glib::user_data_dir().join("kev"),
    );
    media::prepare(&store.settings());
    pages::remember_start(&store.settings());
    // Before the block lists are fetched
    kev_core::net::set_proxy(store.settings().network_proxy());

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("kev")
        // Dialogs are dark too
        .with_theme(Some(tao::window::Theme::Dark))
        .with_inner_size(tao::dpi::LogicalSize::new(1200.0, 800.0))
        .build(&event_loop)?;
    let vbox = window.default_vbox().ok_or("GTK box not found")?;

    store.stop_downloads();
    // Nothing from earlier runs stays behind either
    if store.settings().forget_on_close {
        store.clear_history();
        store.save_session(&[]);
        let _ = std::fs::remove_file(store.data_dir().join("cookies.sqlite"));
    }
    if store.settings().clear_downloads_on_close {
        store.clear_downloads();
    }
    theme::apply(store.settings().colors());
    // Native GTK widgets: lighter than an HTML toolbar, and web pages cannot touch them
    let ui = Ui::new(vbox, window.gtk_window().clone().upcast(), store);

    // Tor mode and "forget on close" keep everything in memory
    let context = if media::tor() || ui.store.settings().forget_on_close {
        WebContext::new_ephemeral()
    } else {
        WebContext::new()
    };
    setup_context(&context, &ui);
    ui.keep_context(&context);
    let manager = UserContentManager::new();
    let first = webkit2gtk::WebView::builder()
        .user_content_manager(&manager)
        .web_context(&context)
        .build();
    let first_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    first_page.pack_start(&first, true, true, 0);
    ui.add_tab(&first_page, &first, true);
    ui.start_memory_saver();

    panels::connect(&ui);
    shortcuts(&ui);

    // The command line page, else last time's tabs, else the new tab page
    let search = ui.store.settings().search_url();
    // Tor mode never brings back tabs from a normal session
    let restore = ui.store.settings().restore_tabs || (resume && !media::tor());
    let mut start: Vec<String> = match input {
        Some(input) => vec![kev_core::normalize_url(Some(&input), search)],
        None if restore => ui.store.session(),
        None => Vec::new(),
    };
    if start.is_empty() {
        start.push(kev_core::HOME_PAGE.to_string());
    }
    // The very first run asks how private to be
    if !ui.store.settings().onboarded {
        start.insert(0, "kev://privacy".to_string());
    }
    ui.blocker.set_options(&ui.store.settings());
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
        if let Event::LoopDestroyed = event {
            privacy::start_again();
        }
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
    setup_context(&context, ui);
    context
}

/// Settings shared by every tab: the sandbox, built-in pages, saved logins and icons.
fn setup_context(context: &WebContext, ui: &Ui) {
    // Web pages run cut off from your files. Must come before the first page.
    context.set_sandbox_enabled(true);
    register_pages(context, ui);

    // A smaller in-memory cache than the default for web browsers
    context.set_cache_model(CacheModel::DocumentBrowser);

    let settings = ui.store.settings();
    apply_privacy(context, &settings);
    privacy::apply_proxy(context, &privacy::proxy_address(&settings, &ui.token));
    if settings.standard_locale {
        context.set_preferred_languages(&["en-US", "en"]);
    }

    if context.is_ephemeral() {
        // Site icons for private tabs: WebKit keeps them in memory and writes nothing
        // for a private context, so the folder stays empty
        let icons = ui.store.data_dir().join("favicons-private");
        context.set_favicon_database_directory(icons.to_str());
        privacy::watch_downloads(context, ui);
        return;
    }
    downloads::track(context, ui);
    let data = ui.store.data_dir();
    let _ = std::fs::create_dir_all(data);
    if let (Some(cookies), Some(path)) = (
        context.cookie_manager(),
        data.join("cookies.sqlite").to_str(),
    ) {
        cookies.set_persistent_storage(path, CookiePersistentStorage::Sqlite);
    }
    context.set_favicon_database_directory(data.join("favicons").to_str());
}

/// Blocks cookies from other sites and WebKit's cross-site tracking.
fn apply_privacy(context: &WebContext, settings: &Settings) {
    let block = settings.third_party_cookies;
    if let Some(cookies) = context.cookie_manager() {
        cookies.set_accept_policy(if block {
            CookieAcceptPolicy::NoThirdParty
        } else {
            CookieAcceptPolicy::Always
        });
    }
    if let Some(manager) = context.website_data_manager() {
        manager.set_itp_enabled(block);
        manager.set_persistent_credential_storage_enabled(settings.remember_logins);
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
