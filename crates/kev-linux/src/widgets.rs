//! Small helpers for building GTK widgets.

use gtk::{gdk, gdk_pixbuf, prelude::*};
use kev_core::pages;

pub const TEXT: &str = "#e6e0e9";
pub const DIM: &str = "#cac4d0";

/// Draws one of our SVG icons at the given size in pixels.
pub fn pixbuf(name: &str, color: &str, size: i32) -> Option<gdk_pixbuf::Pixbuf> {
    let svg = pages::icon(name, color).replace(
        "width=\"24\" height=\"24\"",
        &format!("width=\"{size}\" height=\"{size}\""),
    );
    let loader = gdk_pixbuf::PixbufLoader::new();
    loader.write(svg.as_bytes()).ok()?;
    loader.close().ok()?;
    loader.pixbuf()
}

fn scale() -> i32 {
    gdk::Display::default()
        .and_then(|display| display.monitor(0))
        .map_or(1, |monitor| monitor.scale_factor())
}

/// Shows a pixbuf that was drawn `scale()` times larger, so it stays sharp.
fn show(image: &gtk::Image, pixbuf: Option<gdk_pixbuf::Pixbuf>) {
    let surface = pixbuf.and_then(|p| p.create_surface(scale(), None::<&gdk::Window>));
    image.set_from_surface(surface.as_ref());
}

pub fn image(name: &str, color: &str, size: i32) -> gtk::Image {
    let image = gtk::Image::new();
    show(&image, pixbuf(name, color, size * scale()));
    image
}

/// An image made from another picture, such as a page's favicon.
pub fn set_picture(image: &gtk::Image, picture: &gdk_pixbuf::Pixbuf, size: i32) {
    let side = size * scale();
    show(
        image,
        picture.scale_simple(side, side, gdk_pixbuf::InterpType::Bilinear),
    );
}

/// A round icon button.
pub fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.set_image(Some(&image(icon, TEXT, 20)));
    button.set_tooltip_text(Some(tooltip));
    button.style_context().add_class("kev-icon");
    button.set_valign(gtk::Align::Center);
    button.set_focus_on_click(false);
    button
}

pub fn set_icon(button: &gtk::Button, icon: &str, color: &str) {
    button.set_image(Some(&image(icon, color, 20)));
}

/// Adds or removes a CSS class.
pub fn set_class(widget: &impl IsA<gtk::Widget>, class: &str, on: bool) {
    let style = widget.style_context();
    if on {
        style.add_class(class);
    } else {
        style.remove_class(class);
    }
}

pub fn row(spacing: i32, class: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, spacing);
    row.style_context().add_class(class);
    row
}
