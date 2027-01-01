//! The bookmarks bar and its right-click menu.

use crate::{panels::*, tabs::Ui, widgets::*};
use gtk::{gdk, glib, pango, prelude::*};
use kev_core::store::Page;
use webkit2gtk::FaviconDatabaseExt;

/// Rebuilds the bar from the saved bookmarks.
pub fn fill(ui: &Ui) {
    for child in ui.bookmarks.children() {
        ui.bookmarks.remove(&child);
    }
    let saved = ui.store.bookmarks();
    for page in saved.iter().take(10) {
        ui.bookmarks.pack_start(&entry(ui, page), false, false, 0);
    }
    ui.bookmarks.show_all();
    let wanted = ui.store.settings().bookmarks_bar && !saved.is_empty();
    ui.bookmarks.set_visible(wanted);
}

/// Redraws the bar when the icon of a bookmarked page arrives.
pub fn watch(ui: &Ui) {
    let Some(database) = ui.favicons() else {
        return;
    };
    let ui = ui.clone();
    database.connect_favicon_changed(move |_, url, _| {
        if ui.store.is_bookmarked(url) {
            fill(&ui);
        }
    });
}

fn entry(ui: &Ui, page: &Page) -> gtk::Button {
    let icon = image("globe", DIM, 14);
    if let Some(database) = ui.favicons() {
        let icon = icon.clone();
        database.favicon(&page.url, gtk::gio::Cancellable::NONE, move |found| {
            let picture = found
                .ok()
                .and_then(|surface| gtk::cairo::ImageSurface::try_from(surface).ok())
                .and_then(|s| gdk::pixbuf_get_from_surface(&s, 0, 0, s.width(), s.height()));
            if let Some(picture) = picture {
                set_picture(&icon, &picture, 14);
            }
        });
    }
    let name = if page.title.is_empty() {
        &page.url
    } else {
        &page.title
    };
    let text = gtk::Label::new(Some(name));
    text.set_ellipsize(pango::EllipsizeMode::End);
    text.set_max_width_chars(18);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    line.pack_start(&icon, false, false, 0);
    line.pack_start(&text, false, false, 0);
    let button = gtk::Button::new();
    button.add(&line);
    button.set_tooltip_text(Some(&page.url));
    button.set_focus_on_click(false);

    let (u, url) = (ui.clone(), page.url.clone());
    button.connect_clicked(move |_| u.load(&url));
    let (u, p) = (ui.clone(), page.clone());
    button.connect_button_press_event(move |button, event| match event.button() {
        2 => {
            u.open(&p.url, false);
            glib::Propagation::Stop
        }
        3 => {
            menu(&u, button, &p);
            glib::Propagation::Stop
        }
        _ => glib::Propagation::Proceed,
    });
    button
}

fn menu(ui: &Ui, anchor: &gtk::Button, page: &Page) {
    let (panel, content) = popover(anchor);
    // The tooltip would cover the first item
    anchor.set_has_tooltip(false);
    let shown = anchor.clone();
    panel.connect_closed(move |_| shown.set_has_tooltip(true));
    let item = |icon: &str, text: &str, action: fn(&Ui, &Page)| {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        line.pack_start(&image(icon, DIM, 16), false, false, 0);
        line.pack_start(&label(text, "kev-body"), true, true, 0);
        let button = gtk::Button::new();
        button.add(&line);
        let (ui, page, panel) = (ui.clone(), page.clone(), panel.clone());
        button.connect_clicked(move |_| {
            panel.popdown();
            // The action may rebuild the bar, which this menu hangs from
            let (ui, page) = (ui.clone(), page.clone());
            glib::idle_add_local_once(move || action(&ui, &page));
        });
        content.pack_start(&button, false, false, 0);
    };
    let line = || {
        let separator = gtk::Separator::new(gtk::Orientation::Horizontal);
        content.pack_start(&separator, false, false, 0);
    };
    item("forward", "Open", |ui, page| ui.load(&page.url));
    item("add", "Open in new tab", |ui, page| {
        ui.open(&page.url, true)
    });
    item("lock", "Open in private tab", |ui, page| {
        ui.new_private_tab();
        ui.load(&page.url);
    });
    item("link", "Copy link", |_, page| {
        gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_text(&page.url);
    });
    line();
    item("file", "Rename", rename);
    item("back", "Move left", |ui, page| {
        ui.store.move_bookmark(&page.url, -1);
        fill(ui);
    });
    item("forward", "Move right", |ui, page| {
        ui.store.move_bookmark(&page.url, 1);
        fill(ui);
    });
    item("trash", "Remove", |ui, page| {
        ui.store.remove_bookmark(&page.url);
        fill(ui);
        ui.sync_buttons();
    });
    line();
    item("close", "Hide bookmarks bar", |ui, _| {
        ui.store.set("bookmarks_bar", "off");
        fill(ui);
    });
    content.show_all();
    panel.popup();
}

fn rename(ui: &Ui, page: &Page) {
    let dialog = gtk::Dialog::with_buttons(
        Some("Rename bookmark"),
        Some(&ui.window),
        gtk::DialogFlags::MODAL,
        &[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Save", gtk::ResponseType::Accept),
        ],
    );
    let entry = gtk::Entry::new();
    entry.set_text(&page.title);
    entry.set_width_chars(36);
    let shown = dialog.clone();
    entry.connect_activate(move |_| shown.response(gtk::ResponseType::Accept));
    let content = dialog.content_area();
    content.set_border_width(12);
    content.add(&entry);
    let (ui, url) = (ui.clone(), page.url.clone());
    dialog.connect_response(move |dialog, answer| {
        if answer == gtk::ResponseType::Accept {
            ui.store.rename_bookmark(&url, entry.text().trim());
            fill(&ui);
        }
        let dialog = dialog.clone();
        // SAFETY: nothing uses the dialog after this.
        glib::idle_add_local_once(move || unsafe { dialog.destroy() });
    });
    dialog.show_all();
}
