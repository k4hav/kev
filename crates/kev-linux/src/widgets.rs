//! Small helpers for building GTK widgets.

use gtk::prelude::*;

/// A round icon button.
pub fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(Some(icon), gtk::IconSize::Button);
    button.set_tooltip_text(Some(tooltip));
    button.style_context().add_class("kev-icon");
    button.set_valign(gtk::Align::Center);
    button.set_focus_on_click(false);
    button
}

pub fn set_icon(button: &gtk::Button, icon: &str) {
    button.set_image(Some(&gtk::Image::from_icon_name(
        Some(icon),
        gtk::IconSize::Button,
    )));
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
