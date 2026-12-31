//! Downloads: the toolbar button, its panel and opening the files.

use crate::{panels::popover, tabs::Ui, widgets::*};
use gtk::{gio, glib, pango, prelude::*};
use kev_core::store::{Download, DownloadState};
use std::{cell::Cell, path::Path, rc::Rc};
use webkit2gtk::{DownloadExt, URIRequestExt, WebContext, WebContextExt};

/// Records every download of this context, from any tab.
pub fn track(context: &WebContext, ui: &Ui) {
    let ui = ui.clone();
    context.connect_download_started(move |_, download| {
        let number: Rc<Cell<Option<u64>>> = Rc::default();
        let failed: Rc<Cell<bool>> = Rc::default();

        let (u, n) = (ui.clone(), number.clone());
        download.connect_created_destination(move |download, destination| {
            let path = glib::filename_from_uri(destination)
                .map_or_else(|_| destination.into(), |(path, _)| path);
            let url = download.request().and_then(|request| request.uri());
            let id = u.store.add_download(&url.unwrap_or_default(), &path);
            n.set(Some(id));
            u.loading.borrow_mut().push((id, download.clone()));
            show_state(&u);
        });
        let f = failed.clone();
        download.connect_failed(move |_, _| f.set(true));
        // Nothing is saved from a site on the danger lists
        crate::privacy::refuse_dangerous(&ui, download);
        let u = ui.clone();
        download.connect_finished(move |_| {
            // Refused downloads never got a number
            let Some(id) = number.take() else { return };
            u.store.finish_download(id, !failed.get());
            u.loading.borrow_mut().retain(|(other, _)| *other != id);
            show_state(&u);
        });
    });
}

/// The button moves while something is downloading.
fn show_state(ui: &Ui) {
    let busy = !ui.loading.borrow().is_empty();
    set_class(&ui.downloads, "kev-busy", busy);
}

fn find(ui: &Ui, id: &str) -> Option<Download> {
    let id: u64 = id.parse().ok()?;
    ui.store.downloads().into_iter().find(|d| d.id == id)
}

fn show(path: &Path) {
    let result = glib::filename_to_uri(path, None)
        .and_then(|uri| gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>));
    if let Err(error) = result {
        eprintln!("kev: cannot open {}: {error}", path.display());
    }
}

/// Opens a downloaded file with its usual app.
pub fn open(ui: &Ui, id: &str) {
    if let Some(download) = find(ui, id) {
        show(&download.path);
    }
}

/// Opens the folder a file was saved in.
pub fn open_folder(ui: &Ui, id: &str) {
    if let Some(folder) = find(ui, id).as_ref().and_then(|d| d.path.parent()) {
        show(folder);
    }
}

pub fn panel(ui: &Ui) {
    let (panel, content) = popover(&ui.downloads);
    let heading = gtk::Label::new(Some("Downloads"));
    heading.set_xalign(0.0);
    heading.style_context().add_class("kev-heading");
    content.pack_start(&heading, false, false, 6);

    let list = ui.store.downloads();
    if list.is_empty() {
        let none = gtk::Label::new(Some("No downloads yet."));
        none.style_context().add_class("kev-dim");
        content.pack_start(&none, false, false, 14);
    }
    for download in list.into_iter().take(5) {
        let status = match download.state {
            DownloadState::Loading => {
                let loading = ui.loading.borrow();
                let found = loading.iter().find(|(id, _)| *id == download.id);
                let part = found.map_or(0.0, |(_, d)| d.estimated_progress());
                format!("Downloading {:.0}%", part * 100.0)
            }
            DownloadState::Failed => "Failed or cancelled".into(),
            DownloadState::Done if download.path.exists() => "Click to open".into(),
            DownloadState::Done => "Moved or deleted".into(),
        };
        let ready = download.state == DownloadState::Done && download.path.exists();

        let text = gtk::Box::new(gtk::Orientation::Vertical, 0);
        for (value, class) in [(download.name(), "kev-body"), (status, "kev-dim")] {
            let label = gtk::Label::new(Some(&value));
            label.set_xalign(0.0);
            label.set_ellipsize(pango::EllipsizeMode::Middle);
            label.set_width_chars(28);
            label.set_max_width_chars(28);
            label.style_context().add_class(class);
            text.pack_start(&label, false, false, 0);
        }
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        line.pack_start(&image("file", TEXT, 18), false, false, 0);
        line.pack_start(&text, true, true, 0);
        let button = gtk::Button::new();
        button.add(&line);
        button.set_sensitive(ready);
        let menu = panel.clone();
        button.connect_clicked(move |_| {
            menu.popdown();
            show(&download.path);
        });
        content.pack_start(&button, false, false, 0);
    }

    let all = gtk::Button::with_label("Show all downloads");
    all.style_context().add_class("kev-filled");
    let (u, menu) = (ui.clone(), panel.clone());
    all.connect_clicked(move |_| {
        menu.popdown();
        u.load("kev://downloads");
    });
    content.pack_start(&all, false, false, 4);

    content.show_all();
    panel.popup();
}
