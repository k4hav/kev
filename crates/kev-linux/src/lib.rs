//! Linux (WebKitGTK) code.
#![cfg(target_os = "linux")]

use gtk::{gdk, glib, prelude::*};
use tao::{platform::unix::WindowExtUnix, window::Window};
use webkit2gtk::WebViewExt;
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

/// Builds the toolbar and the webview inside the GTK box.
pub fn attach(builder: WebViewBuilder, window: &Window) -> Result<WebView, Box<dyn std::error::Error>> {
    let vbox = window.default_vbox().ok_or("GTK box not found")?;

    // Native GTK widgets: lighter than an HTML toolbar, and web pages cannot touch them
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    toolbar.set_border_width(4);
    let back = button("go-previous-symbolic", "Back (Alt+Left)");
    let forward = button("go-next-symbolic", "Forward (Alt+Right)");
    let reload = button("view-refresh-symbolic", "Reload (Ctrl+R)");
    let address = gtk::Entry::new();
    address.set_placeholder_text(Some("Search or enter address"));

    toolbar.pack_start(&back, false, false, 0);
    toolbar.pack_start(&forward, false, false, 0);
    toolbar.pack_start(&reload, false, false, 0);
    toolbar.pack_start(&address, true, true, 0);
    vbox.pack_start(&toolbar, false, false, 0);
    toolbar.show_all();

    let webview = builder.build_gtk(vbox)?;
    let page = webview.webview();

    let view = page.clone();
    back.connect_clicked(move |_| view.go_back());
    let view = page.clone();
    forward.connect_clicked(move |_| view.go_forward());
    let view = page.clone();
    reload.connect_clicked(move |_| view.reload());

    let view = page.clone();
    address.connect_activate(move |entry| {
        view.load_uri(&kev_core::normalize_url(Some(&entry.text())));
        view.grab_focus();
    });

    // Keep the address bar and buttons in sync with the page
    back.set_sensitive(false);
    forward.set_sensitive(false);
    let (bar, back_button, forward_button) = (address.clone(), back.clone(), forward.clone());
    page.connect_uri_notify(move |view| {
        bar.set_text(&view.uri().unwrap_or_default());
        back_button.set_sensitive(view.can_go_back());
        forward_button.set_sensitive(view.can_go_forward());
    });
    let (back_button, forward_button) = (back.clone(), forward.clone());
    page.connect_load_changed(move |view, _| {
        back_button.set_sensitive(view.can_go_back());
        forward_button.set_sensitive(view.can_go_forward());
    });

    // Keyboard shortcuts
    let view = page.clone();
    window.gtk_window().connect_key_press_event(move |_, key| {
        let ctrl = key.state().contains(gdk::ModifierType::CONTROL_MASK);
        let alt = key.state().contains(gdk::ModifierType::MOD1_MASK);
        match key.keyval() {
            gdk::keys::constants::l if ctrl => address.grab_focus(),
            gdk::keys::constants::r if ctrl => view.reload(),
            gdk::keys::constants::Left if alt => view.go_back(),
            gdk::keys::constants::Right if alt => view.go_forward(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });

    Ok(webview)
}

fn button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(Some(icon), gtk::IconSize::Button);
    button.set_tooltip_text(Some(tooltip));
    button
}
