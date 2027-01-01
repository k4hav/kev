//! Fingerprint protection, the proxy and private tabs.

use crate::{media, tabs::Ui};
use gtk::{glib, prelude::*};
use kev_core::{
    safety::Verdict,
    store::{Settings, TOR_PROXY},
};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
};
use webkit2gtk::{
    Download, DownloadExt, NetworkProxyMode, NetworkProxySettings, URIRequestExt,
    UserContentInjectedFrames, UserContentManager, UserContentManagerExt, UserScript,
    UserScriptInjectionTime, WebContext, WebContextExt, WebViewExt, WebsiteData,
    WebsiteDataManagerExt, WebsiteDataManagerExtManual, WebsiteDataTypes,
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

/// Stops link pings and beacons in one tab. WebKit's own setting for this does nothing.
pub fn block_pings(manager: &UserContentManager) {
    manager.add_script(&UserScript::new(
        include_str!("pings.js"),
        UserContentInjectedFrames::AllFrames,
        UserScriptInjectionTime::Start,
        &["http://*/*", "https://*/*"],
        &[],
    ));
}

/// The proxy to use. In Tor mode each run gets its own name, which makes Tor use
/// a different route from earlier runs.
pub fn proxy_address(settings: &Settings, secret: &str) -> String {
    if !settings.tor {
        return settings.proxy.clone();
    }
    let mut hasher = DefaultHasher::new();
    ("circuit", secret).hash(&mut hasher);
    TOR_PROXY.replace("://", &format!("://kev{:x}:x@", hasher.finish()))
}

static RESTART: AtomicBool = AtomicBool::new(false);
static FORGET_TABS: AtomicBool = AtomicBool::new(false);

/// Closes this Kev and starts a fresh one.
fn restart(ui: &Ui) {
    RESTART.store(true, Ordering::Relaxed);
    ui.window.close();
}

/// Tells the next Kev to open the same tabs again.
pub const RESUME: &str = "KEV_RESUME";
static KEEP_TABS: AtomicBool = AtomicBool::new(false);

/// Restarts to apply settings, keeping the open tabs.
pub fn restart_now(ui: &Ui) {
    KEEP_TABS.store(true, Ordering::Relaxed);
    ui.save_session();
    restart(ui);
}

/// After a new identity, the old tabs must not be saved again on the way out.
pub fn forget_tabs() -> bool {
    FORGET_TABS.load(Ordering::Relaxed)
}

/// Called once the window is gone.
pub fn start_again() {
    if !RESTART.load(Ordering::Relaxed) {
        return;
    }
    let started = std::env::current_exe().and_then(|program| {
        let mut command = Command::new(program);
        media::restore_env(&mut command);
        if KEEP_TABS.load(Ordering::Relaxed) {
            command.env(RESUME, "1");
        }
        command.spawn()
    });
    if let Err(error) = started {
        eprintln!("kev: could not restart: {error}");
    }
}

fn confirm(ui: &Ui, question: &str, yes: &str, done: impl Fn(&Ui) + 'static) {
    let dialog = gtk::MessageDialog::new(
        Some(&ui.window),
        gtk::DialogFlags::MODAL,
        gtk::MessageType::Question,
        gtk::ButtonsType::None,
        question,
    );
    dialog.add_button("Cancel", gtk::ResponseType::Cancel);
    dialog.add_button(yes, gtk::ResponseType::Accept);
    let ui = ui.clone();
    let done = std::rc::Rc::new(done);
    dialog.connect_response(move |dialog, answer| {
        let (dialog, ui, done) = (dialog.clone(), ui.clone(), done.clone());
        // The dialog has to be gone first: GTK ignores a request to close the window
        // while a dialog is in front of it
        glib::idle_add_local_once(move || {
            // SAFETY: nothing uses the dialog after this.
            unsafe { dialog.destroy() };
            if answer == gtk::ResponseType::Accept {
                done(&ui);
            }
        });
    });
    dialog.show_all();
}

/// Switches Tor mode on or off, which takes a fresh start.
pub fn set_tor(ui: &Ui, on: bool) {
    let question = if on {
        "Restart Kev in Tor mode? The tor service must be running."
    } else {
        "Leave Tor mode and restart Kev?"
    };
    confirm(ui, question, "Restart", move |ui| {
        ui.store.set("tor", if on { "on" } else { "off" });
        restart(ui);
    });
}

/// Forgets everything sites use to know you, then starts again.
pub fn new_identity(ui: &Ui) {
    let question = "Close all tabs, clear cookies and site data, and restart Kev?";
    confirm(ui, question, "New identity", |ui| {
        let finish = {
            // WebKit wants a callback that could move threads; it never does
            let ui = glib::thread_guard::ThreadGuard::new(ui.clone());
            move || {
                let ui = ui.get_ref();
                FORGET_TABS.store(true, Ordering::Relaxed);
                if !media::tor() {
                    ui.store.save_session(&[]);
                }
                restart(ui);
            }
        };
        match ui.data_manager() {
            Some(manager) => manager.clear(
                WebsiteDataTypes::all(),
                glib::TimeSpan(0),
                gtk::gio::Cancellable::NONE,
                move |_| finish(),
            ),
            None => finish(),
        }
    });
}

/// Asks to restart, right after a change that needs one.
pub fn ask_restart(ui: &Ui) {
    let question = "This change does nothing until Kev restarts. Restart now?";
    confirm(ui, question, "Restart now", restart_now);
}

/// Removes one site's cookies, storage and history, and reloads the page.
pub fn forget_site(ui: &Ui, host: &str) {
    let question = format!("Remove cookies, site data and history for {host}?");
    let host = host.to_string();
    confirm(ui, &question, "Forget site", move |ui| {
        ui.store.forget_history(&host);
        let Some(view) = ui.current() else { return };
        let manager = view.context().and_then(|c| c.website_data_manager());
        let Some(manager) = manager else { return };
        // WebKit wants callbacks that could move threads; they never do
        let kept = glib::thread_guard::ThreadGuard::new((manager.clone(), view));
        let name = host.split(':').next().unwrap_or_default().to_string();
        manager.fetch(
            WebsiteDataTypes::all(),
            gtk::gio::Cancellable::NONE,
            move |found| {
                let (manager, view) = kept.into_inner();
                // WebKit lists data by site: google.com also covers mail.google.com
                let ours: Vec<_> = found
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|data| {
                        data.name()
                            .is_some_and(|site| same_site(&name, site.as_str()))
                    })
                    .collect();
                let ours: Vec<&WebsiteData> = ours.iter().collect();
                let reload = glib::thread_guard::ThreadGuard::new(view);
                manager.remove(
                    WebsiteDataTypes::all(),
                    &ours,
                    gtk::gio::Cancellable::NONE,
                    move |_| reload.into_inner().reload(),
                );
            },
        );
    });
}

fn same_site(host: &str, site: &str) -> bool {
    host == site || host.ends_with(&format!(".{site}")) || site.ends_with(&format!(".{host}"))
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

/// Cancels downloads from phishing and malware sites, and saves the rest even when
/// no Downloads folder is set up.
pub fn refuse_dangerous(ui: &Ui, download: &Download) {
    let url = download.request().and_then(|request| request.uri());
    let settings = ui.store.settings();
    if let Verdict::Block(page) = ui.guard.check(&url.unwrap_or_default(), &settings)
        && (page.contains("why=phishing") || page.contains("why=malware"))
    {
        eprintln!("kev: blocked a dangerous download");
        download.cancel();
        return;
    }
    if glib::user_special_dir(glib::UserDirectory::Downloads).is_some() {
        return;
    }
    download.connect_decide_destination(|download, name| {
        let folder = glib::home_dir().join("Downloads");
        let _ = std::fs::create_dir_all(&folder);
        let name = std::path::Path::new(name).file_name();
        let name = name.map_or("download".into(), |n| n.to_string_lossy());
        let mut target = folder.join(name.as_ref());
        let mut number = 1;
        while target.exists() {
            target = folder.join(format!("{number}-{name}"));
            number += 1;
        }
        let Ok(uri) = glib::filename_to_uri(target, None) else {
            return false;
        };
        download.set_destination(&uri);
        true
    });
}

/// Downloads from private tabs are saved but never listed.
pub fn watch_downloads(context: &WebContext, ui: &Ui) {
    let ui = ui.clone();
    context.connect_download_started(move |_, download| refuse_dangerous(&ui, download));
}
