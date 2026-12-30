//! Saving the current page, and opening saved pages again.

use crate::{
    panels::{label, popover},
    tabs::Ui,
};
use gtk::{gio, glib, prelude::*};
use javascriptcore::ValueExt;
use webkit2gtk::{SaveMode, WebViewExt};

/// Saves the page on screen (Ctrl+S).
pub fn save(ui: &Ui) {
    let Some(view) = ui.current() else { return };
    let url = view.uri().unwrap_or_default().to_string();
    if !url.starts_with("http") {
        return;
    }
    let title = view.title().unwrap_or_default().to_string();
    let Ok((id, path)) = ui.store.new_saved_file(&url) else {
        notice(ui, "Could not create the offline folder");
        return;
    };
    let (ui, page) = (ui.clone(), view.clone());
    view.save_to_file(
        &gio::File::for_path(path),
        SaveMode::Mhtml,
        gio::Cancellable::NONE,
        move |result| {
            if let Err(error) = result {
                notice(&ui, &format!("Could not save: {error}"));
                return;
            }
            // The page text is kept too, for searching
            page.evaluate_javascript(
                "document.body ? document.body.innerText : ''",
                None,
                None,
                gio::Cancellable::NONE,
                move |value| {
                    let text = value.map(|v| v.to_str().to_string()).unwrap_or_default();
                    match ui.store.add_saved(&id, &url, &title, &text) {
                        Ok(()) => notice(&ui, "Saved for offline reading"),
                        Err(error) => notice(&ui, &format!("Could not save: {error}")),
                    }
                },
            );
        },
    );
}

/// Opens a saved copy. Returns false when there is none with this id.
pub fn open(ui: &Ui, view: &webkit2gtk::WebView, id: &str) -> bool {
    let Some(path) = ui.store.saved_file(id) else {
        return false;
    };
    let Ok(uri) = glib::filename_to_uri(path, None) else {
        return false;
    };
    view.load_uri(&uri);
    true
}

/// Opens a search result. Files go to their usual app; anything that could
/// run as a program only has its folder opened.
pub fn open_result(ui: &Ui, target: &str) {
    if target.starts_with("http") {
        // Goes through the same safety checks as any address
        ui.load(target);
        return;
    }
    let path = std::path::Path::new(target);
    let safe = [
        "txt", "md", "pdf", "png", "jpg", "jpeg", "mp3", "mp4", "mkv", "docx", "odt", "xlsx",
        "pptx", "rs", "c", "cpp", "h", "toml", "json",
    ];
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let open = match path.parent() {
        Some(folder) if !safe.contains(&ext.as_str()) => folder,
        _ => path,
    };
    if let Err(error) = std::process::Command::new("xdg-open").arg(open).spawn() {
        eprintln!("kev: cannot open {}: {error}", open.display());
    }
}

/// A small message under the menu button.
fn notice(ui: &Ui, message: &str) {
    let (panel, content) = popover(&ui.menu);
    content.pack_start(&label(message, "kev-heading"), false, false, 4);
    content.show_all();
    panel.popup();
    glib::timeout_add_seconds_local_once(2, move || panel.popdown());
}
