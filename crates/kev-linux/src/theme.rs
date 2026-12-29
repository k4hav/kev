//! Material 3 style theme for the toolbar and tabs.

use gtk::{gdk, glib, prelude::*};

const COLORS: &str = "
@define-color surface #141218;
@define-color container #2b2930;
@define-color on_surface #e6e0e9;
@define-color primary #d0bcff;
@define-color primary_container #4f378b;
";

const STYLE: &str = "
window, .kev-toolbar, notebook header { background: @surface; color: @on_surface; }
.kev-toolbar { padding: 6px 8px; }
.kev-toolbar button { background: @container; color: @on_surface; border: none;
  box-shadow: none; border-radius: 999px; min-width: 36px; min-height: 36px; padding: 0; }
.kev-toolbar button:hover { background: @primary_container; }
.kev-toolbar button:disabled { opacity: 0.4; }
.kev-toolbar entry { background: @container; color: @on_surface; caret-color: @primary;
  border: 2px solid transparent; box-shadow: none; border-radius: 999px;
  min-height: 34px; padding: 0 16px; }
.kev-toolbar entry:focus { border-color: @primary; }
notebook, notebook header { border: none; box-shadow: none; }
notebook header { padding: 0 6px 6px; }
notebook header tab { background: transparent; color: @on_surface; border: none;
  box-shadow: none; border-radius: 999px; margin: 0 2px; padding: 2px 6px 2px 14px; }
notebook header tab:checked { background: @primary_container; }
notebook header tab button { border: none; box-shadow: none; background: transparent;
  border-radius: 999px; padding: 2px; min-width: 20px; min-height: 20px; }
";

pub fn apply() {
    // ~/.config/kev/colors.css can redefine the colors (for example from matugen)
    let user = std::fs::read_to_string(glib::user_config_dir().join("kev/colors.css"));
    let css = format!("{COLORS}{}\n{STYLE}", user.unwrap_or_default());
    let provider = gtk::CssProvider::new();
    if let Err(error) = provider.load_from_data(css.as_bytes()) {
        eprintln!("kev: theme error: {error}");
    }
    if let Some(screen) = gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
