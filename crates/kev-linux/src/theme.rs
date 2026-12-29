//! Material 3 (dark) theme for the whole window.

use gtk::{gdk, glib, prelude::*};

const COLORS: &str = "
@define-color surface #141218;
@define-color container #211f26;
@define-color container_high #2b2930;
@define-color on_surface #e6e0e9;
@define-color on_variant #cac4d0;
@define-color outline #49454f;
@define-color primary #d0bcff;
@define-color on_primary #381e72;
@define-color primary_container #4f378b;
";

const STYLE: &str = "
window, .kev-tabs { background: @surface; color: @on_surface; }
.kev-tabs { padding: 8px 8px 0; }
.kev-toolbar, .kev-bookmarks, .kev-find { background: @container_high; color: @on_surface; }
.kev-toolbar { padding: 6px 10px; }
.kev-bookmarks { padding: 0 10px 6px; }
.kev-find { padding: 0 10px 8px; }

button.kev-icon, .kev-bookmarks button, .kev-tab button, popover button {
  background: transparent; background-image: none; color: @on_surface; border: none;
  box-shadow: none; text-shadow: none; -gtk-icon-shadow: none; }
button.kev-icon { border-radius: 999px; min-width: 36px; min-height: 36px; padding: 0; }
button.kev-icon:hover { background: alpha(@on_surface, 0.08); }
button.kev-icon:active { background: alpha(@on_surface, 0.14); }
button.kev-icon:disabled { color: alpha(@on_surface, 0.3); background: transparent; }
button.kev-active, button.kev-active:disabled { color: @primary; }

.kev-toolbar entry, .kev-find entry { background: @surface; color: @on_surface; caret-color: @primary;
  border: 2px solid transparent; box-shadow: none; border-radius: 999px;
  min-height: 34px; padding: 0 14px; }
.kev-toolbar entry:focus, .kev-find entry:focus { border-color: @primary; }
.kev-toolbar entry progress { border: none; border-bottom: 2px solid @primary; background: none; }
selection, entry selection { background: @primary_container; color: @on_surface; }

.kev-tab { border-radius: 14px 14px 0 0; padding: 3px 6px 3px 14px; color: @on_variant; }
.kev-tab:hover { background: alpha(@on_surface, 0.08); }
.kev-tab.kev-selected { background: @container_high; color: @on_surface; }
.kev-tab button { border-radius: 999px; min-width: 24px; min-height: 24px; padding: 0; color: @on_variant; }
.kev-tab button:hover { background: alpha(@on_surface, 0.12); }
.kev-tabs button.kev-icon { margin: 0 4px 2px; min-width: 30px; min-height: 30px; }

.kev-bookmarks button { border-radius: 999px; padding: 3px 12px; color: @on_variant; }
.kev-bookmarks button:hover { background: alpha(@on_surface, 0.08); color: @on_surface; }

popover, popover.background { background: @container; color: @on_surface;
  border: 1px solid @outline; border-radius: 20px; box-shadow: none; padding: 8px; }
popover button { border-radius: 12px; padding: 8px 14px; }
popover button:hover { background: alpha(@on_surface, 0.08); }
popover .kev-heading { font-size: 1.15em; font-weight: bold; }
popover .kev-dim { color: @on_variant; }
switch { background: @outline; border: none; border-radius: 999px; box-shadow: none; }
switch:checked { background: @primary; }
switch slider { background: @on_variant; border: none; border-radius: 999px; box-shadow: none;
  min-width: 22px; min-height: 22px; }
switch:checked slider { background: @on_primary; }
switch image { color: transparent; }

tooltip, tooltip.background { background: @container_high; color: @on_surface; border-radius: 10px; }
treeview.view, entry completion, .entry-completion { background: @container; color: @on_surface; }
treeview.view:selected, treeview.view:hover { background: @primary_container; color: @on_surface; }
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
            gtk::STYLE_PROVIDER_PRIORITY_USER,
        );
    }
}
