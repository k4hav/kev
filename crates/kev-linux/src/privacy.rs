//! Fingerprint protection, the proxy and private tabs.

use crate::tabs::Ui;
use gtk::{glib, prelude::*};
use std::hash::{DefaultHasher, Hash, Hasher};
use webkit2gtk::{
    DownloadExt, NetworkProxyMode, NetworkProxySettings, URIRequestExt, UserContentInjectedFrames,
    UserContentManager, UserContentManagerExt, UserScript, UserScriptInjectionTime, WebContext,
    WebContextExt, WebsiteDataManagerExt,
};

const SCRIPT: &str = include_str!("fingerprint.js");

/// Adds the fingerprint protection to one tab. `secret` differs on every run, and
/// only a number made from it reaches web pages.
pub fn protect(manager: &UserContentManager, secret: &str) {
    let mut hasher = DefaultHasher::new();
    ("fingerprint", secret).hash(&mut hasher);
    let script = SCRIPT.replace("__SEED__", &(hasher.finish() as u32).to_string());
    manager.add_script(&UserScript::new(
        &script,
        UserContentInjectedFrames::AllFrames,
        UserScriptInjectionTime::Start,
        &["http://*/*", "https://*/*"],
        &[],
    ));
}

/// Sends this context's traffic through `address`, or the system's way if it is empty.
pub fn apply_proxy(context: &WebContext, address: &str) {
    let Some(manager) = context.website_data_manager() else {
        return;
    };
    if address.is_empty() {
        manager.set_network_proxy_settings(NetworkProxyMode::Default, None);
    } else {
        let mut proxy = NetworkProxySettings::new(Some(address), &["localhost", "127.0.0.1"]);
        manager.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut proxy));
    }
}

fn is_proxy(address: &str) -> bool {
    ["http://", "https://", "socks4://", "socks5://"]
        .iter()
        .any(|start| address.len() > start.len() && address.starts_with(start))
        && !address.contains(char::is_whitespace)
}

/// Asks for a proxy address. `done` runs after a usable one is saved.
pub fn ask_proxy(ui: &Ui, done: impl Fn() + 'static) {
    let dialog = gtk::Dialog::with_buttons(
        Some("Proxy"),
        Some(&ui.window),
        gtk::DialogFlags::MODAL,
        &[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Save", gtk::ResponseType::Accept),
        ],
    );
    let label = gtk::Label::new(Some("For example socks5://127.0.0.1:9050"));
    let entry = gtk::Entry::new();
    entry.set_text(&ui.store.settings().proxy);
    entry.set_width_chars(36);
    let shown = dialog.clone();
    entry.connect_activate(move |_| shown.response(gtk::ResponseType::Accept));
    let content = dialog.content_area();
    content.set_spacing(8);
    content.set_border_width(12);
    content.add(&label);
    content.add(&entry);
    let ui = ui.clone();
    dialog.connect_response(move |dialog, answer| {
        let address = entry.text().trim().to_string();
        if answer == gtk::ResponseType::Accept {
            if !is_proxy(&address) {
                // Stay open, so that the address can be corrected
                entry.style_context().add_class("error");
                return;
            }
            ui.store.set("proxy", &address);
            done();
        }
        let dialog = dialog.clone();
        glib::idle_add_local_once(move || unsafe { dialog.destroy() });
    });
    dialog.show_all();
}

/// Downloads from private tabs are saved but never listed. Dangerous sites are
/// still refused.
pub fn watch_downloads(context: &WebContext, ui: &Ui) {
    let ui = ui.clone();
    context.connect_download_started(move |_, download| {
        let url = download.request().and_then(|request| request.uri());
        let settings = ui.store.settings();
        if let kev_core::safety::Verdict::Block(page) =
            ui.guard.check(&url.unwrap_or_default(), &settings)
            && (page.contains("why=phishing") || page.contains("why=malware"))
        {
            download.cancel();
        }
    });
}
