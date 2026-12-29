//! Linux (WebKitGTK) code.
#![cfg(target_os = "linux")]

mod adblock;
mod pages;
mod panels;
mod store;
mod tabs;
mod theme;
mod widgets;

use gtk::{gdk, glib, prelude::*};
use std::path::PathBuf;
use tao::{platform::unix::WindowExtUnix, window::Window};
use webkit2gtk::{
    CookieManagerExt, CookiePersistentStorage, WebContext, WebContextExt, WebViewExt,
};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

use tabs::Ui;

/// Builds the browser window inside the GTK box.
pub fn attach(
    builder: WebViewBuilder,
    window: &Window,
) -> Result<WebView, Box<dyn std::error::Error>> {
    let vbox = window.default_vbox().ok_or("GTK box not found")?;

    // Native GTK widgets: lighter than an HTML toolbar, and web pages cannot touch them
    theme::apply();
    let ui = Ui::new(vbox, window.gtk_window().clone().upcast());

    let first_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let webview = builder
        .with_download_started_handler(|_, path| {
            download_target(path);
            true
        })
        .build_gtk(&first_page)?;
    let first = webview.webview();
    if let Some(context) = first.context() {
        setup_context(&context);
    }

    // The page from the command line, or the new tab page
    let start = match std::env::args().nth(1) {
        Some(input) => kev_core::normalize_url(Some(&input)),
        None => pages::NEW_TAB.to_string(),
    };
    first.stop_loading();
    ui.add_tab(&first_page, &first, true);

    panels::connect(&ui);
    shortcuts(&ui);

    let blocker = ui.blocker.clone();
    let u = ui.clone();
    blocker.start(move || {
        u.refresh_blocking(&first);
        first.load_uri(&start);
    });

    Ok(webview)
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

/// Settings shared by every tab: built-in pages and saved logins.
fn setup_context(context: &WebContext) {
    pages::register(context);

    let _ = std::fs::create_dir_all(store::data_dir());
    if let (Some(cookies), Some(path)) = (
        context.cookie_manager(),
        store::data_dir().join("cookies.sqlite").to_str(),
    ) {
        cookies.set_persistent_storage(path, CookiePersistentStorage::Sqlite);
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
            k::T if ctrl => u.reopen_tab(),
            k::w | k::W if ctrl => u.close_current(),
            k::Tab if ctrl => u.step_tab(true),
            k::ISO_Left_Tab if ctrl => u.step_tab(false),
            k::l | k::L if ctrl => u.address.grab_focus(),
            k::r | k::R if ctrl => u.reload.clicked(),
            k::F5 => u.reload.clicked(),
            k::d | k::D if ctrl => u.star.clicked(),
            k::f | k::F if ctrl => u.show_find(),
            k::h | k::H if ctrl => u.load(pages::HISTORY),
            k::plus | k::equal | k::KP_Add if ctrl => u.zoom(0.1),
            k::minus | k::KP_Subtract if ctrl => u.zoom(-0.1),
            k::_0 if ctrl => u.reset_zoom(),
            k::Left if alt => u.back.clicked(),
            k::Right if alt => u.forward.clicked(),
            k::Home if alt => u.load(pages::NEW_TAB),
            k::Escape if u.find_bar.is_visible() => u.hide_find(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
}
