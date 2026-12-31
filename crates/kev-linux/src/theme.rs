//! Material 3 Expressive (dark) theme for the whole window.

use gtk::{gdk, glib, prelude::*};
use kev_core::store::Accent;

const STYLE: &str = "
window.kev-window, .kev-tabs { background: @surface; color: @on_surface; }
.kev-tabs { padding: 6px 10px; }

@keyframes kev-pulse { from { background: alpha(@primary, 0.12); border-radius: 20px; }
  to { background: @primary_container; border-radius: 12px; } }
button.kev-icon.kev-busy { animation: kev-pulse 700ms ease-in-out infinite alternate; }
.kev-toolbar, .kev-bookmarks, .kev-find { background: @container; color: @on_surface; }
.kev-toolbar { padding: 7px 10px; border-radius: 24px 24px 0 0; }
.kev-bookmarks { padding: 0 12px 8px; }
.kev-find { padding: 8px 10px; }

/* Shapes are round at rest and morph to a squarer shape while pressed, with a spring */
button.kev-icon, .kev-bookmarks button, .kev-tab, .kev-tab button, popover button {
  transition: all 250ms cubic-bezier(0.34, 1.56, 0.64, 1); }
button.kev-icon, .kev-bookmarks button, .kev-tab button, popover button {
  background: transparent; background-image: none; color: @on_surface; border: none;
  box-shadow: none; text-shadow: none; outline: none; -gtk-icon-shadow: none; }
button.kev-icon { border-radius: 20px; min-width: 40px; min-height: 40px; padding: 0;
  background: alpha(white, 0.06); }
button.kev-icon:hover { background: alpha(@primary, 0.18); }
button.kev-icon:active { border-radius: 12px; background: @primary_container; }
button.kev-icon:disabled { opacity: 0.35; background: transparent; }

.kev-toolbar entry, .kev-find entry { background: alpha(white, 0.07); color: @on_surface;
  caret-color: @primary; border: 2px solid transparent; box-shadow: none; border-radius: 999px;
  min-height: 38px; padding: 0 14px; transition: all 200ms ease; }
.kev-toolbar entry:hover { background: alpha(white, 0.1); }
.kev-toolbar entry:focus, .kev-find entry:focus { border-color: @primary; }
.kev-toolbar entry image { margin: 0 6px; }
.kev-toolbar entry progress { border: none; border-bottom: 3px solid @primary; background: none;
  margin: 0 18px; }
selection, entry selection { background: @primary_container; color: @on_surface; }

.kev-tab { border-radius: 999px; min-height: 28px; min-width: 16px; padding: 0 9px;
  color: @on_variant; background: alpha(white, 0.06); }
.kev-tab:hover { background: alpha(@primary, 0.18); }
.kev-tab.kev-selected { padding: 0 3px 0 11px; color: @on_surface;
  background: @primary_container; font-weight: bold; }
.kev-tab.kev-private { border: 1px dashed @primary; }
.kev-tab-text { padding-left: 7px; }
.kev-tab button { border-radius: 999px; min-width: 22px; min-height: 22px; padding: 0; }
.kev-tab button:hover { background: alpha(@on_surface, 0.14); }
.kev-tab button:active { border-radius: 8px; }
.kev-tabs button.kev-icon { margin: 0 6px; min-width: 28px; min-height: 28px; border-radius: 14px;
  background: @primary; }
.kev-tabs button.kev-icon:hover { background: alpha(@primary, 0.85); }
.kev-tabs button.kev-icon:active { border-radius: 10px; }

.kev-bookmarks button { border-radius: 999px; padding: 4px 14px; margin-right: 4px;
  color: @on_variant; background: alpha(white, 0.06); }
.kev-bookmarks button:hover { background: alpha(@primary, 0.18); color: @on_surface; }
.kev-bookmarks button:active { border-radius: 10px; background: @primary_container; }

popover, popover.background { background: @container_high; color: @on_surface;
  border: 1px solid @outline; border-radius: 28px; box-shadow: none; padding: 8px; }
popover button { border-radius: 999px; padding: 10px 14px; }
popover button:hover { background: alpha(@primary, 0.16); }
popover button:active { border-radius: 14px; background: @primary_container; }
popover image { -gtk-icon-shadow: none; }
popover button box > image:first-child { background: alpha(@primary, 0.16); border-radius: 999px;
  padding: 6px; }
popover button.kev-filled { background: @primary; color: @on_primary; font-weight: bold; }
popover separator { background: @outline; margin: 4px 12px; }
popover .kev-heading { font-size: 1.25em; font-weight: bold; }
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
        "@define-color surface #08090c;\n@define-color container #15161d;\n\
         @define-color container_high #1d1e27;\n@define-color on_surface #ececf1;\n\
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
