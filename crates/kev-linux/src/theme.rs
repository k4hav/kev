//! Dark theme for the whole window: graphite surfaces, hairline borders, one accent.

use gtk::{gdk, glib, prelude::*};
use kev_core::store::Accent;

const STYLE: &str = "
window.kev-window, .kev-tabs { background: @surface; color: @on_surface; }
.kev-tabs { padding: 7px 10px; }

@keyframes kev-pulse { from { background: alpha(@primary, 0.08); }
  to { background: alpha(@primary, 0.26); } }
button.kev-icon.kev-busy { animation: kev-pulse 700ms ease-in-out infinite alternate; }
.kev-toolbar, .kev-bookmarks, .kev-find { background: @container; color: @on_surface; }
.kev-toolbar { padding: 6px 8px; border-top: 1px solid @line; }
.kev-bookmarks { padding: 0 10px 5px; border-bottom: 1px solid @line; }
.kev-find { padding: 7px 10px; border-top: 1px solid @line; }

button.kev-icon, .kev-bookmarks button, .kev-tab, .kev-tab button, popover button {
  transition: all 180ms ease; }
button.kev-icon, .kev-bookmarks button, .kev-tab button, popover button {
  background: transparent; background-image: none; color: @on_surface; border: 1px solid transparent;
  box-shadow: none; text-shadow: none; outline: none; -gtk-icon-shadow: none; }
button.kev-icon { border-radius: 10px; min-width: 32px; min-height: 32px; padding: 0; }
button.kev-icon:hover { background: alpha(white, 0.08); }
button.kev-icon:active { background: alpha(white, 0.14); }
button.kev-icon:disabled { opacity: 0.3; background: transparent; }
button.kev-icon.kev-tor { padding: 0 10px; color: @primary; font-weight: bold;
  border-color: alpha(@primary, 0.45); background: alpha(@primary, 0.12); }

.kev-toolbar entry, .kev-find entry { background: alpha(black, 0.3); color: @on_surface;
  caret-color: @primary; border: 1px solid @line; box-shadow: none; border-radius: 999px;
  min-height: 34px; padding: 0 12px; transition: all 180ms ease; }
.kev-toolbar entry:hover { border-color: alpha(white, 0.16); }
.kev-toolbar entry:focus, .kev-find entry:focus { border-color: alpha(@primary, 0.8);
  box-shadow: 0 0 0 2px alpha(@primary, 0.22); }
.kev-toolbar entry image { margin: 0 6px; }
.kev-toolbar entry progress { border: none; border-bottom: 2px solid @primary; background: none;
  margin: 0 18px; }
selection, entry selection { background: alpha(@primary, 0.35); color: @on_surface; }

.kev-tab { border-radius: 999px; min-height: 28px; min-width: 16px; padding: 0 9px;
  color: @on_variant; border: 1px solid transparent; }
.kev-tab:hover { background: alpha(white, 0.07); }
.kev-tab.kev-selected { padding: 0 3px 0 11px; color: @on_surface; background: @container_high;
  border-color: alpha(white, 0.11); box-shadow: 0 1px 4px alpha(black, 0.5); }
.kev-tab.kev-private { border: 1px dashed alpha(@primary, 0.8); }
.kev-tab-text { padding-left: 7px; }
.kev-tab button { border-radius: 999px; min-width: 22px; min-height: 22px; padding: 0; }
.kev-tab button:hover { background: alpha(white, 0.12); }
.kev-tabs button.kev-icon { margin: 0 6px; min-width: 28px; min-height: 28px; border-radius: 999px; }

.kev-bookmarks button { border-radius: 8px; padding: 2px 9px; margin-right: 2px; color: @on_variant; }
.kev-bookmarks button:hover { background: alpha(white, 0.07); color: @on_surface; }
.kev-bookmarks button:active { background: alpha(white, 0.13); }

popover, popover.background { background: @container_high; color: @on_surface;
  border: 1px solid alpha(white, 0.11); border-radius: 16px;
  box-shadow: 0 12px 32px alpha(black, 0.55); padding: 6px; }
popover button { border-radius: 10px; padding: 7px 10px; }
popover button:hover { background: alpha(white, 0.08); }
popover button:active { background: alpha(white, 0.14); }
popover image { -gtk-icon-shadow: none; }
popover button.kev-tonal { background: alpha(white, 0.05); border-color: @line; }
popover button.kev-tonal:hover { background: alpha(white, 0.1); }
popover button.kev-filled { background: @primary; color: @on_primary; font-weight: bold; }
popover button.kev-filled:hover { background: alpha(@primary, 0.88); }
popover separator { background: @line; margin: 4px 8px; }
popover .kev-heading { font-size: 1.2em; font-weight: bold; }
popover .kev-dim, popover .kev-small { color: @on_variant; }
popover .kev-small { font-size: 0.86em; }
popover .kev-section { color: @on_variant; font-size: 0.75em; font-weight: bold;
  letter-spacing: 1px; margin: 12px 6px 3px; }
popover .kev-line { padding: 4px 6px; }
switch { background: alpha(white, 0.13); border: none; border-radius: 999px; box-shadow: none; }
switch:checked { background: @primary; }
switch:disabled { opacity: 0.45; }
switch slider { background: white; border: none; border-radius: 999px; box-shadow: none;
  min-width: 20px; min-height: 20px; }
switch:checked slider { background: @on_primary; }
switch image { color: transparent; }

tooltip, tooltip.background { background: @container_high; color: @on_surface; border-radius: 8px; }
dialog, messagedialog, dialog .dialog-action-box, dialog box { background: @container_high;
  color: @on_surface; }
dialog button, messagedialog button { background: alpha(white, 0.06); background-image: none; color: @on_surface;
  border: 1px solid @line; border-radius: 10px; box-shadow: none; text-shadow: none;
  -gtk-icon-shadow: none; margin: 6px; padding: 7px 14px; }
dialog button:hover, messagedialog button:hover { background: alpha(white, 0.12); }
dialog button:focus, messagedialog button:focus { border-color: @primary; }
dialog entry { background: alpha(black, 0.3); color: @on_surface; caret-color: @primary;
  border: 1px solid @line; border-radius: 10px; box-shadow: none; min-height: 34px; }
dialog image, messagedialog image { -gtk-icon-shadow: none; color: @primary; }
treeview.view { background: @container; color: @on_surface; }
treeview.view:selected, treeview.view:hover { background: @primary_container; color: @on_surface; }
";

thread_local! {
    static PROVIDER: gtk::CssProvider = gtk::CssProvider::new();
}

/// Loads the theme. Call it again after the accent color changes.
pub fn apply(accent: Accent) {
    let colors = format!(
        "@define-color surface #0a0b0e;\n@define-color container #141519;\n\
         @define-color container_high #1e1f26;\n@define-color on_surface #ececf1;\n\
         @define-color on_variant #a9a9b8;\n@define-color outline #2e303b;\n\
         @define-color line rgba(255,255,255,0.09);\n\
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
