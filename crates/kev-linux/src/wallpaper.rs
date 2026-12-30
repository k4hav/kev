//! Choosing your own picture for the new tab page.

use crate::tabs::Ui;
use gtk::{gdk_pixbuf::Pixbuf, prelude::*};

/// Larger pictures are scaled down, which saves a lot of memory.
const MAX: (i32, i32) = (2560, 1600);

/// Asks for a picture and keeps a copy of it. `done` runs after a new one is set.
pub fn choose(ui: &Ui, done: impl FnOnce() + 'static) {
    let dialog = gtk::FileChooserNative::new(
        Some("Choose a wallpaper"),
        Some(&ui.window),
        gtk::FileChooserAction::Open,
        Some("Use picture"),
        Some("Cancel"),
    );
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Pictures"));
    filter.add_pixbuf_formats();
    dialog.add_filter(filter);
    if dialog.run() != gtk::ResponseType::Accept {
        return;
    }
    let Some(source) = dialog.filename() else {
        return;
    };
    let picture = match Pixbuf::file_info(&source) {
        Some((_, width, height)) if width > MAX.0 || height > MAX.1 => {
            Pixbuf::from_file_at_scale(&source, MAX.0, MAX.1, true)
        }
        _ => Pixbuf::from_file(&source),
    };
    let target = ui.store.wallpaper();
    let _ = std::fs::create_dir_all(ui.store.data_dir());
    let saved = picture.and_then(|picture| picture.savev(&target, "jpeg", &[("quality", "88")]));
    match saved {
        Ok(()) => {
            ui.store.set("background", "picture");
            done();
        }
        Err(error) => eprintln!("kev: cannot use that picture: {error}"),
    }
}
