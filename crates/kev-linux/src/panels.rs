//! Toolbar actions: address bar, bookmarks, ad blocker panel and menu.

use crate::{pages, store, tabs::Ui};
use gtk::{glib, pango, prelude::*};
use webkit2gtk::WebViewExt;

pub fn connect(ui: &Ui) {
    let u = ui.clone();
    ui.back.connect_clicked(move |_| {
        if let Some(view) = u.current() {
            view.go_back();
        }
    });
    let u = ui.clone();
    ui.forward.connect_clicked(move |_| {
        if let Some(view) = u.current() {
            view.go_forward();
        }
    });
    let u = ui.clone();
    ui.reload.connect_clicked(move |_| {
        if let Some(view) = u.current() {
            if view.is_loading() {
                view.stop_loading();
            } else {
                view.reload();
            }
        }
    });
    let u = ui.clone();
    ui.home.connect_clicked(move |_| u.load(pages::NEW_TAB));

    address_bar(ui);

    let u = ui.clone();
    ui.star.connect_clicked(move |_| {
        let Some(view) = u.current() else { return };
        let uri = view.uri().unwrap_or_default();
        if uri.starts_with("http") {
            store::toggle_bookmark(&uri, &view.title().unwrap_or_default());
            show_bookmarks(&u);
            u.sync_buttons();
        }
    });
    show_bookmarks(ui);

    let u = ui.clone();
    ui.shield.connect_clicked(move |_| shield_panel(&u));
    let u = ui.clone();
    ui.menu.connect_clicked(move |_| menu_panel(&u));
}

/// Enter opens the address; typing suggests pages from bookmarks and history.
fn address_bar(ui: &Ui) {
    let u = ui.clone();
    ui.address.connect_activate(move |entry| {
        u.load(&kev_core::normalize_url(Some(&entry.text())));
    });

    let model = gtk::ListStore::new(&[glib::Type::STRING, glib::Type::STRING]);
    let completion = gtk::EntryCompletion::new();
    completion.set_model(Some(&model));
    completion.set_minimum_key_length(2);
    completion.set_inline_selection(false);
    let cell = gtk::CellRendererText::new();
    cell.set_ellipsize(pango::EllipsizeMode::End);
    completion.pack_start(&cell, true);
    completion.add_attribute(&cell, "text", 1);
    completion.set_match_func(|completion, typed, row| {
        let Some(model) = completion.model() else {
            return false;
        };
        let text: String = model.value(row, 1).get().unwrap_or_default();
        text.to_lowercase().contains(&typed.to_lowercase())
    });
    let u = ui.clone();
    completion.connect_match_selected(move |_, model, row| {
        let url: String = model.value(row, 0).get().unwrap_or_default();
        u.load(&url);
        glib::Propagation::Stop
    });
    ui.address.set_completion(Some(&completion));

    // Refill the suggestions each time the address bar gets the cursor
    ui.address.connect_focus_in_event(move |_, _| {
        model.clear();
        let mut seen = std::collections::HashSet::new();
        for page in store::bookmarks().into_iter().chain(store::history()) {
            if seen.insert(page.url.clone()) {
                let text = format!("{}  —  {}", page.title, page.url);
                model.insert_with_values(None, &[(0, &page.url), (1, &text)]);
            }
        }
        glib::Propagation::Proceed
    });
}

fn show_bookmarks(ui: &Ui) {
    for child in ui.bookmarks.children() {
        ui.bookmarks.remove(&child);
    }
    let saved = store::bookmarks();
    for page in saved.iter().take(10) {
        let name = if page.title.is_empty() {
            &page.url
        } else {
            &page.title
        };
        let label = gtk::Label::new(Some(name));
        label.set_ellipsize(pango::EllipsizeMode::End);
        label.set_max_width_chars(18);
        let button = gtk::Button::new();
        button.add(&label);
        button.set_tooltip_text(Some(&page.url));
        button.set_focus_on_click(false);
        let (u, url) = (ui.clone(), page.url.clone());
        button.connect_clicked(move |_| u.load(&url));
        ui.bookmarks.pack_start(&button, false, false, 0);
    }
    ui.bookmarks.show_all();
    ui.bookmarks.set_visible(!saved.is_empty());
}

fn popover(anchor: &gtk::Button) -> (gtk::Popover, gtk::Box) {
    let popover = gtk::Popover::new(Some(anchor));
    popover.set_position(gtk::PositionType::Bottom);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    content.set_border_width(8);
    popover.add(&content);
    // Popovers are created on each click, so free them when they close
    popover.connect_closed(|popover| {
        let popover = popover.clone();
        // SAFETY: the popover is closed and no other code keeps it.
        glib::idle_add_local_once(move || unsafe { popover.destroy() });
    });
    (popover, content)
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.style_context().add_class(class);
    label
}

fn switch_row(text: &str, active: bool) -> (gtk::Box, gtk::Switch) {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    let toggle = gtk::Switch::new();
    toggle.set_active(active);
    toggle.set_valign(gtk::Align::Center);
    line.pack_start(&label(text, "kev-body"), true, true, 0);
    line.pack_end(&toggle, false, false, 0);
    (line, toggle)
}

/// The shield button: turn blocking off for one site or everywhere.
fn shield_panel(ui: &Ui) {
    let Some(view) = ui.current() else { return };
    let host = store::host_of(&view.uri().unwrap_or_default()).to_string();
    let (panel, content) = popover(&ui.shield);

    let name = if host.is_empty() { "Ad blocker" } else { &host };
    content.pack_start(&label(name, "kev-heading"), false, false, 0);
    let (all_line, all) = switch_row("Block ads and trackers", store::blocker_on());
    let (site_line, site) = switch_row("Block on this site", !store::site_allowed(&host));
    if !host.is_empty() {
        site.set_sensitive(store::blocker_on());
        content.pack_start(&site_line, false, false, 0);
    }
    content.pack_start(&all_line, false, false, 0);
    let status = label(&ui.blocker.status(), "kev-dim");
    content.pack_start(&status, false, false, 0);
    let update = gtk::Button::with_label("Update filter lists");
    content.pack_start(&update, false, false, 0);

    let (u, v) = (ui.clone(), view.clone());
    let changed = move || {
        u.refresh_all_blocking();
        u.sync_buttons();
        v.reload();
    };
    let (site_switch, reload, site_host) = (site.clone(), changed.clone(), host.clone());
    all.connect_active_notify(move |toggle| {
        store::set_blocker_on(toggle.is_active());
        site_switch.set_sensitive(toggle.is_active() && !site_host.is_empty());
        reload();
    });
    site.connect_active_notify(move |toggle| {
        store::set_site_allowed(&host, !toggle.is_active());
        changed();
    });
    let blocker = ui.blocker.clone();
    update.connect_clicked(move |_| {
        blocker.update(true);
        status.set_text(&blocker.status());
    });

    content.show_all();
    panel.popup();
}

fn menu_panel(ui: &Ui) {
    let (panel, content) = popover(&ui.menu);
    let item = |text: &str, action: fn(&Ui)| {
        let button = gtk::Button::new();
        button.add(&label(text, "kev-body"));
        let (u, menu) = (ui.clone(), panel.clone());
        button.connect_clicked(move |_| {
            menu.popdown();
            action(&u);
        });
        content.pack_start(&button, false, false, 0);
    };
    item("New tab    Ctrl+T", Ui::new_tab);
    item("Reopen closed tab    Ctrl+Shift+T", Ui::reopen_tab);
    item("History    Ctrl+H", |u| u.load(pages::HISTORY));
    item("Find in page    Ctrl+F", Ui::show_find);
    item("Zoom in    Ctrl++", |u| u.zoom(0.1));
    item("Zoom out    Ctrl+-", |u| u.zoom(-0.1));
    item("Actual size    Ctrl+0", Ui::reset_zoom);
    item("Clear history", |u| {
        store::clear_history();
        u.load(pages::HISTORY);
    });
    content.show_all();
    panel.popup();
}
