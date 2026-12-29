//! Linux (WebKitGTK) code.
#![cfg(target_os = "linux")]

mod adblock;
mod theme;

use gtk::{gdk, gio, glib, pango, prelude::*};
use tao::{platform::unix::WindowExtUnix, window::Window};
use webkit2gtk::{URISchemeRequestExt, WebContextExt, WebViewExt};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

const NEW_TAB: &str = "kev://home";
const NEW_TAB_HTML: &str = include_str!("home.html");

/// The widgets shared by all tabs.
#[derive(Clone)]
struct Ui {
    tabs: gtk::Notebook,
    toolbar: gtk::Box,
    back: gtk::Button,
    forward: gtk::Button,
    reload: gtk::Button,
    address: gtk::Entry,
}

impl Ui {
    /// The webview of the tab that is on screen.
    fn current(&self) -> Option<webkit2gtk::WebView> {
        let page = self.tabs.nth_page(self.tabs.current_page())?;
        view_in(&page)
    }

    /// Shows the given tab's address and history state in the toolbar.
    fn sync(&self, view: &webkit2gtk::WebView) {
        let uri = view.uri().unwrap_or_default();
        self.address.set_text(if uri == NEW_TAB { "" } else { &uri });
        self.back.set_sensitive(view.can_go_back());
        self.forward.set_sensitive(view.can_go_forward());
    }

    /// Adds a tab for a webview that already sits inside `page`.
    fn add_tab(&self, page: &gtk::Box, view: &webkit2gtk::WebView) {
        let title = gtk::Label::new(Some("New tab"));
        title.set_ellipsize(pango::EllipsizeMode::End);
        title.set_width_chars(18);
        title.set_max_width_chars(18);
        let close = gtk::Button::from_icon_name(Some("window-close-symbolic"), gtk::IconSize::Menu);
        close.set_relief(gtk::ReliefStyle::None);
        close.set_tooltip_text(Some("Close tab (Ctrl+W)"));
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        header.pack_start(&title, true, true, 0);
        header.pack_start(&close, false, false, 0);
        header.show_all();

        let (ui, closing) = (self.clone(), page.clone());
        close.connect_clicked(move |_| ui.close_tab(&closing));

        view.connect_title_notify(move |view| {
            let text = view.title().unwrap_or_default();
            title.set_text(if text.is_empty() { "New tab" } else { &text });
        });

        let ui = self.clone();
        view.connect_uri_notify(move |view| {
            if ui.current().as_ref() == Some(view) {
                ui.sync(view);
            }
        });
        let ui = self.clone();
        view.connect_load_changed(move |view, _| {
            if ui.current().as_ref() == Some(view) {
                ui.back.set_sensitive(view.can_go_back());
                ui.forward.set_sensitive(view.can_go_forward());
            }
        });

        // Links that ask for a new window open in a new tab
        let ui = self.clone();
        view.connect_create(move |parent, _| {
            // A related view shares the parent's settings and context
            let child = webkit2gtk::WebView::builder().related_view(parent).build();
            let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
            page.pack_start(&child, true, true, 0);
            ui.add_tab(&page, &child);
            Some(child.upcast())
        });

        // Hide the toolbar and tab bar while a video is fullscreen
        let ui = self.clone();
        view.connect_enter_fullscreen(move |_| {
            ui.toolbar.hide();
            ui.tabs.set_show_tabs(false);
            false
        });
        let ui = self.clone();
        view.connect_leave_fullscreen(move |_| {
            ui.toolbar.show();
            ui.tabs.set_show_tabs(true);
            false
        });

        page.show_all();
        let index = self.tabs.append_page(page, Some(&header));
        self.tabs.set_tab_reorderable(page, true);
        self.tabs.set_current_page(Some(index));
        // The page may have started loading before the signals were connected
        self.sync(view);
    }

    /// Opens an empty tab and puts the cursor in the address bar.
    fn new_tab(&self) {
        let Some(current) = self.current() else { return };
        let mut builder = webkit2gtk::WebView::builder();
        if let Some(context) = current.context() {
            builder = builder.web_context(&context);
        }
        if let Some(manager) = current.user_content_manager() {
            builder = builder.user_content_manager(&manager);
        }
        let view = builder.build();
        if let Some(settings) = WebViewExt::settings(&current) {
            WebViewExt::set_settings(&view, &settings);
        }
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.pack_start(&view, true, true, 0);
        self.add_tab(&page, &view);
        view.load_uri(NEW_TAB);
        self.address.grab_focus();
    }

    /// Closes a tab. Closing the last one closes the window.
    fn close_tab(&self, page: &gtk::Box) {
        if self.tabs.n_pages() == 1 {
            if let Some(window) = self.tabs.toplevel().and_then(|w| w.downcast::<gtk::Window>().ok()) {
                window.close();
            }
            return;
        }
        let view = view_in(page.upcast_ref());
        self.tabs.remove_page(self.tabs.page_num(page));
        if let Some(view) = view {
            // SAFETY: the tab is gone and nothing uses this widget again.
            // Destroying it frees the page's web process.
            unsafe { view.destroy() };
        }
    }
}

fn view_in(page: &gtk::Widget) -> Option<webkit2gtk::WebView> {
    let page = page.downcast_ref::<gtk::Box>()?;
    page.children().into_iter().find_map(|child| child.downcast().ok())
}

/// Builds the toolbar, the tab bar and the first tab inside the GTK box.
pub fn attach(builder: WebViewBuilder, window: &Window) -> Result<WebView, Box<dyn std::error::Error>> {
    let vbox = window.default_vbox().ok_or("GTK box not found")?;

    // Native GTK widgets: lighter than an HTML toolbar, and web pages cannot touch them
    theme::apply();
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    toolbar.style_context().add_class("kev-toolbar");
    let back = button("go-previous-symbolic", "Back (Alt+Left)");
    let forward = button("go-next-symbolic", "Forward (Alt+Right)");
    let reload = button("view-refresh-symbolic", "Reload (Ctrl+R)");
    let add = button("list-add-symbolic", "New tab (Ctrl+T)");
    let address = gtk::Entry::new();
    address.set_placeholder_text(Some("Search or enter address"));
    toolbar.pack_start(&back, false, false, 0);
    toolbar.pack_start(&forward, false, false, 0);
    toolbar.pack_start(&reload, false, false, 0);
    toolbar.pack_start(&address, true, true, 0);
    toolbar.pack_start(&add, false, false, 0);

    let tabs = gtk::Notebook::new();
    tabs.set_scrollable(true);
    tabs.set_show_border(false);

    vbox.pack_start(&toolbar, false, false, 0);
    vbox.pack_start(&tabs, true, true, 0);
    toolbar.show_all();
    tabs.show();

    let ui = Ui { tabs, toolbar, back, forward, reload, address };

    let first_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let webview = builder.build_gtk(&first_page)?;
    let first = webview.webview();
    // Serve the built-in new tab page
    if let Some(context) = first.context() {
        context.register_uri_scheme("kev", |request| {
            let bytes = glib::Bytes::from_static(NEW_TAB_HTML.as_bytes());
            let stream = gio::MemoryInputStream::from_bytes(&bytes);
            request.finish(&stream, NEW_TAB_HTML.len() as i64, Some("text/html"));
        });
    }
    if let Some(manager) = first.user_content_manager() {
        adblock::enable(manager);
    }
    // No URL given on the command line: start on the new tab page
    if std::env::args().nth(1).is_none() {
        first.load_uri(NEW_TAB);
    }
    ui.add_tab(&first_page, &first);

    let u = ui.clone();
    ui.back.connect_clicked(move |_| {
        if let Some(view) = u.current() {
            view.go_back();
        }
    });
    let u = ui.clone();
    ui.forward.connect_clicked(move |_| {
        if let Some(view) = u.current() {
            view.go_forward();
        }
    });
    let u = ui.clone();
    ui.reload.connect_clicked(move |_| {
        if let Some(view) = u.current() {
            view.reload();
        }
    });
    let u = ui.clone();
    add.connect_clicked(move |_| u.new_tab());

    let u = ui.clone();
    ui.address.connect_activate(move |entry| {
        if let Some(view) = u.current() {
            view.load_uri(&kev_core::normalize_url(Some(&entry.text())));
            view.grab_focus();
        }
    });

    let u = ui.clone();
    ui.tabs.connect_switch_page(move |_, page, _| {
        if let Some(view) = view_in(page) {
            u.sync(&view);
        }
    });

    // Keyboard shortcuts
    let u = ui.clone();
    window.gtk_window().connect_key_press_event(move |_, key| {
        use gdk::keys::constants as k;
        let ctrl = key.state().contains(gdk::ModifierType::CONTROL_MASK);
        let alt = key.state().contains(gdk::ModifierType::MOD1_MASK);
        let count = u.tabs.n_pages();
        let index = u.tabs.current_page().unwrap_or(0);
        match key.keyval() {
            k::t | k::T if ctrl => u.new_tab(),
            k::w | k::W if ctrl => {
                let page = u.tabs.nth_page(Some(index));
                if let Some(page) = page.and_then(|p| p.downcast::<gtk::Box>().ok()) {
                    u.close_tab(&page);
                }
            }
            k::Tab if ctrl => u.tabs.set_current_page(Some((index + 1) % count)),
            k::ISO_Left_Tab if ctrl => u.tabs.set_current_page(Some((index + count - 1) % count)),
            k::l if ctrl => u.address.grab_focus(),
            k::r if ctrl => u.reload.clicked(),
            k::Left if alt => u.back.clicked(),
            k::Right if alt => u.forward.clicked(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });

    Ok(webview)
}

fn button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(Some(icon), gtk::IconSize::Button);
    button.set_tooltip_text(Some(tooltip));
    button
}
