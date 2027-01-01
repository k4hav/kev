//! The window layout and everything that happens to tabs.

use crate::{adblock::Blocker, theme, widgets::*};
use gtk::{gdk, glib, pango, prelude::*};
use kev_core::{
    HOME_PAGE, pages,
    safety::{Guard, Verdict, decode},
    store::Store,
    store::host_of,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};
use webkit2gtk::{
    FindControllerExt, FindOptions, LoadEvent, NavigationPolicyDecision,
    NavigationPolicyDecisionExt, NavigationType, PolicyDecisionExt, PolicyDecisionType,
    PrintOperationExt, ResponsePolicyDecision, ResponsePolicyDecisionExt, SettingsExt,
    URIRequestExt, UserContentManager, WebContext, WebContextExt, WebInspectorExt, WebViewExt,
    WebsiteDataManagerExtManual, WebsiteDataTypes,
};

const CLOSED_LIMIT: usize = 20;
/// How long a tab takes to slide open or shut.
const SLIDE: Duration = Duration::from_millis(220);

fn slide() -> gtk::Revealer {
    let revealer = gtk::Revealer::new();
    revealer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
    revealer.set_transition_duration(SLIDE.as_millis() as u32);
    revealer
}
/// Memory saver: a background tab is unloaded after this long.
const SLEEP_AFTER: Duration = Duration::from_secs(10 * 60);

struct Tab {
    page: gtk::Box,
    view: webkit2gtk::WebView,
    header: gtk::Revealer,
    body: gtk::Box,
    /// Holds the title and close button. Fully open on the active tab; a tab
    /// under the pointer opens far enough for its close button.
    details: gtk::Revealer,
    title: gtk::Label,
    last_used: Instant,
    asleep: bool,
}

/// The widgets shared by all tabs.
#[derive(Clone)]
pub struct Ui {
    pub window: gtk::Window,
    strip: gtk::Box,
    tab_bar: gtk::Box,
    stack: gtk::Stack,
    pub toolbar: gtk::Box,
    pub back: gtk::Button,
    pub forward: gtk::Button,
    pub reload: gtk::Button,
    pub home: gtk::Button,
    pub address: gtk::Entry,
    pub downloads: gtk::Button,
    /// Downloads that are still running.
    pub loading: Rc<RefCell<Vec<(u64, webkit2gtk::Download)>>>,
    pub shield: gtk::Button,
    pub menu: gtk::Button,
    pub bookmarks: gtk::Box,
    pub find_bar: gtk::Box,
    pub find_entry: gtk::Entry,
    pub blocker: Blocker,
    pub store: Store,
    pub guard: Guard,
    pub token: Rc<str>,
    /// Where normal tabs keep their data, and the in-memory one for private tabs.
    normal: Rc<OnceCell<WebContext>>,
    private: Rc<OnceCell<WebContext>>,
    list: Rc<RefCell<Vec<Tab>>>,
    active: Rc<Cell<usize>>,
    closed: Rc<RefCell<Vec<String>>>,
    /// Tabs that opened each other share one process, so they are never unloaded.
    shared: Rc<RefCell<Vec<webkit2gtk::WebView>>>,
}

impl Ui {
    /// Builds the rows: tabs, address bar, bookmarks, pages, find bar.
    pub fn new(root: &gtk::Box, window: gtk::Window, store: Store) -> Self {
        // Only our window is restyled, not system dialogs
        window.style_context().add_class("kev-window");
        let strip = row(0, "kev-tabs");
        let tab_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::External, gtk::PolicyType::Never);
        scroll.set_propagate_natural_width(true);
        scroll.add(&tab_bar);
        // The + button comes right after the last tab
        let add = icon_button("add", "New tab (Ctrl+T)");
        set_icon(&add, "add", DIM);
        strip.pack_start(&scroll, false, true, 0);
        strip.pack_start(&add, false, false, 0);

        let toolbar = row(4, "kev-toolbar");
        let back = icon_button("back", "Back (Alt+Left)");
        let forward = icon_button("forward", "Forward (Alt+Right)");
        let reload = icon_button("reload", "Reload (Ctrl+R)");
        let home = icon_button("home", "Home (Alt+Home)");
        let address = gtk::Entry::new();
        address.set_placeholder_text(Some("Search or enter address"));
        let downloads = icon_button("download", "Downloads (Ctrl+J)");
        let shield = icon_button("shield", "Ad blocker");
        let menu = icon_button("menu", "Menu");
        for button in [&back, &forward, &reload, &home] {
            toolbar.pack_start(button, false, false, 0);
        }
        toolbar.pack_start(&address, true, true, 6);
        for button in [&downloads, &shield, &menu] {
            toolbar.pack_start(button, false, false, 0);
        }

        let bookmarks = row(2, "kev-bookmarks");
        let stack = gtk::Stack::new();

        let find_bar = row(4, "kev-find");
        let find_entry = gtk::Entry::new();
        find_entry.set_placeholder_text(Some("Find in page"));
        find_entry.set_width_chars(32);
        let previous = icon_button("up", "Previous match");
        let next = icon_button("down", "Next match (Enter)");
        let done = icon_button("close", "Close (Esc)");
        find_bar.pack_end(&done, false, false, 0);
        find_bar.pack_end(&next, false, false, 0);
        find_bar.pack_end(&previous, false, false, 0);
        find_bar.pack_end(&find_entry, false, false, 0);

        root.pack_start(&strip, false, false, 0);
        root.pack_start(&toolbar, false, false, 0);
        root.pack_start(&bookmarks, false, false, 0);
        root.pack_start(&stack, true, true, 0);
        root.pack_start(&find_bar, false, false, 0);
        strip.show_all();
        toolbar.show_all();
        stack.show();

        let ui = Ui {
            window,
            strip,
            tab_bar,
            stack,
            toolbar,
            back,
            forward,
            reload,
            home,
            address,
            downloads,
            loading: Rc::default(),
            shield,
            menu,
            bookmarks,
            find_bar,
            find_entry,
            blocker: Blocker::default(),
            guard: Guard::start(&store),
            store,
            token: pages::token().into(),
            normal: Default::default(),
            private: Default::default(),
            list: Rc::default(),
            active: Rc::default(),
            closed: Rc::default(),
            shared: Rc::default(),
        };

        let u = ui.clone();
        add.connect_clicked(move |_| u.new_tab());
        let u = ui.clone();
        ui.find_entry.connect_changed(move |_| u.search());
        let u = ui.clone();
        ui.find_entry.connect_activate(move |_| u.find_next(true));
        let u = ui.clone();
        next.connect_clicked(move |_| u.find_next(true));
        let u = ui.clone();
        previous.connect_clicked(move |_| u.find_next(false));
        let u = ui.clone();
        done.connect_clicked(move |_| u.hide_find());
        ui
    }

    /// The webview of the tab that is on screen.
    pub fn current(&self) -> Option<webkit2gtk::WebView> {
        self.list
            .borrow()
            .get(self.active.get())
            .map(|tab| tab.view.clone())
    }

    fn is_current(&self, view: &webkit2gtk::WebView) -> bool {
        self.current().as_ref() == Some(view)
    }

    /// Shows the current tab's address and state in the toolbar.
    pub fn sync(&self) {
        let Some(view) = self.current() else { return };
        let uri = view.uri().unwrap_or_default();
        self.address
            .set_text(if uri.starts_with(HOME_PAGE) { "" } else { &uri });
        self.sync_buttons();
    }

    pub fn sync_buttons(&self) {
        let Some(view) = self.current() else { return };
        let uri = view.uri().unwrap_or_default();
        let accent = self.store.settings().colors();
        self.back.set_sensitive(view.can_go_back());
        self.forward.set_sensitive(view.can_go_forward());

        let loading = view.is_loading();
        set_icon(&self.reload, if loading { "close" } else { "reload" }, TEXT);
        let progress = if loading {
            view.estimated_load_progress()
        } else {
            0.0
        };
        self.address.set_progress_fraction(progress);

        // Left side of the address bar: lock for HTTPS, otherwise search or globe
        let kind = if uri.starts_with("https://") {
            "lock"
        } else if uri.starts_with("http://") {
            "globe"
        } else {
            "search"
        };
        self.set_entry_icon(gtk::EntryIconPosition::Primary, kind, DIM);

        // Right side: the bookmark star
        if uri.starts_with("http") {
            let saved = self.store.is_bookmarked(&uri);
            let (name, color) = if saved {
                ("star-filled", accent.primary)
            } else {
                ("star", DIM)
            };
            self.set_entry_icon(gtk::EntryIconPosition::Secondary, name, color);
            self.address.set_icon_tooltip_text(
                gtk::EntryIconPosition::Secondary,
                Some("Bookmark this page (Ctrl+D)"),
            );
        } else {
            self.address
                .set_icon_from_pixbuf(gtk::EntryIconPosition::Secondary, None);
        }

        // The shield says what needs attention
        let style = self.shield.style_context();
        let badge = if pages::needs_restart(&self.store.settings()) {
            Some("Restart")
        } else {
            crate::media::tor().then_some("Tor")
        };
        if let Some(badge) = badge {
            self.shield.set_always_show_image(true);
            self.shield.set_label(badge);
            style.add_class("kev-tor");
        } else if style.has_class("kev-tor") {
            self.shield.set_label("");
            style.remove_class("kev-tor");
        }

        let blocking = self.store.blocking(&uri);
        let (name, color) = if blocking {
            ("shield", accent.primary)
        } else {
            ("shield-off", DIM)
        };
        set_icon(&self.shield, name, color);

        let title = view.title().unwrap_or_default();
        self.window
            .set_title(if title.is_empty() { "kev" } else { &title });
    }

    fn set_entry_icon(&self, position: gtk::EntryIconPosition, name: &str, color: &str) {
        let icon = pixbuf(name, color, 18);
        self.address.set_icon_from_pixbuf(position, icon.as_ref());
    }

    pub fn toggle_bookmark(&self) {
        let Some(view) = self.current() else { return };
        let title = view.title().unwrap_or_default();
        self.store
            .toggle_bookmark(&view.uri().unwrap_or_default(), &title);
        self.show_bookmarks();
        self.sync_buttons();
    }

    pub fn show_bookmarks(&self) {
        crate::bookmarks::fill(self);
    }

    /// The database holding site icons, which private and Tor tabs never add to.
    pub fn favicons(&self) -> Option<webkit2gtk::FaviconDatabase> {
        self.normal.get()?.favicon_database()
    }

    /// Where normal tabs keep cookies and other site data.
    pub fn data_manager(&self) -> Option<webkit2gtk::WebsiteDataManager> {
        self.normal.get()?.website_data_manager()
    }

    pub fn save_session(&self) {
        // Tor mode keeps nothing, and must not wipe the normal session either
        if crate::media::tor() || crate::privacy::forget_tabs() {
            return;
        }
        let urls: Vec<String> = self
            .list
            .borrow()
            .iter()
            .filter(|tab| !is_private(&tab.view))
            .filter_map(|tab| tab.view.uri())
            .map(String::from)
            .collect();
        self.store.save_session(&urls);
    }

    /// Runs a change made on the settings page or in the Privacy Centre.
    pub fn change_setting(&self, key: &str, value: &str) {
        let Some(view) = self.current() else { return };
        if key == "allow" {
            // "Visit anyway" on the warning page
            let url = decode(value);
            self.guard.allow(host_of(&url));
            view.load_uri(&url);
            return;
        }
        match key {
            "search_open" => {
                crate::offline::open_result(self, &decode(value));
                return;
            }
            "offline_open" => {
                crate::offline::open(self, &view, value);
                return;
            }
            "offline_delete" => {
                self.store.remove_saved(value);
                view.reload();
                return;
            }
            _ => {}
        }
        let pending = pages::needs_restart(&self.store.settings());
        match (key, value) {
            ("privacy_save", changes) => {
                for (key, value) in changes.split(',').filter_map(|c| c.split_once(':')) {
                    // Only the switches that the page offers
                    if kev_core::privacy::switches().any(|s| s.key == key) {
                        self.store.set(key, value);
                    }
                }
                self.put_settings_to_work();
                kev_core::privacy::saved();
                view.load_uri("kev://privacy?saved");
                return;
            }
            ("onboard", choice) => {
                self.store.set("onboarded", "on");
                if choice == "default" {
                    for switch in kev_core::privacy::switches() {
                        let value = if switch.default { "on" } else { "off" };
                        self.store.set(switch.key, value);
                    }
                    self.apply_settings();
                    view.load_uri(kev_core::HOME_PAGE);
                } else {
                    view.load_uri("kev://privacy?setup");
                }
                return;
            }
            ("open", id) => return crate::downloads::open(self, id),
            ("folder", id) => return crate::downloads::open_folder(self, id),
            ("wallpaper", _) => {
                // The dialog runs after this click has been handled
                let ui = self.clone();
                glib::idle_add_local_once(move || {
                    let v = view.clone();
                    crate::wallpaper::choose(&ui, move || v.reload());
                });
                return;
            }
            ("proxy", "choose") => {
                let ui = self.clone();
                crate::privacy::ask_proxy(self, move || ui.apply_settings());
                return;
            }
            ("proxy", "off") => self.store.set("proxy", ""),
            ("restart", "now") => {
                crate::privacy::restart_now(self);
                return;
            }
            ("identity", "new") => {
                crate::privacy::new_identity(self);
                return;
            }
            ("tor", value) => {
                crate::privacy::set_tor(self, value == "on");
                return;
            }
            ("clear", "downloads") => self.store.clear_downloads(),
            ("clear", "history") => self.store.clear_history(),
            ("clear", "data") => {
                let manager = view.context().and_then(|c| c.website_data_manager());
                if let Some(manager) = manager {
                    manager.clear(
                        WebsiteDataTypes::all(),
                        glib::TimeSpan::from_seconds(0),
                        None::<&gtk::gio::Cancellable>,
                        |_| {},
                    );
                }
            }
            _ => self.store.set(key, value),
        }
        self.apply_settings();
        // A change that does nothing yet must not go unnoticed
        if !pending && pages::needs_restart(&self.store.settings()) {
            crate::privacy::ask_restart(self);
        }
    }

    /// Puts changed settings to work in every tab.
    fn apply_settings(&self) {
        self.put_settings_to_work();
        if let Some(view) = self.current() {
            view.reload();
        }
    }

    fn put_settings_to_work(&self) {
        let settings = self.store.settings();
        theme::apply(settings.colors());
        self.blocker.set_options(&settings);
        for context in self.normal.get().into_iter().chain(self.private.get()) {
            crate::apply_privacy(context, &settings);
            let proxy = crate::privacy::proxy_address(&settings, &self.token);
            crate::privacy::apply_proxy(context, &proxy);
            kev_core::net::set_proxy(settings.network_proxy());
        }
        for tab in self.list.borrow().iter() {
            crate::media::configure(&tab.view, &settings);
        }
        self.show_bookmarks();
        self.refresh_all_blocking();
        self.sync_buttons();
    }

    /// Applies the ad blocker settings for the site this tab shows.
    pub fn refresh_blocking(&self, view: &webkit2gtk::WebView) {
        if let Some(manager) = view.user_content_manager() {
            let uri = view.uri().unwrap_or_default();
            self.blocker.apply(&manager, self.store.blocking(&uri));
            // The blocker removes every script when it is off, and adds its own when on
            if self.store.settings().fingerprint_protection {
                crate::privacy::protect(&manager, &self.token);
            }
            if self.store.settings().block_pings {
                crate::privacy::block_pings(&manager);
            }
        }
    }

    pub fn refresh_all_blocking(&self) {
        let views: Vec<_> = self
            .list
            .borrow()
            .iter()
            .map(|tab| tab.view.clone())
            .collect();
        for view in views {
            self.refresh_blocking(&view);
        }
    }

    /// Adds a tab for a webview that already sits inside `page`.
    pub fn add_tab(&self, page: &gtk::Box, view: &webkit2gtk::WebView, switch: bool) {
        let title = gtk::Label::new(Some("New tab"));
        title.set_ellipsize(pango::EllipsizeMode::End);
        title.set_width_chars(14);
        title.set_max_width_chars(14);
        title.set_xalign(0.0);
        let close = gtk::Button::new();
        close.set_image(Some(&image("close", DIM, 12)));
        close.set_tooltip_text(Some("Close tab (Ctrl+W)"));
        close.set_focus_on_click(false);
        let icon = image("globe", DIM, 16);
        let text = row(6, "kev-tab-text");
        text.pack_start(&title, true, true, 0);
        text.pack_start(&close, false, false, 0);
        // Slides open when the tab is selected (see `select`)
        let details = slide();
        details.add(&text);
        let body = row(0, "kev-tab");
        body.pack_start(&icon, false, false, 0);
        body.pack_start(&details, false, false, 0);
        body.set_tooltip_text(Some("New tab"));
        let click = gtk::EventBox::new();
        click.add(&body);
        let header = slide();
        header.add(&click);
        header.show_all();
        // Only the active tab shows its title (see `select`)
        title.set_no_show_all(true);
        title.hide();
        self.grow_on_hover(&click, &details, page.clone());

        let (ui, clicked) = (self.clone(), page.clone());
        click.connect_button_press_event(move |_, event| {
            match event.button() {
                1 => ui.select_page(&clicked),
                2 => ui.close_tab(&clicked), // middle click
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        let (ui, closing) = (self.clone(), page.clone());
        close.connect_clicked(move |_| ui.close_tab(&closing));

        view.connect_favicon_notify(move |view| match favicon(view) {
            Some(picture) => set_picture(&icon, &picture, 16),
            None => icon.set_from_surface(image("globe", DIM, 16).surface().as_ref()),
        });
        self.connect_view(view, title.clone(), body.clone());
        if is_private(view) {
            body.style_context().add_class("kev-private");
            body.set_tooltip_text(Some("Private tab"));
        }

        page.show_all();
        self.stack.add(page);
        self.tab_bar.pack_start(&header, false, false, 0);
        let index = {
            let mut list = self.list.borrow_mut();
            list.push(Tab {
                last_used: Instant::now(),
                asleep: false,
                page: page.clone(),
                view: view.clone(),
                header: header.clone(),
                body,
                details,
                title,
            });
            list.len() - 1
        };
        self.refresh_blocking(view);
        if switch {
            self.select(index);
        }
        // After the first layout, so that the tab slides in
        glib::idle_add_local_once(move || header.set_reveal_child(true));
    }

    /// Makes a background tab bigger while the pointer is on it, so that it can
    /// be closed. It grows only a little, so the other tabs hardly move.
    fn grow_on_hover(&self, tab: &gtk::EventBox, details: &gtk::Revealer, page: gtk::Box) {
        tab.add_events(gdk::EventMask::ENTER_NOTIFY_MASK | gdk::EventMask::LEAVE_NOTIFY_MASK);
        let opened = details.clone();
        tab.connect_enter_notify_event(move |_, _| {
            opened.set_reveal_child(true);
            glib::Propagation::Proceed
        });
        let (ui, details) = (self.clone(), details.clone());
        tab.connect_leave_notify_event(move |_, event| {
            // Moving onto the close button is not leaving the tab
            if event.detail() != gdk::NotifyType::Inferior {
                let active = ui.index_of(&page) == Some(ui.active.get());
                details.set_reveal_child(active);
            }
            glib::Propagation::Proceed
        });
    }

    fn connect_view(&self, view: &webkit2gtk::WebView, title: gtk::Label, tab: gtk::Box) {
        let ui = self.clone();
        view.connect_title_notify(move |view| {
            let text = view.title().unwrap_or_default();
            title.set_text(if text.is_empty() { "New tab" } else { &text });
            tab.set_tooltip_text(Some(if text.is_empty() { "New tab" } else { &text }));
            if ui.is_current(view) {
                ui.sync_buttons();
            }
        });
        let ui = self.clone();
        view.connect_uri_notify(move |view| {
            // Do not overwrite what the user is typing
            if ui.is_current(view) && !ui.address.has_focus() {
                ui.sync();
            }
        });
        // No connection: show the saved copy of the page, if there is one
        let ui = self.clone();
        view.connect_load_failed(move |view, _, url, error| {
            if error.matches(webkit2gtk::NetworkError::Cancelled)
                || error.is::<webkit2gtk::PolicyError>()
            {
                return false;
            }
            match ui.store.saved_for(url) {
                Some(page) => crate::offline::open(&ui, view, &page.id),
                None => false,
            }
        });
        let ui = self.clone();
        view.connect_load_changed(move |view, event| {
            match event {
                LoadEvent::Started | LoadEvent::Redirected => {
                    ui.refresh_blocking(view);
                    // Catches redirects and pages opened by scripts
                    let uri = view.uri().unwrap_or_default();
                    if !matches!(ui.guard.check(&uri, &ui.store.settings()), Verdict::Allow) {
                        let (ui, view) = (ui.clone(), view.clone());
                        glib::idle_add_local_once(move || {
                            view.stop_loading();
                            ui.visit(&view, &uri);
                        });
                    }
                }
                LoadEvent::Finished => {
                    let title = view.title().unwrap_or_default();
                    let uri = view.uri().unwrap_or_default();
                    if !is_private(view) {
                        ui.store.add_history(&uri, &title);
                    }
                    ui.save_session();
                }
                _ => {}
            }
            if ui.is_current(view) {
                ui.sync_buttons();
            }
        });
        let ui = self.clone();
        view.connect_estimated_load_progress_notify(move |view| {
            if ui.is_current(view) && view.is_loading() {
                ui.address
                    .set_progress_fraction(view.estimated_load_progress());
            }
        });

        crate::media::configure(view, &self.store.settings());
        let ui = self.clone();
        view.connect_permission_request(move |view, request| {
            crate::media::ask(&ui.window, view, request, &ui.store.settings())
        });

        // Links that ask for a new window open in a new tab
        let ui = self.clone();
        view.connect_create(move |parent, _| {
            let child = webkit2gtk::WebView::builder().related_view(parent).build();
            let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
            page.pack_start(&child, true, true, 0);
            ui.shared
                .borrow_mut()
                .extend([parent.clone(), child.clone()]);
            ui.add_tab(&page, &child, true);
            Some(child.upcast())
        });

        // Ctrl+click and middle click open a background tab; unknown file types are downloaded
        let ui = self.clone();
        view.connect_decide_policy(move |view, decision, kind| {
            if kind == PolicyDecisionType::NavigationAction {
                let Some(navigation) = decision.downcast_ref::<NavigationPolicyDecision>() else {
                    return false;
                };
                let Some(action) = navigation.navigation_action() else {
                    return false;
                };
                // Settings links work only on our own settings page, with the secret token
                let target = action.request().and_then(|request| request.uri());
                if let Some(target) = target.filter(|t| t.starts_with("kev://set?")) {
                    decision.ignore();
                    // The warning page may only allow a site, not change settings
                    let page = view.uri().unwrap_or_default();
                    if let Some((key, value)) = pages::parse_action(&target, &ui.token)
                        && allowed_action(&page, &key, &value)
                    {
                        ui.change_setting(&key, &value);
                    }
                    return true;
                }
                // Page scripts can be switched off, but never for our own pages
                if let Some(web) = WebViewExt::settings(view) {
                    let ours = action
                        .request()
                        .and_then(|request| request.uri())
                        .is_some_and(|target| target.starts_with("kev:"));
                    web.set_enable_javascript_markup(ours || !ui.store.settings().block_javascript);
                }
                let ctrl = action.modifiers() & gtk::gdk::ModifierType::CONTROL_MASK.bits() != 0;
                let button = action.mouse_button();
                // Clicked links are checked before anything is requested
                if action.navigation_type() == NavigationType::LinkClicked && button != 2 && !ctrl {
                    let uri = action.request().and_then(|request| request.uri());
                    if let Some(uri) = uri
                        && !matches!(ui.guard.check(&uri, &ui.store.settings()), Verdict::Allow)
                    {
                        decision.ignore();
                        ui.visit(view, &uri);
                        return true;
                    }
                }
                if (button == 2 || (button == 1 && ctrl))
                    && let Some(uri) = action.request().and_then(|request| request.uri())
                {
                    decision.ignore();
                    ui.open(&uri, false);
                    return true;
                }
            } else if kind == PolicyDecisionType::Response
                && let Some(response) = decision.downcast_ref::<ResponsePolicyDecision>()
                && response.is_main_frame_main_resource()
                && !response.is_mime_type_supported()
            {
                decision.download();
                return true;
            }
            false
        });

        // Hide everything except the page while a video is fullscreen
        let ui = self.clone();
        view.connect_enter_fullscreen(move |_| {
            ui.set_chrome_visible(false);
            false
        });
        let ui = self.clone();
        view.connect_leave_fullscreen(move |_| {
            ui.set_chrome_visible(true);
            false
        });
    }

    /// F11: the page alone on the whole screen.
    pub fn toggle_fullscreen(&self) {
        let full = self
            .window
            .window()
            .is_some_and(|w| w.state().contains(gtk::gdk::WindowState::FULLSCREEN));
        if full {
            self.window.unfullscreen();
        } else {
            self.window.fullscreen();
        }
        self.set_chrome_visible(full);
    }

    /// F12: the developer tools.
    pub fn inspect(&self) {
        if let Some(inspector) = self.current().and_then(|view| view.inspector()) {
            inspector.show();
        }
    }

    pub fn print(&self) {
        if let Some(view) = self.current() {
            webkit2gtk::PrintOperation::new(&view).run_dialog(Some(&self.window));
        }
    }

    fn set_chrome_visible(&self, visible: bool) {
        self.strip.set_visible(visible);
        self.toolbar.set_visible(visible);
        if visible {
            self.show_bookmarks();
        } else {
            self.bookmarks.hide();
        }
        self.find_bar.set_visible(false);
    }

    fn select(&self, index: usize) {
        let wake;
        {
            let mut list = self.list.borrow_mut();
            if index >= list.len() {
                return;
            }
            // The tab we are leaving starts to age now
            if let Some(old) = list.get_mut(self.active.get()) {
                old.last_used = Instant::now();
            }
            self.active.set(index);
            wake = std::mem::take(&mut list[index].asleep).then(|| list[index].view.clone());
        }
        {
            let list = self.list.borrow();
            for (number, tab) in list.iter().enumerate() {
                let selected = number == index;
                set_class(&tab.body, "kev-selected", selected);
                tab.title.set_visible(selected);
                tab.details.set_reveal_child(selected);
            }
            self.stack.set_visible_child(&list[index].page);
        }
        if let Some(view) = wake {
            view.reload();
        }
        self.hide_find();
        self.sync();
        if let Some(view) = self.current() {
            view.grab_focus();
        }
    }

    fn index_of(&self, page: &gtk::Box) -> Option<usize> {
        self.list.borrow().iter().position(|tab| &tab.page == page)
    }

    fn select_page(&self, page: &gtk::Box) {
        if let Some(index) = self.index_of(page) {
            self.select(index);
        }
    }

    pub fn step_tab(&self, forward: bool) {
        let count = self.list.borrow().len();
        let step = if forward { 1 } else { count - 1 };
        self.select((self.active.get() + step) % count);
    }

    /// Checks once a minute for tabs that can be unloaded.
    pub fn start_memory_saver(&self) {
        let ui = self.clone();
        glib::timeout_add_local(Duration::from_secs(60), move || {
            if ui.store.settings().memory_saver {
                ui.unload_idle_tabs();
            }
            glib::ControlFlow::Continue
        });
    }

    /// Ends the web process of old background tabs. They reload when selected.
    fn unload_idle_tabs(&self) {
        let mut idle = Vec::new();
        for (number, tab) in self.list.borrow_mut().iter_mut().enumerate() {
            let busy = tab.view.is_playing_audio() || tab.view.is_loading();
            let shared = self.shared.borrow().contains(&tab.view);
            if number == self.active.get() || tab.asleep || busy || shared {
                continue;
            }
            if tab.last_used.elapsed() >= SLEEP_AFTER {
                tab.asleep = true;
                idle.push(tab.view.clone());
            }
        }
        for view in idle {
            view.terminate_web_process();
        }
    }

    /// Loads `url`, or the cleaned address or warning page that replaces it.
    pub fn visit(&self, view: &webkit2gtk::WebView, url: &str) {
        match self.guard.check(url, &self.store.settings()) {
            Verdict::Allow => view.load_uri(url),
            Verdict::Redirect(clean) => view.load_uri(&clean),
            Verdict::Block(page) => view.load_uri(&page),
        }
    }

    pub fn keep_context(&self, context: &WebContext) {
        let _ = self.normal.set(context.clone());
    }

    /// Opens `url` in a new tab of the same kind (normal or private) as this one.
    pub fn open(&self, url: &str, switch: bool) {
        let context = self.current().and_then(|view| view.context());
        if let Some(context) = context {
            self.open_in(&context, url, switch);
        }
    }

    fn open_in(&self, context: &WebContext, url: &str, switch: bool) {
        // Each tab has its own content manager, so blocking can differ per site
        let manager = UserContentManager::new();
        let view = webkit2gtk::WebView::builder()
            .user_content_manager(&manager)
            .web_context(context)
            .build();
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.pack_start(&view, true, true, 0);
        self.add_tab(&page, &view, switch);
        self.visit(&view, url);
    }

    pub fn new_tab(&self) {
        if let Some(context) = self.normal.get() {
            self.open_in(context, HOME_PAGE, true);
            self.address.grab_focus();
        }
    }

    /// A tab that leaves no history, cookies or cache on disk.
    pub fn new_private_tab(&self) {
        let context = self.private.get_or_init(|| crate::private_context(self));
        self.open_in(context, HOME_PAGE, true);
        self.address.grab_focus();
    }

    pub fn reopen_tab(&self) {
        let url = self.closed.borrow_mut().pop();
        if let (Some(url), Some(context)) = (url, self.normal.get()) {
            self.open_in(context, &url, true);
        }
    }

    pub fn close_current(&self) {
        let page = self
            .list
            .borrow()
            .get(self.active.get())
            .map(|tab| tab.page.clone());
        if let Some(page) = page {
            self.close_tab(&page);
        }
    }

    /// Closes a tab. Closing the last one closes the window.
    fn close_tab(&self, page: &gtk::Box) {
        let Some(index) = self.index_of(page) else {
            return;
        };
        if self.list.borrow().len() == 1 {
            self.save_session();
            self.window.close();
            return;
        }
        let tab = self.list.borrow_mut().remove(index);
        if let Some(uri) = tab.view.uri().filter(|uri| uri.starts_with("http"))
            && !is_private(&tab.view)
        {
            let mut closed = self.closed.borrow_mut();
            closed.push(uri.to_string());
            if closed.len() > CLOSED_LIMIT {
                closed.remove(0);
            }
        }
        // Slide the tab shut, then take it away
        tab.header.set_reveal_child(false);
        let (bar, header) = (self.tab_bar.clone(), tab.header.clone());
        glib::timeout_add_local_once(SLIDE, move || bar.remove(&header));
        self.stack.remove(&tab.page);
        self.save_session();
        // SAFETY: the tab is gone and nothing uses this widget again.
        // Destroying it frees the page's web process.
        unsafe { tab.view.destroy() };

        let active = self.active.get();
        let count = self.list.borrow().len();
        self.select(if index < active {
            active - 1
        } else {
            active.min(count - 1)
        });
    }

    /// Loads an address in the current tab.
    pub fn load(&self, url: &str) {
        if let Some(view) = self.current() {
            // Focus first, so that the address bar is free to show the new address
            view.grab_focus();
            self.visit(&view, url);
        }
    }

    pub fn zoom(&self, change: f64) {
        if let Some(view) = self.current() {
            view.set_zoom_level((view.zoom_level() + change).clamp(0.3, 3.0));
        }
    }

    pub fn reset_zoom(&self) {
        if let Some(view) = self.current() {
            view.set_zoom_level(1.0);
        }
    }

    pub fn show_find(&self) {
        self.find_bar.show_all();
        self.find_entry.grab_focus();
        self.search();
    }

    pub fn hide_find(&self) {
        self.find_bar.hide();
        let controller = self.current().and_then(|view| view.find_controller());
        if let Some(controller) = controller {
            controller.search_finish();
        }
    }

    fn search(&self) {
        let Some(controller) = self.current().and_then(|view| view.find_controller()) else {
            return;
        };
        let text = self.find_entry.text();
        if text.is_empty() {
            controller.search_finish();
        } else {
            let options = FindOptions::CASE_INSENSITIVE | FindOptions::WRAP_AROUND;
            controller.search(&text, options.bits(), 1000);
        }
    }

    fn find_next(&self, forward: bool) {
        if let Some(controller) = self.current().and_then(|view| view.find_controller()) {
            if forward {
                controller.search_next();
            } else {
                controller.search_previous();
            }
        }
    }
}

/// Each built-in page may only send its own kind of link.
fn allowed_action(page: &str, key: &str, value: &str) -> bool {
    let offline = key.starts_with("offline_");
    if page.starts_with("kev://settings") {
        !offline && !matches!(key, "open" | "folder" | "allow" | "search_open")
    } else if page.starts_with("kev://privacy") {
        matches!(
            key,
            "privacy_save" | "onboard" | "tor" | "proxy" | "identity" | "restart"
        )
    } else if page.starts_with("kev://downloads") {
        matches!(key, "open" | "folder") || (key == "clear" && value == "downloads")
    } else if page.starts_with("kev://offline") {
        offline
    } else if page.starts_with("kev://search") {
        key == "search_open"
    } else {
        page.starts_with("kev://blocked") && key == "allow"
    }
}

fn is_private(view: &webkit2gtk::WebView) -> bool {
    view.context().is_some_and(|context| context.is_ephemeral())
}

/// The site's icon, if WebKit has one.
fn favicon(view: &webkit2gtk::WebView) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let surface = gtk::cairo::ImageSurface::try_from(view.favicon()?).ok()?;
    gdk::pixbuf_get_from_surface(&surface, 0, 0, surface.width(), surface.height())
}
