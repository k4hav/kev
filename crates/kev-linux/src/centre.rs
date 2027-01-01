//! The Privacy Centre: everything about privacy, one click from the toolbar.

use crate::{media, panels::*, tabs::Ui};
use gtk::prelude::*;
use kev_core::{pages, store::host_of};
use webkit2gtk::WebViewExt;

/// A title, an optional explanation and a switch.
fn switch_row(content: &gtk::Box, title: &str, hint: &str, on: bool) -> gtk::Switch {
    let text = gtk::Box::new(gtk::Orientation::Vertical, 0);
    text.pack_start(&label(title, "kev-body"), false, false, 0);
    if !hint.is_empty() {
        text.pack_start(&label(hint, "kev-small"), false, false, 0);
    }
    let toggle = gtk::Switch::new();
    toggle.set_active(on);
    toggle.set_valign(gtk::Align::Center);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 20);
    line.style_context().add_class("kev-line");
    line.pack_start(&text, true, true, 0);
    line.pack_end(&toggle, false, false, 0);
    content.pack_start(&line, false, false, 0);
    toggle
}

fn section(content: &gtk::Box, title: &str) {
    content.pack_start(&label(title, "kev-section"), false, false, 0);
}

pub fn open(ui: &Ui) {
    let Some(view) = ui.current() else { return };
    let host = host_of(&view.uri().unwrap_or_default()).to_string();
    let settings = ui.store.settings();
    let tor = media::tor();
    let (panel, outer) = popover(&ui.shield);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
    content.set_border_width(4);
    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_propagate_natural_height(true);
    scroll.set_max_content_height((ui.window.allocated_height() - 130).max(240));
    scroll.set_size_request(340, -1);
    scroll.add(&content);
    outer.pack_start(&scroll, true, true, 0);

    content.pack_start(&label("Privacy Centre", "kev-heading"), false, false, 0);
    let summary = if tor {
        "Tor is on. Nothing is kept after you close Kev."
    } else if !settings.proxy.is_empty() {
        "Traffic goes through your proxy."
    } else {
        "Direct connection. Sites can see your IP address."
    };
    let summary = label(summary, "kev-small");
    summary.set_line_wrap(true);
    summary.set_max_width_chars(40);
    content.pack_start(&summary, false, false, 2);

    // A button that closes the panel and then runs
    let button = |text: &str, class: &str, action: Box<dyn Fn(&Ui)>| {
        let button = gtk::Button::with_label(text);
        if !class.is_empty() {
            button.style_context().add_class(class);
        }
        let (ui, panel) = (ui.clone(), panel.clone());
        button.connect_clicked(move |_| {
            panel.popdown();
            action(&ui);
        });
        button
    };
    let pair = |first: gtk::Button, second: gtk::Button| {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.set_homogeneous(true);
        line.pack_start(&first, true, true, 0);
        line.pack_start(&second, true, true, 0);
        content.pack_start(&line, false, false, 3);
    };

    let full = button(
        "Open full Privacy Centre",
        "kev-filled",
        Box::new(|ui| ui.load("kev://privacy")),
    );
    content.pack_start(&full, false, false, 4);

    let restart = button(
        "Restart Kev to apply changes",
        "kev-filled",
        Box::new(|ui| ui.change_setting("restart", "now")),
    );
    restart.set_no_show_all(true);
    restart.set_visible(pages::needs_restart(&settings));
    content.pack_start(&restart, false, false, 4);

    section(&content, "ANONYMITY");
    let next = if tor { "off" } else { "on" };
    pair(
        button(
            if tor { "Leave Tor mode" } else { "Turn on Tor" },
            "kev-filled",
            Box::new(move |ui| ui.change_setting("tor", next)),
        ),
        button(
            "New identity",
            "kev-tonal",
            Box::new(|ui| ui.change_setting("identity", "new")),
        ),
    );
    pair(
        button("Private tab", "kev-tonal", Box::new(Ui::new_private_tab)),
        button(
            if settings.proxy.is_empty() {
                "Set proxy"
            } else {
                "Change proxy"
            },
            "kev-tonal",
            Box::new(|ui| ui.change_setting("proxy", "choose")),
        ),
    );
    if !settings.proxy.is_empty() {
        let off = button(
            "Turn proxy off",
            "kev-tonal",
            Box::new(|ui| ui.change_setting("proxy", "off")),
        );
        content.pack_start(&off, false, false, 0);
    }

    // Saves a setting as soon as its switch moves
    let bind = |toggle: &gtk::Switch, key: &'static str| {
        let (ui, restart) = (ui.clone(), restart.clone());
        toggle.connect_active_notify(move |toggle| {
            ui.change_setting(key, if toggle.is_active() { "on" } else { "off" });
            restart.set_visible(pages::needs_restart(&ui.store.settings()));
        });
    };

    section(&content, "BLOCKING");
    let ads = switch_row(&content, "Block ads and trackers", "", settings.adblock);
    if !host.is_empty() {
        let allowed = ui.store.site_allowed(&host);
        let site = switch_row(&content, "Block on this site", &host, !allowed);
        site.set_sensitive(settings.adblock);
        let (u, s, name) = (ui.clone(), site.clone(), host.clone());
        site.connect_active_notify(move |toggle| {
            u.store.set_site_allowed(&name, !toggle.is_active());
            u.refresh_all_blocking();
            u.sync_buttons();
            if let Some(view) = u.current() {
                view.reload();
            }
        });
        ads.connect_active_notify(move |toggle| s.set_sensitive(toggle.is_active()));
    }
    bind(&ads, "adblock");
    let row = |title: &str, hint: &str, on: bool, key: &'static str| {
        let toggle = switch_row(&content, title, hint, on);
        bind(&toggle, key);
        toggle
    };
    row(
        "Block third-party cookies",
        "",
        settings.third_party_cookies,
        "third_party_cookies",
    );
    row(
        "Clean tracking links",
        "",
        settings.clean_links,
        "clean_links",
    );
    row(
        "Hide cookie pop-ups",
        "",
        settings.cookie_popups,
        "cookie_popups",
    );

    let status = label(&ui.blocker.status(), "kev-small");
    status.set_line_wrap(true);
    status.set_max_width_chars(40);
    content.pack_start(&status, false, false, 2);
    let update = gtk::Button::with_label("Update filter lists");
    update.style_context().add_class("kev-tonal");
    let blocker = ui.blocker.clone();
    update.connect_clicked(move |_| {
        blocker.update(true);
        status.set_text(&blocker.status());
    });
    content.pack_start(&update, false, false, 0);

    section(&content, "PROTECTION");
    row(
        "Safe browsing",
        "Warns about phishing and malware",
        settings.safe_browsing,
        "safe_browsing",
    );
    // Tor mode keeps these fixed
    let locked = [
        row("HTTPS only", "", settings.https_only, "https_only"),
        row(
            "Fingerprint protection",
            "",
            settings.fingerprint_protection,
            "fingerprint_protection",
        ),
        row(
            "Standard time and language",
            "Can stop YouTube. Needs a restart",
            settings.standard_locale,
            "standard_locale",
        ),
        row(
            "Video calls (WebRTC)",
            "Can reveal your real address",
            settings.webrtc,
            "webrtc",
        ),
    ];
    for toggle in &locked {
        toggle.set_sensitive(!tor);
    }

    section(&content, "YOUR DATA");
    row(
        "Forget everything on close",
        "Needs a restart",
        settings.forget_on_close,
        "forget_on_close",
    );
    if view.uri().is_some_and(|uri| uri.starts_with("http")) {
        let site = host.clone();
        let forget = button(
            "Forget this site",
            "kev-tonal",
            Box::new(move |ui| crate::privacy::forget_site(ui, &site)),
        );
        content.pack_start(&forget, false, false, 3);
    }
    pair(
        button(
            "Clear history",
            "kev-tonal",
            Box::new(|ui| ui.change_setting("clear", "history")),
        ),
        button(
            "Clear cookies",
            "kev-tonal",
            Box::new(|ui| ui.change_setting("clear", "data")),
        ),
    );
    let all = button(
        "All settings",
        "",
        Box::new(|ui| ui.load("kev://settings#s5")),
    );
    content.pack_start(&all, false, false, 2);

    outer.show_all();
    panel.popup();
}
