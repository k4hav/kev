//! Material 3 (dark) theme for the whole window.

use gtk::{gdk, glib, prelude::*};
use kev_core::store::Accent;

const STYLE: &str = "
window, .kev-tabs { background: @surface; color: @on_surface; }
.kev-tabs { padding: 8px 10px 0; }
.kev-toolbar, .kev-bookmarks, .kev-find { background: @container; color: @on_surface; }
.kev-toolbar { padding: 8px 10px; }
.kev-bookmarks { padding: 0 12px 6px; }
.kev-find { padding: 6px 10px; }

button.kev-icon, .kev-bookmarks button, .kev-tab button, popover button {
  background: transparent; background-image: none; color: @on_surface; border: none;
  box-shadow: none; text-shadow: none; outline: none; -gtk-icon-shadow: none; }
button.kev-icon { border-radius: 999px; min-width: 40px; min-height: 40px; padding: 0; }
button.kev-icon:hover { background: alpha(@on_surface, 0.08); }
button.kev-icon:active { background: alpha(@on_surface, 0.16); }
button.kev-icon:disabled { opacity: 0.35; background: transparent; }

.kev-toolbar entry, .kev-find entry { background: @container_high; color: @on_surface;
  caret-color: @primary; border: 2px solid transparent; box-shadow: none; border-radius: 999px;
  min-height: 38px; padding: 0 12px; }
.kev-toolbar entry:hover { background: shade(@container_high, 1.1); }
.kev-toolbar entry:focus, .kev-find entry:focus { border-color: @primary; background: @surface; }
.kev-toolbar entry image { margin: 0 6px; }
.kev-toolbar entry progress { border: none; border-bottom: 2px solid @primary; background: none;
  margin: 0 16px; }
selection, entry selection { background: @primary_container; color: @on_surface; }

.kev-tab { border-radius: 16px 16px 0 0; padding: 6px 6px 6px 14px; color: @on_variant; }
.kev-tab:hover { background: alpha(@on_surface, 0.08); }
.kev-tab.kev-selected { background: @container; color: @on_surface; }
.kev-tab button { border-radius: 999px; min-width: 24px; min-height: 24px; padding: 0; }
.kev-tab button:hover { background: alpha(@on_surface, 0.14); }
.kev-tabs button.kev-icon { margin: 0 6px 2px; min-width: 32px; min-height: 32px; }

.kev-bookmarks button { border-radius: 999px; padding: 4px 12px; color: @on_variant; }
.kev-bookmarks button:hover { background: alpha(@on_surface, 0.08); color: @on_surface; }

popover, popover.background { background: @container_high; color: @on_surface;
  border: 1px solid @outline; border-radius: 20px; box-shadow: none; padding: 6px; }
popover button { border-radius: 12px; padding: 9px 12px; }
popover button:hover { background: alpha(@on_surface, 0.08); }
popover separator { background: @outline; margin: 4px 8px; }
popover .kev-heading { font-size: 1.15em; font-weight: bold; }
popover .kev-dim { color: @on_variant; }
switch { background: @outline; border: none; border-radius: 999px; box-shadow: none; }
switch:checked { background: @primary; }
switch slider { background: @on_variant; border: none; border-radius: 999px; box-shadow: none;
  min-width: 22px; min-height: 22px; }
switch:checked slider { background: @on_primary; }
switch image { color: transparent; }

tooltip, tooltip.background { background: @container_high; color: @on_surface; border-radius: 10px; }
treeview.view { background: @container; color: @on_surface; }
treeview.view:selected, treeview.view:hover { background: @primary_container; color: @on_surface; }
";

thread_local! {
    static PROVIDER: gtk::CssProvider = gtk::CssProvider::new();
}

/// Loads the theme. Call it again after the accent color changes.
pub fn apply(accent: Accent) {
    let colors = format!(
        "@define-color surface #141218;\n@define-color container #211f26;\n\
         @define-color container_high #2b2930;\n@define-color on_surface #e6e0e9;\n\
         @define-color on_variant #cac4d0;\n@define-color outline #49454f;\n\
         @define-color primary {};\n@define-color on_primary {};\n\
         @define-color primary_container {};\n",
        accent.primary, accent.on_primary, accent.container
    );
    // ~/.config/kev/colors.css can redefine the colors (for example from matugen)
    let user = std::fs::read_to_string(glib::user_config_dir().join("kev/colors.css"));
    let css = format!("{colors}{}\n{STYLE}", user.unwrap_or_default());
    PROVIDER.with(|provider| {
        if let Err(error) = provider.load_from_data(css.as_bytes()) {
            eprintln!("kev: theme error: {error}");
        }
        if let Some(screen) = gdk::Screen::default() {
            gtk::StyleContext::add_provider_for_screen(
                &screen,
                provider,
                gtk::STYLE_PROVIDER_PRIORITY_USER,
            );
        }
    });
}
